//! What Training shows: a week as columns with its bar and status, and a day with what can be done
//! about its workouts. The card on Today and Health is the same of today.

use hugin_store::{Store, StoreError, setting};
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::TrainingError;
use crate::activity::Activity;
use crate::actual::{Actual, Completing, Outcome, Progress, own_without_climb};
use crate::adapt::{Adapting, Amount, Condition, HoldBack, Signal, adapt};
use crate::column::{Column, ColumnPart, PartState, columns, scale};
use crate::easier::eased;
use crate::load::{Growth, load};
use crate::plan::{DateKind, KeyDate, Plan, Source, Workout, monday_of, sunday_of};
use crate::refill::can_bring_back;
use crate::resize::{WeekSize, resize};
use crate::view::{Race, WeekState, share, week};

/// The day on which the user keeps the training in spite of a bad morning.
const KEPT: &str = "plan_kept";

/// From then on a workout of today that is not there yet waits for the watch.
const EVENING: i8 = 18;

/// How far a week can be below its goal and still be on track.
const TOLERANCE: f64 = 0.1;

/// What is known of the user when a screen is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now: DateTime,
    /// When Garmin was last read. None without Garmin.
    pub read: Option<DateTime>,
    /// What the check-in of this morning says.
    pub morning: Condition,
    /// As for [`adapt`].
    pub last: Condition,
}

#[derive(Debug, PartialEq)]
pub struct Training {
    pub week: TrainingWeek,
    pub day: TrainingDay,
    /// The next day after it with something to do.
    pub next: Option<NextDay>,
    /// The next race after today.
    pub race: Option<Race>,
}

#[derive(Debug, PartialEq)]
pub struct TrainingWeek {
    pub monday: Date,
    pub state: WeekState,
    /// From Monday to Sunday.
    pub columns: Vec<Column>,
    /// Moving on foot. None outside the plan.
    pub bar: Option<Bar>,
    /// Of this week, by the day they come from.
    pub moves: Vec<Move>,
    /// What was missed and does not fit this week.
    pub left_out: Amount,
    /// Why nothing is moved.
    pub held_back: Vec<HoldBack>,
    /// None outside the plan, and for a week that is over while nothing is known of it.
    pub status: Option<Status>,
}

/// The parts are of its whole length: the goal, or what is done and planned if that is more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub goal: Option<u32>,
    /// None if nothing is known.
    pub done: Option<u32>,
    pub planned: u32,
    pub done_share: f64,
    pub planned_share: f64,
    /// Where the line is. None without a goal, and at the end.
    pub goal_share: Option<f64>,
    /// Whether a workout on foot says no time, so that the hours are at least these.
    pub lacks_some: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub from: Date,
    pub to: Date,
    pub amount: Amount,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub kind: StatusKind,
    pub action: Option<StatusAction>,
}

/// The first that applies, in this order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StatusKind {
    /// Those of the body are of this morning, and gone once the training is kept.
    Pain,
    Red,
    Amber,
    /// The load is this many times the usual one.
    TooFast(f64),
    /// For what the watch says of this day.
    Waiting(Date),
    /// Of a week that is over: this many minutes off its goal, less below 0.
    Good(i32),
    Under(i32),
    /// It has a goal, but no workouts.
    NothingPlanned,
    NoGoal,
    /// More than a tenth below the goal, also with what is planned: because of what was missed, or
    /// without that.
    Missed,
    Short,
    OnTrack,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatusAction {
    /// The workout, today.
    Ease(String),
    /// To so many minutes.
    EaseWeek(u32),
    /// The workout.
    MarkDone(String),
    StopMakingUp,
    FillUsualWeek,
    SetUpUsualWeek,
    SetGoal,
}

#[derive(Debug, PartialEq)]
pub struct TrainingDay {
    pub day: Date,
    pub workouts: Vec<DayWorkout>,
    /// What was done and not planned.
    pub extra: Vec<Activity>,
    /// Those the day belongs to.
    pub dates: Vec<KeyDate>,
}

#[derive(Debug, PartialEq)]
pub struct DayWorkout {
    pub workout: Workout,
    /// None for a rest.
    pub outcome: Option<Outcome>,
    /// At most three, but a fourth without a watch.
    pub actions: Vec<DayAction>,
    /// Where its missed time went.
    pub moves: Vec<Move>,
    pub left_out: Amount,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DayAction {
    MarkDone,
    Easier,
    Move,
    Skip,
    /// Skips it on a bad morning.
    Rest,
    /// Keeps it on a bad morning.
    Keep,
    StopMakingUp,
    /// No longer skips it.
    Unskip,
}

#[derive(Debug, PartialEq)]
pub struct NextDay {
    pub day: Date,
    pub workouts: Vec<Workout>,
}

/// A day a workout can be moved to.
#[derive(Debug, PartialEq)]
pub struct MoveDay {
    pub day: Column,
    /// Of the one that is moved.
    pub is_next_week: bool,
    /// What speaks against it. Nothing forbids it.
    pub objection: Option<Objection>,
    /// How many workouts the day then has.
    pub workouts: u32,
    /// The first day without an objection.
    pub is_proposed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Objection {
    TimeOff,
    Race,
    /// It has a hard one, or is next to such a day. Only for a hard or a long one.
    NextToHard,
    /// It has a long one.
    LongDay,
    /// It has another one on foot.
    OnFoot,
}

/// From here on a workout is a long one.
const LONG: u32 = 90;

/// The week and the day `day`. None without a plan.
pub fn training(
    store: &Store,
    day: Date,
    moment: Moment,
) -> Result<Option<Training>, TrainingError> {
    let today = moment.now.date();
    let adapting = adapt(store, today, moment.last)?;
    let known = Known::load(store, moment)?;
    if known.plan.weeks.is_empty() && known.plan.dates.is_empty() {
        return Ok(None);
    }
    let completing = known.actual.completing(&known.plan.workouts);
    let monday = monday_of(day);
    let adapting = adapting.filter(|_| monday == monday_of(today));
    let mut races = known.plan.dates.iter().map(|date| &date.draft);
    let race = races.find(|date| date.kind == DateKind::Race && date.first_day > today);
    Ok(Some(Training {
        week: known.week(store, monday, adapting.as_ref(), &completing)?,
        day: known.day(day, adapting.as_ref(), &completing),
        next: known.next(day, &completing),
        race: race.map(|race| Race::of(race, today)),
    }))
}

/// The training of `today` stays as it is, in spite of the morning.
pub fn keep_today(store: &Store, today: Date) -> Result<(), StoreError> {
    setting::write(store.conn(), KEPT, &today.to_string())
}

/// The days left in its week and the Monday after it. None for a race, a rest and what is done.
pub fn move_days(
    store: &Store,
    workout: &str,
    moment: Moment,
) -> Result<Vec<MoveDay>, TrainingError> {
    let known = Known::load(store, moment)?;
    let completing = known.actual.completing(&known.plan.workouts);
    let mut workouts = known.plan.workouts.iter();
    let workout = workouts
        .find(|w| w.id == workout)
        .ok_or(TrainingError::Deleted)?;
    Ok(known.move_days(workout, &completing))
}

/// What both need, as the screens show it.
struct Known {
    plan: Plan,
    actual: Actual,
    moment: Moment,
    today: Date,
    is_kept: bool,
}

impl Known {
    fn load(store: &Store, moment: Moment) -> Result<Self, TrainingError> {
        let today = moment.now.date();
        let kept = setting::read(store.conn(), KEPT, |day| day.parse::<Date>().ok())?;
        Ok(Self {
            plan: Plan::adapted(store.conn())?,
            actual: Actual::load(store.conn())?,
            is_kept: kept == Some(today),
            moment,
            today,
        })
    }

    fn outcome(&self, workout: &Workout, completing: &Completing<'_>) -> Option<Outcome> {
        let outcome = self.actual.outcome(workout, completing, self.today)?;
        let evening = self.today.at(EVENING, 0, 0, 0);
        let is_late = self.moment.now >= evening && self.moment.read.is_some_and(|r| r < evening);
        let waits = is_late && workout.draft.day == self.today && outcome == Outcome::Ahead;
        Some(if waits { Outcome::Waiting } else { outcome })
    }

    fn columns(
        &self,
        days: impl Iterator<Item = Date>,
        completing: &Completing<'_>,
    ) -> Vec<Column> {
        let mut columns = columns(&self.plan, &self.actual, completing, days, self.today);
        for column in columns.iter_mut().filter(|column| column.day == self.today) {
            for workout in self.of_day(self.today) {
                let mut parts = column.parts.iter_mut();
                let part = parts.find(|part| part.workout.as_ref() == Some(&workout.id));
                if let Some(part) = part
                    && self.outcome(workout, completing) == Some(Outcome::Waiting)
                {
                    part.state = PartState::Waiting;
                }
            }
        }
        scale(&mut columns.iter_mut().collect::<Vec<_>>());
        columns
    }

    fn of_day(&self, day: Date) -> impl Iterator<Item = &Workout> {
        let workouts = self.plan.workouts.iter();
        workouts.filter(move |workout| workout.draft.day == day)
    }

    fn week(
        &self,
        store: &Store,
        monday: Date,
        adapting: Option<&Adapting>,
        completing: &Completing<'_>,
    ) -> Result<TrainingWeek, TrainingError> {
        let state = week(store, monday, self.today)?.state;
        let days = monday.series(1.day()).take(7);
        let columns = self.columns(days, completing);
        let no_climb = own_without_climb(store.conn())?;
        let totals = self.plan.week(monday).map(|_| {
            self.actual
                .totals(monday, &self.plan, completing, self.today, &no_climb)
        });
        let minutes = totals.map(|totals| totals.minutes);
        Ok(TrainingWeek {
            bar: minutes.map(Bar::of),
            status: match minutes {
                Some(minutes) => self.status(store, monday, minutes, adapting, completing)?,
                None => None,
            },
            moves: adapting.map(|a| moves(a, &self.plan)).unwrap_or_default(),
            left_out: adapting.map(|a| a.left_out).unwrap_or_default(),
            held_back: adapting.map(|a| a.held_back.clone()).unwrap_or_default(),
            columns,
            monday,
            state,
        })
    }

    fn status(
        &self,
        store: &Store,
        monday: Date,
        minutes: Progress,
        adapting: Option<&Adapting>,
        completing: &Completing<'_>,
    ) -> Result<Option<Status>, TrainingError> {
        let status = |kind, action| Ok(Some(Status { kind, action }));
        let is_this_week = monday == monday_of(self.today);
        if let Some(signal) = self.bad_morning().filter(|_| is_this_week) {
            let hard = self
                .of_day(self.today)
                .find(|w| self.is_at_risk(w, completing));
            return status(signal, hard.map(|w| StatusAction::Ease(w.id.clone())));
        }
        if is_this_week
            && let Some(load) = load(store, self.today)?
            && load.growth == Growth::TooFast
        {
            let is_lighter = self.plan.week(monday).is_some_and(|week| week.is_lighter);
            let easier = resize(&self.plan, monday, WeekSize::Easier, None);
            let can_change = !is_lighter && sunday_of(monday) > self.today;
            let minutes = easier.filter(|_| can_change).and_then(|week| week.minutes);
            return status(
                StatusKind::TooFast(load.ratio),
                minutes.map(StatusAction::EaseWeek),
            );
        }
        let in_week = self.plan.workouts.iter();
        let in_week = in_week.filter(|w| monday_of(w.draft.day) == monday);
        let in_week = in_week.map(|w| (w, self.outcome(w, completing)));
        let of = |state: Outcome| in_week.clone().find(|(_, o)| o.as_ref() == Some(&state));
        let mark = |workout: &Workout| Some(StatusAction::MarkDone(workout.id.clone()));
        if let Some((workout, _)) = of(Outcome::Waiting) {
            return status(StatusKind::Waiting(workout.draft.day), mark(workout));
        }
        let goal = minutes.target.filter(|goal| *goal > 0);
        let all = minutes.done.unwrap_or(0) + minutes.planned;
        let is_near = |goal: u32| f64::from(all) >= f64::from(goal) * (1.0 - TOLERANCE);
        if monday < monday_of(self.today) {
            let Some((goal, done)) = goal.zip(minutes.done) else {
                return Ok(None);
            };
            let off = done as i32 - goal as i32;
            let is_good = is_near(goal);
            return status(
                if is_good {
                    StatusKind::Good(off)
                } else {
                    StatusKind::Under(off)
                },
                None,
            );
        }
        let is_empty = !in_week.clone().any(|(_, outcome)| outcome.is_some());
        let Some(goal) = goal else {
            return status(StatusKind::NoGoal, Some(StatusAction::SetGoal));
        };
        if is_empty && minutes.done.unwrap_or(0) == 0 {
            let source = self.plan.week(monday).map(|week| &week.source);
            let is_filled_by_usual = matches!(source, Some(Source::Usual | Source::None));
            let action = match self.plan.typical.iter().any(|week| week.is_usual) {
                true => (is_filled_by_usual
                    && can_bring_back(store.conn(), &self.plan, monday, self.today)?)
                .then_some(StatusAction::FillUsualWeek),
                false => Some(StatusAction::SetUpUsualWeek),
            };
            return status(StatusKind::NothingPlanned, action);
        }
        // One without a time may be long enough.
        if is_near(goal) || minutes.lacks_some {
            let undoes = adapting.is_some_and(|adapting| adapting.can_be_put_back);
            return status(
                StatusKind::OnTrack,
                undoes.then_some(StatusAction::StopMakingUp),
            );
        }
        match of(Outcome::NotDone) {
            Some((missed, _)) => status(StatusKind::Missed, mark(missed)),
            None => status(StatusKind::Short, None),
        }
    }

    /// None once the training is kept.
    fn bad_morning(&self) -> Option<StatusKind> {
        let Condition { signal, hurts } = self.moment.morning;
        match signal {
            _ if self.is_kept => None,
            _ if hurts => Some(StatusKind::Pain),
            Some(Signal::Red) => Some(StatusKind::Red),
            Some(Signal::Amber) => Some(StatusKind::Amber),
            _ => None,
        }
    }

    /// Whether it is a hard one today after a bad morning. A race is the user's to decide.
    fn is_at_risk(&self, workout: &Workout, completing: &Completing<'_>) -> bool {
        workout.draft.day == self.today
            && workout.draft.is_hard
            && !self.plan.has_race_on(self.today)
            && self.bad_morning().is_some()
            && self.actual.outcome(workout, completing, self.today) == Some(Outcome::Ahead)
    }

    fn day(
        &self,
        day: Date,
        adapting: Option<&Adapting>,
        completing: &Completing<'_>,
    ) -> TrainingDay {
        let workouts = self.of_day(day).map(|workout| {
            let outcome = self.outcome(workout, completing);
            let missed = adapting.and_then(|adapting| {
                let mut missed = adapting.missed.iter();
                let missed = missed.find(|missed| missed.workout.id == workout.id)?;
                // Nothing of what is held back or put back is left out.
                let is_spread = adapting.held_back.is_empty() && !adapting.is_put_back;
                is_spread.then_some((adapting, missed))
            });
            let moves = missed.map(|(adapting, _)| {
                let mut moves = moves(adapting, &self.plan);
                moves.retain(|moved| moved.from == day);
                moves
            });
            let moves = moves.unwrap_or_default();
            let moved = moves.iter().map(|moved| moved.amount);
            let left_out = missed.map(|(_, missed)| missed.amount.less(Amount::sum(moved)));
            let can_undo = !moves.is_empty() && adapting.is_some_and(|a| a.can_be_put_back);
            DayWorkout {
                actions: self.actions(workout, outcome.as_ref(), can_undo, completing),
                left_out: left_out.unwrap_or_default().in_steps(),
                moves,
                workout: workout.clone(),
                outcome,
            }
        });
        TrainingDay {
            day,
            workouts: workouts.collect(),
            extra: self.actual.extras(day, completing).cloned().collect(),
            dates: covering(&self.plan, day).cloned().collect(),
        }
    }

    fn actions(
        &self,
        workout: &Workout,
        outcome: Option<&Outcome>,
        can_undo: bool,
        completing: &Completing<'_>,
    ) -> Vec<DayAction> {
        let day = workout.draft.day;
        let is_past_week = day < monday_of(self.today);
        let easier = eased(workout).map(|_| DayAction::Easier);
        let can_move = !self.move_days(workout, completing).is_empty();
        let moves = can_move.then_some(DayAction::Move);
        match outcome {
            Some(Outcome::Ahead) if self.is_at_risk(workout, completing) => {
                vec![DayAction::Easier, DayAction::Rest, DayAction::Keep]
            }
            Some(Outcome::Ahead) => {
                let by_hand = day == self.today && !self.actual.has_watch();
                let done = by_hand.then_some(DayAction::MarkDone);
                let skip = Some(DayAction::Skip);
                [done, easier, moves, skip].into_iter().flatten().collect()
            }
            Some(Outcome::Waiting) => vec![DayAction::MarkDone, DayAction::Skip],
            Some(Outcome::NotDone | Outcome::Unknown) if !is_past_week => {
                let undo = can_undo.then_some(DayAction::StopMakingUp);
                let actions = [Some(DayAction::MarkDone), moves, undo];
                actions.into_iter().flatten().collect()
            }
            Some(Outcome::Skipped) if !is_past_week => vec![DayAction::Unskip],
            _ => Vec::new(),
        }
    }

    fn next(&self, day: Date, completing: &Completing<'_>) -> Option<NextDay> {
        let is_open = |workout: &&Workout| {
            workout.draft.day > day && self.outcome(workout, completing) == Some(Outcome::Ahead)
        };
        let day = self.plan.workouts.iter().find(is_open)?.draft.day;
        Some(NextDay {
            day,
            workouts: self.of_day(day).filter(is_open).cloned().collect(),
        })
    }

    fn move_days(&self, workout: &Workout, completing: &Completing<'_>) -> Vec<MoveDay> {
        let is_open = matches!(
            self.actual.outcome(workout, completing, self.today),
            Some(Outcome::Ahead | Outcome::Waiting | Outcome::Unknown | Outcome::NotDone)
        );
        if workout.race.is_some() || !is_open {
            return Vec::new();
        }
        let monday = monday_of(workout.draft.day);
        let next_monday = monday.saturating_add(7.days());
        let days = monday.series(1.day()).take(8);
        let days = days.filter(|day| *day >= self.today && *day != workout.draft.day);
        let days = days.filter(|day| self.plan.week(monday_of(*day)).is_some());
        let columns = self.columns(days, completing);
        let is_open = |part: &ColumnPart| {
            part.minutes > 0 && !matches!(part.state, PartState::Skipped | PartState::Missed)
        };
        let days = columns.into_iter().map(|day| MoveDay {
            is_next_week: day.day == next_monday,
            objection: self.objection(workout, day.day, completing),
            workouts: 1 + day.parts.iter().filter(|part| is_open(part)).count() as u32,
            is_proposed: false,
            day,
        });
        let mut days: Vec<_> = days.collect();
        if let Some(day) = days.iter_mut().find(|day| day.objection.is_none()) {
            day.is_proposed = true;
        }
        days
    }

    /// What else is done or still to do on a day.
    fn others<'a>(
        &'a self,
        workout: &'a Workout,
        day: Date,
        completing: &'a Completing<'_>,
    ) -> impl Iterator<Item = &'a Workout> {
        let others = self.of_day(day).filter(|other| other.id != workout.id);
        others.filter(|other| {
            let outcome = self.actual.outcome(other, completing, self.today);
            !matches!(outcome, None | Some(Outcome::Skipped | Outcome::NotDone))
        })
    }

    fn objection(
        &self,
        workout: &Workout,
        day: Date,
        completing: &Completing<'_>,
    ) -> Option<Objection> {
        let on_foot = workout.draft.kind.is_on_foot();
        let is_long = |workout: &Workout| workout.draft.minutes >= Some(LONG);
        let others = |day| self.others(workout, day, completing);
        let is_strain = workout.draft.is_hard || is_long(workout);
        let mut near = [day.yesterday(), Ok(day), day.tomorrow()]
            .into_iter()
            .flatten();
        let has = |kind| covering(&self.plan, day).any(|date| date.draft.kind == kind);
        if on_foot && has(DateKind::TimeOff) {
            Some(Objection::TimeOff)
        } else if has(DateKind::Race) {
            Some(Objection::Race)
        } else if is_strain && near.any(|day| others(day).any(|other| other.draft.is_hard)) {
            Some(Objection::NextToHard)
        } else if others(day).any(is_long) {
            Some(Objection::LongDay)
        } else if on_foot && others(day).any(|other| other.draft.kind.is_on_foot()) {
            Some(Objection::OnFoot)
        } else {
            None
        }
    }
}

fn covering(plan: &Plan, day: Date) -> impl Iterator<Item = &KeyDate> {
    plan.dates.iter().filter(move |date| date.draft.covers(day))
}

impl Bar {
    fn of(minutes: Progress) -> Self {
        let goal = minutes.target.filter(|goal| *goal > 0);
        let all = minutes.done.unwrap_or(0) + minutes.planned;
        let whole = all.max(goal.unwrap_or(0));
        let part = |part| share(part, whole).unwrap_or(0.0);
        Self {
            goal,
            done: minutes.done,
            planned: minutes.planned,
            done_share: part(minutes.done.unwrap_or(0)),
            planned_share: part(minutes.planned),
            goal_share: goal.filter(|goal| *goal < whole).map(part),
            lacks_some: minutes.lacks_some,
        }
    }
}

/// Which day takes how much from which: the first missed ones go first.
fn moves(adapting: &Adapting, plan: &Plan) -> Vec<Move> {
    let missed = adapting.missed.iter();
    let mut missing: Vec<_> = missed.map(|m| (m.workout.draft.day, m.amount)).collect();
    let mut moves = Vec::new();
    for change in &adapting.changes {
        let mut workouts = plan.workouts.iter();
        let Some(to) = workouts.find(|w| w.id == change.workout) else {
            continue;
        };
        let mut added = change.added;
        for (from, amount) in &mut missing {
            if !change.from.contains(from) {
                continue;
            }
            let part = Amount {
                minutes: added.minutes.min(amount.minutes),
                climb: added.climb.min(amount.climb),
            };
            [added, *amount] = [added.less(part), amount.less(part)];
            if part != Amount::default() {
                moves.push(Move {
                    from: *from,
                    to: to.draft.day,
                    amount: part,
                });
            }
        }
    }
    moves.sort_by_key(|moved| (moved.from, moved.to));
    moves
}

#[cfg(test)]
mod tests {
    use hugin_store::{activity, metric};
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{
        add_build_week, add_date, add_weeks, add_workout, build, done, edit, publish, store,
        workout,
    };
    use crate::{Kind, WeekDraft, WorkoutDraft, save_week};

    const MONDAY: Date = date(2026, 12, 28);

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(offset.days())
    }

    /// In the morning, just read.
    fn moment(today: Date) -> Moment {
        Moment {
            now: today.at(8, 0, 0, 0),
            read: Some(today.at(7, 0, 0, 0)),
            morning: Condition::default(),
            last: Condition::default(),
        }
    }

    fn filled() -> Store {
        let store = store();
        add_build_week(&store);
        for monday in [MONDAY, day(7)] {
            save_week(&store, &edit(day(-1)), monday, build(260)).unwrap();
        }
        store
    }

    /// Everything until yesterday is there.
    fn read_until(store: &Store, today: Date) {
        metric::set_complete(store.conn(), activity::COMPLETE, day(-60)..today).unwrap();
    }

    fn at(store: &Store, day: Date, moment: Moment) -> Training {
        training(store, day, moment).unwrap().unwrap()
    }

    fn status(store: &Store, moment: Moment) -> (StatusKind, bool) {
        let status = at(store, moment.now.date(), moment).week.status.unwrap();
        (status.kind, status.action.is_some())
    }

    #[test]
    fn the_first_status_that_applies_is_shown() {
        let store = filled();
        let today = day(2);
        let hurt = |signal, hurts| Moment {
            morning: Condition { signal, hurts },
            ..moment(today)
        };
        // Everything at once: the load of a run of four hours, and Tuesday not read yet.
        for (id, offset, load) in [(1, -30, 10.0), (2, -1, 400.0)] {
            let mut run = done(id, day(offset), "running", 240, 30_000);
            run.load = Some(load);
            publish(&store, &run);
        }
        read_until(&store, day(1));
        for (signal, hurts, expected) in [
            (Some(Signal::Red), true, StatusKind::Pain),
            (Some(Signal::Red), false, StatusKind::Red),
            (Some(Signal::Amber), false, StatusKind::Amber),
            (Some(Signal::Green), false, StatusKind::TooFast(4.0)),
        ] {
            assert_eq!(status(&store, hurt(signal, hurts)), (expected, true));
        }
        keep_today(&store, today).unwrap();
        let kept = status(&store, hurt(Some(Signal::Red), true));
        assert_eq!(kept.0, StatusKind::TooFast(4.0));

        // The same without the load.
        let store = filled();
        read_until(&store, day(1));
        assert_eq!(
            status(&store, moment(today)),
            (StatusKind::Waiting(day(1)), true)
        );
        read_until(&store, today);
        // 40 of 260 min are missed, and go to Friday but for what does not fit.
        let training = at(&store, day(1), moment(today));
        let status_of = |training: &Training| training.week.status.clone().unwrap().kind;
        assert_eq!(status_of(&training), StatusKind::OnTrack);
        let [moved] = training.week.moves.as_slice() else {
            panic!("{:?}", training.week.moves);
        };
        assert_eq!((moved.from, moved.to), (day(1), day(4)));
        let missed = &training.day.workouts[0];
        assert_eq!(
            missed.actions,
            [
                DayAction::MarkDone,
                DayAction::Move,
                DayAction::StopMakingUp
            ]
        );
        assert_eq!(
            moved.amount.minutes + missed.left_out.minutes,
            missed.workout.draft.minutes.unwrap()
        );
        assert_eq!(missed.moves, training.week.moves);
        crate::put_back(&store, 1, today).unwrap();
        assert_eq!(status(&store, moment(today)), (StatusKind::Missed, true));

        // In the evening it waits, unless it was read since.
        let evening = |read: i8| Moment {
            now: today.at(18, 30, 0, 0),
            read: Some(today.at(read, 0, 0, 0)),
            ..moment(today)
        };
        assert_eq!(status(&store, evening(7)).0, StatusKind::Waiting(today));
        assert_eq!(status(&store, evening(18)).0, StatusKind::Missed);
    }

    #[test]
    fn a_week_without_a_goal_or_workouts_says_what_is_next() {
        let store = store();
        add_weeks(&store, &[MONDAY, day(7)]);
        assert_eq!(status(&store, moment(MONDAY)), (StatusKind::NoGoal, true));
        let week_of = |minutes| WeekDraft {
            minutes: Some(minutes),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(MONDAY), MONDAY, week_of(100)).unwrap();
        let action = || {
            at(&store, MONDAY, moment(MONDAY))
                .week
                .status
                .unwrap()
                .action
        };
        assert_eq!(action(), Some(StatusAction::SetUpUsualWeek));
        // It used no usual week before there was one, and what was deleted from it comes back.
        let filled = crate::fixture::store();
        add_weeks(&filled, &[MONDAY]);
        save_week(&filled, &edit(MONDAY), MONDAY, week_of(100)).unwrap();
        add_build_week(&filled);
        for _again in 0..2 {
            filled
                .conn()
                .execute(
                    "UPDATE plan_workout SET deleted_at = 1, state = 'removed'",
                    (),
                )
                .unwrap();
            let week = at(&filled, MONDAY, moment(MONDAY)).week;
            assert_eq!(
                week.status.unwrap().action,
                Some(StatusAction::FillUsualWeek)
            );
            let fill = crate::Change::FillWeek(MONDAY);
            crate::make_change(&filled, &edit(MONDAY), Condition::default(), fill).unwrap();
            assert_ne!(crate::fixture::minutes(&filled, MONDAY), []);
        }
        let run = WorkoutDraft {
            minutes: Some(89),
            ..workout(day(3), Kind::Run)
        };
        let id = add_workout(&store, run.clone());
        assert_eq!(status(&store, moment(MONDAY)), (StatusKind::Short, false));
        let longer = WorkoutDraft {
            minutes: Some(90),
            ..run
        };
        crate::save_workout(&store, &id, 1, None, longer).unwrap();
        assert_eq!(status(&store, moment(MONDAY)), (StatusKind::OnTrack, false));
        // Over: nothing is known, then it was enough, then not.
        let past = || at(&store, MONDAY, moment(day(8))).week.status;
        assert_eq!(past(), None);
        publish(&store, &done(1, day(3), "running", 95, 12_000));
        read_until(&store, day(8));
        assert_eq!(past().unwrap().kind, StatusKind::Good(-5));
        publish(&store, &done(1, day(3), "running", 70, 12_000));
        assert_eq!(past().unwrap().kind, StatusKind::Under(-30));
    }

    #[test]
    fn using_the_usual_week_keeps_own_entries_and_is_offered_while_it_helps() {
        let store = store();
        add_build_week(&store);
        let today = day(-1);
        for monday in [MONDAY, day(7)] {
            let usual = WeekDraft {
                source: Source::Usual,
                ..build(260)
            };
            save_week(&store, &edit(today), monday, usual).unwrap();
        }
        store
            .conn()
            .execute(
                "UPDATE plan_workout SET deleted_at = 1, state = 'removed'",
                (),
            )
            .unwrap();
        let rest = WorkoutDraft {
            note: Some("Moving house".to_owned()),
            ..workout(day(2), Kind::Rest)
        };
        let own = add_workout(&store, rest);
        let action = |offset| {
            let week = at(&store, day(offset), moment(today)).week;
            week.status.unwrap().action
        };
        let use_usual = Some(StatusAction::FillUsualWeek);
        assert_eq!([action(0), action(7)], [use_usual.clone(), use_usual]);
        let fill = crate::Change::FillWeek(MONDAY);
        crate::make_change(&store, &edit(today), Condition::default(), fill).unwrap();
        let week = crate::fixture::workouts(&store, MONDAY);
        let kept = week.iter().find(|w| w.id == own).unwrap();
        assert_eq!(kept.draft.note.as_deref(), Some("Moving house"));
        assert!(week.len() > 1);
        // Nothing of a usual week that only runs is filled in days off.
        let runs = crate::fixture::typical(jiff::civil::Weekday::Tuesday, Kind::Run, 40, 6000, 0);
        crate::fixture::add_typical_week(&store, "Runs", vec![runs]);
        crate::set_usual_week(&store, &edit(today), "Runs").unwrap();
        add_date(&store, "Holiday", DateKind::TimeOff, day(7), day(13));
        assert_eq!(action(7), None);
    }

    #[test]
    fn a_week_is_only_made_easier_while_it_has_days_left() {
        let store = filled();
        for (id, offset, load) in [(1, -30, 10.0), (2, 0, 400.0)] {
            let mut run = done(id, day(offset), "running", 240, 30_000);
            run.load = Some(load);
            publish(&store, &run);
        }
        let easier = |offset| status(&store, moment(day(offset)));
        assert_eq!(easier(5), (StatusKind::TooFast(4.0), true));
        assert_eq!(easier(6), (StatusKind::TooFast(4.0), false));
    }

    #[test]
    fn a_day_offers_what_can_be_done_about_it() {
        let store = filled();
        read_until(&store, MONDAY);
        let actions = |offset, moment| {
            let day = at(&store, day(offset), moment).day;
            let actions = day.workouts.iter().map(|w| w.actions.clone());
            actions.collect::<Vec<_>>().concat()
        };
        use DayAction::*;
        let today = day(2);
        let tired = Moment {
            morning: Condition {
                signal: Some(Signal::Amber),
                hurts: false,
            },
            ..moment(today)
        };
        assert_eq!(actions(2, moment(today)), [Easier, Move, Skip]);
        assert_eq!(actions(2, tired), [Easier, Rest, Keep]);
        assert_eq!(actions(4, tired), [Easier, Move, Skip]);
        assert_eq!(actions(1, moment(today)), [MarkDone, Skip]);
        assert_eq!(actions(1, moment(day(8))), [MarkDone, Skip]);
        publish(&store, &done(1, day(1), "running", 40, 6000));
        assert_eq!(actions(1, moment(today)), []);
        keep_today(&store, today).unwrap();
        assert_eq!(actions(2, tired), [Easier, Move, Skip]);
        store
            .conn()
            .execute("DELETE FROM metric_complete", ())
            .unwrap();
        assert_eq!(actions(2, moment(today)), [MarkDone, Easier, Move, Skip]);
        assert_eq!(actions(1, moment(day(8))), []);
    }

    #[test]
    fn moving_says_what_speaks_against_a_day() {
        let store = store();
        add_weeks(&store, &[MONDAY, day(7)]);
        let sized = |offset, kind, minutes, is_hard| {
            let draft = WorkoutDraft {
                minutes: Some(minutes),
                is_hard,
                ..workout(day(offset), kind)
            };
            add_workout(&store, draft)
        };
        let hard = sized(1, Kind::Run, 50, true);
        let easy = sized(1, Kind::Run, 40, false);
        let strength = sized(1, Kind::Strength, 40, false);
        sized(2, Kind::Strength, 30, false);
        let ride = sized(3, Kind::Bike, 60, true);
        sized(5, Kind::Hike, 120, false);
        add_date(&store, "Hut", DateKind::TimeOff, day(6), day(6));
        let objections = |id: &str| {
            let days = move_days(&store, id, moment(day(1))).unwrap().into_iter();
            let days = days.map(|day| (day.objection, day.workouts, day.is_proposed));
            days.collect::<Vec<_>>()
        };
        let (near, long, off) = (
            Some(Objection::NextToHard),
            Some(Objection::LongDay),
            Some(Objection::TimeOff),
        );
        // Wednesday to Sunday, and the next Monday.
        assert_eq!(
            objections(&hard),
            [
                (near, 2, false),
                (near, 2, false),
                (near, 1, false),
                (long, 2, false),
                (off, 1, false),
                (None, 1, true),
            ]
        );
        assert_eq!(
            objections(&easy),
            [
                (None, 2, true),
                (None, 2, false),
                (None, 1, false),
                (long, 2, false),
                (off, 1, false),
                (None, 1, false),
            ]
        );
        assert_eq!(objections(&strength)[4], (None, 1, false));
        // What is skipped is not in the way.
        let skip = crate::Change::SkipWorkout(ride);
        crate::make_change(&store, &edit(day(1)), Condition::default(), skip).unwrap();
        assert_eq!(objections(&hard)[..2], [(None, 2, true), (None, 1, false)]);
        publish(&store, &done(1, day(1), "running", 50, 8000));
        assert_eq!(objections(&hard), []);
    }
}
