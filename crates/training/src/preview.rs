//! What changes from one state of the plan to another.

use std::collections::HashSet;

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::Number;
use crate::TrainingError;
use crate::actual::{Actual, Completing, Outcome, Progress, own_without_climb};
use crate::adapt::{Condition, adapt};
use crate::column::{
    Column, ColumnPart, PartState, columns, scale, typical_columns, usual_minutes,
};
use crate::fill::MINUTES_STEP;
use crate::hint::{Hint, hints};
use crate::plan::{
    DateDraft, Kind, Plan, Source, WeekDraft, Workout, WorkoutDraft, monday_of, sunday_of,
};
use crate::refill::set_by_hand;
use crate::size::{self, OnFoot, SizeChange, Sizes};
use crate::typical::{TypicalWeek, TypicalWeekDraft, TypicalWorkout};
use crate::undo::{Rows, Undo};

/// Everything that changes, also what filling and adapting then do by themselves. Old ones are read
/// again, so a field added here or in what it holds needs a default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preview {
    pub weeks: Vec<WeekPreview>,
    /// By day. Their sizes are those the screens show.
    pub workouts: Vec<Changed<WorkoutDraft>>,
    pub dates: Vec<Changed<DateDraft>>,
    pub typical_weeks: Vec<TypicalWeekPreview>,
    /// The seven days of each of the weeks but those that only have other hints, before and after on
    /// the same scale. Without ids.
    pub pictures: Vec<Picture>,
    /// On which another workout or date is then.
    pub changed_days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub monday: Date,
    pub before: Vec<Column>,
    pub after: Vec<Column>,
}

impl Picture {
    /// The one day that has something before and nothing afterwards.
    pub fn freed_day(&self) -> Option<Date> {
        let both = self.before.iter().zip(&self.after);
        let mut freed = both.filter(|(old, new)| !is_free(old) && is_free(new));
        let day = freed.next()?.0.day;
        freed.next().is_none().then_some(day)
    }

    /// What is planned and stays as it is, but for what is called the same as something that does not.
    pub fn kept(&self) -> Vec<&ColumnPart> {
        let called = |part: &ColumnPart| (part.kind, part.is_hard, part.is_long && !part.is_hard);
        let both = self.before.iter().zip(&self.after);
        let (same, others): (Vec<_>, Vec<_>) = both.partition(|(old, new)| old.parts == new.parts);
        let others = others
            .iter()
            .flat_map(|(old, new)| old.parts.iter().chain(&new.parts));
        let others: Vec<_> = others.map(called).collect();
        let mut kept: Vec<&ColumnPart> = Vec::new();
        for part in same.iter().flat_map(|(_, new)| &new.parts) {
            let is_new = !kept.iter().any(|other| called(other) == called(part));
            let is_to_do = part.state == PartState::Planned && part.kind != Kind::Rest;
            if is_to_do && is_new && !others.contains(&called(part)) {
                kept.push(part);
            }
        }
        kept
    }

    /// What is done and planned on foot afterwards, with a guess for what has no time but a race, as
    /// filling counts it.
    fn usual_minutes(&self) -> u32 {
        let parts = self.after.iter().flat_map(|column| &column.parts);
        let is_left = |part: &&ColumnPart| {
            let is_open_race = part.is_race && part.is_guess;
            part.kind.is_on_foot()
                && !is_open_race
                && !matches!(part.state, PartState::Missed | PartState::Skipped)
        };
        parts.filter(is_left).map(|part| part.minutes).sum()
    }

    fn scale(&mut self) {
        let all = self.before.iter_mut().chain(&mut self.after);
        scale(&mut all.collect::<Vec<_>>());
    }
}

fn is_free(column: &Column) -> bool {
    column.parts.iter().all(|part| part.kind == Kind::Rest)
}

/// A usual week before and after it is edited, from the Monday `monday` on.
pub fn typical_picture(
    before: &TypicalWeekDraft,
    after: &TypicalWeekDraft,
    monday: Date,
) -> Picture {
    let mut picture = Picture {
        monday,
        before: typical_columns(before, monday),
        after: typical_columns(after, monday),
    };
    picture.scale();
    picture
}

/// At least one of the two is there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Changed<T> {
    pub before: Option<T>,
    pub after: Option<T>,
    /// Whether it was proposed itself, and does not only follow from that.
    pub is_proposed: bool,
}

/// All that changes in it was proposed itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypicalWeekPreview {
    pub name: String,
    pub is_new: bool,
    /// Without ids.
    pub workouts: Vec<Changed<TypicalWorkout>>,
}

/// A week that changes, or that has other hints or workouts afterwards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekPreview {
    pub monday: Date,
    /// None if it is not in the plan.
    pub before: Option<WeekSums>,
    pub after: Option<WeekSums>,
}

/// In `draft` another typical week than the usual one has its name instead of its id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekSums {
    pub draft: WeekDraft,
    /// What is done and still planned on foot, as the week shows it.
    pub minutes: u32,
    /// Whether something in it has no time, so that it is at least this. It was only said of races.
    #[serde(default, alias = "lacks_race")]
    pub lacks_time: bool,
    /// The same in metres.
    #[serde(default)]
    pub distance: u32,
    /// Also of one stored without a distance.
    #[serde(default = "yes")]
    pub lacks_distance: bool,
    /// How much of `minutes` is done.
    #[serde(default)]
    pub done: u32,
    /// On foot and touring.
    pub climb: u32,
    /// The longest day on foot in metres.
    pub longest: u32,
    /// Why the hours do not get less.
    #[serde(default)]
    pub floors: Vec<Floor>,
    pub hints: Vec<Hint>,
}

fn yes() -> bool {
    true
}

/// What keeps some of the hours of a week that is made smaller.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Floor {
    /// This is done already.
    Done,
    Race,
    /// What the user entered or changed.
    Own,
    Hard,
    /// It keeps the distance of the longest day.
    Long,
    /// What is planned today.
    Today,
    /// An easy one gets no less than half its usual time.
    Half,
}

impl WeekSums {
    fn sizes(&self) -> Sizes {
        Sizes::of_sums(
            (self.minutes, self.lacks_time),
            (self.distance, self.lacks_distance),
        )
    }

    /// What is done and planned on foot. None if that has neither times nor distances.
    pub fn on_foot(&self) -> Option<OnFoot> {
        let sizes = self.sizes();
        sizes.on_foot(sizes.number(Number::WeekMinutes))
    }
}

impl WeekPreview {
    /// What is done and planned on foot, before and after.
    pub fn sums(&self) -> Option<SizeChange> {
        let [before, after] = [&self.before, &self.after];
        size::change(
            before.as_ref().map(WeekSums::sizes),
            after.as_ref().map(WeekSums::sizes),
        )
    }

    /// The hours that are left in spite of a smaller goal, as far as it has times.
    pub fn least(&self) -> Option<u32> {
        let after = self.after.as_ref()?;
        Some(after.minutes).filter(|minutes| after.draft.minutes.is_some_and(|new| *minutes > new))
    }

    /// The new goal for its hours if it is a smaller one.
    fn smaller_goal(&self) -> Option<u32> {
        let goal = |sums: &Option<WeekSums>| sums.as_ref()?.draft.minutes;
        let (old, new) = goal(&self.before).zip(goal(&self.after))?;
        (new < old).then_some(new)
    }
}

impl Preview {
    /// The last day of the weeks it adds to the plan, if it does nothing else to weeks.
    pub fn added_until(&self) -> Option<Date> {
        let is_new = self.weeks.iter().all(|week| week.before.is_none());
        self.weeks
            .last()
            .filter(|_| is_new)
            .map(|w| sunday_of(w.monday))
    }

    /// What says what happens to one of its weeks: another goal for its hours, else what it has on
    /// foot. None if that says nothing: some of it is not known, or it has nothing while other
    /// workouts stay.
    pub fn size_change(&self, week: &WeekPreview) -> Option<SizeChange> {
        let goal = |sums: &Option<WeekSums>| sums.as_ref().and_then(|sums| sums.draft.minutes);
        let goals = [goal(&week.before), goal(&week.after)];
        if let [Some(old), Some(new)] = goals
            && old != new
        {
            let [before, after] = goals;
            return Some(SizeChange {
                number: Number::WeekMinutes,
                before,
                after,
            });
        }
        let picture = self.picture_of(week.monday);
        let is_free = picture.is_none_or(|picture| picture.after.iter().all(is_free));
        let has_some = |amount: Option<u32>| amount > Some(0);
        let sums = week.sums();
        sums.filter(|sums| has_some(sums.after) || (has_some(sums.before) && is_free))
    }

    /// Whether a week gets a smaller goal for its hours that has room for all as it is, km with the
    /// time they usually take.
    pub fn fits(&self, week: &WeekPreview) -> bool {
        let picture = self.picture_of(week.monday);
        picture
            .zip(week.smaller_goal())
            .is_some_and(|(picture, new)| {
                let mut both = picture.before.iter().zip(&picture.after);
                let mut parts = picture.after.iter().flat_map(|column| &column.parts);
                both.all(|(old, new)| old.parts == new.parts)
                    && !parts.any(|part| part.is_race && part.is_guess)
                    && (1..=new).contains(&picture.usual_minutes())
            })
    }

    /// Why it does not get as few hours as chosen, km again with their usual time. Empty if it does,
    /// or does not get fewer.
    pub fn floors<'a>(&self, week: &'a WeekPreview) -> &'a [Floor] {
        let Some((new, after)) = week.smaller_goal().zip(week.after.as_ref()) else {
            return &[];
        };
        let usual = self.picture_of(week.monday).map(Picture::usual_minutes);
        // Km are not rounded to whole steps of time.
        if week.least().is_some() || usual > Some(new + MINUTES_STEP) {
            &after.floors
        } else {
            &[]
        }
    }

    fn picture_of(&self, monday: Date) -> Option<&Picture> {
        self.pictures
            .iter()
            .find(|picture| picture.monday == monday)
    }

    /// Whether the first of the pictures shows all there is to see of a changed workout: it lies in
    /// that week, and its column looks different.
    pub fn is_pictured(&self, workout: &Changed<WorkoutDraft>) -> bool {
        let look = |draft: &WorkoutDraft| (draft.day, draft.kind, draft.is_hard, draft.minutes);
        let sides = [&workout.before, &workout.after];
        let [before, after] = sides.map(|side| side.as_ref().map(look));
        let week = self.pictures.first().map(|picture| picture.monday);
        let mut days = sides.into_iter().flatten().map(|draft| draft.day);
        before != after && days.all(|day| week == Some(monday_of(day)))
    }
}

/// What `change` leads to, with what filling and adapting then do, and what takes it back. `proposed`
/// are the ids of what is changed itself. `last` is as for [`adapt`].
pub(crate) fn compared<E: From<TrainingError>>(
    store: &Store,
    today: Date,
    last: Condition,
    proposed: &[String],
    change: impl FnOnce() -> Result<(), E>,
) -> Result<(Preview, Undo), E> {
    adapt(store, today, last)?;
    let before = Known::load(store, today)?;
    let rows = Rows::load(store.conn()).map_err(TrainingError::from)?;
    change()?;
    adapt(store, today, last)?;
    let after = Known::load(store, today)?;
    let undo = rows
        .undo(store.conn(), &before, &after)
        .map_err(TrainingError::from)?;
    Ok((before.compared(&after, proposed), undo))
}

/// What is there to change, as the user sees it.
pub(crate) struct Known {
    pub planned: Plan,
    /// As the screens show it, with its workouts in the same order.
    pub shown: Plan,
    actual: Actual,
    without_climb: HashSet<String>,
    /// The ids of those the user entered or changed.
    own: HashSet<String>,
    /// The ids of the workouts that can still change.
    pub open: Vec<String>,
    pub today: Date,
}

impl Known {
    /// The ids of the workouts that are done.
    pub fn done(&self) -> Vec<String> {
        let completing = self.actual.completing(&self.shown.workouts);
        let is_done = |workout: &&Workout| {
            let outcome = self.actual.outcome(workout, &completing, self.today);
            matches!(outcome, Some(Outcome::Done { .. }))
        };
        let done = self.shown.workouts.iter().filter(is_done);
        done.map(|workout| workout.id.clone()).collect()
    }

    pub fn load(store: &Store, today: Date) -> Result<Self, TrainingError> {
        let conn = store.conn();
        let planned = Plan::load(conn)?;
        let shown = Plan::adapted(conn)?;
        let actual = Actual::load(conn)?;
        let completing = actual.completing(&shown.workouts);
        let is_open = |workout: &&Workout| {
            let outcome = actual.outcome(workout, &completing, today);
            workout.draft.day >= today && matches!(outcome, None | Some(Outcome::Ahead))
        };
        let open = shown
            .workouts
            .iter()
            .filter(is_open)
            .map(|w| w.id.clone())
            .collect();
        Ok(Self {
            planned,
            shown,
            open,
            own: set_by_hand(store)?.into_iter().collect(),
            without_climb: own_without_climb(conn)?,
            actual,
            today,
        })
    }

    fn compared(&self, after: &Self, proposed: &[String]) -> Preview {
        let drafts = |known: &Self| -> Vec<_> {
            let workouts = known.shown.workouts.iter();
            workouts.map(|w| (w.id.clone(), w.draft.clone())).collect()
        };
        let mut workouts = changed(drafts(self), drafts(after), proposed);
        workouts.sort_by_key(|w| w.before.as_ref().or(w.after.as_ref()).map(|w| w.day));
        let dates = |known: &Self| -> Vec<_> {
            let dates = known.planned.dates.iter();
            dates.map(|d| (d.id.clone(), d.draft.clone())).collect()
        };
        let dates = changed(dates(self), dates(after), proposed);
        let weeks = self.weeks_compared(after, &workouts);
        let days = workouts
            .iter()
            .flat_map(|w| w.before.iter().chain(&w.after));
        let mut days: Vec<_> = days.map(|w| w.day).collect();
        for date in dates.iter().flat_map(|d| d.before.iter().chain(&d.after)) {
            days.extend(
                date.first_day
                    .series(1.day())
                    .take_while(|day| *day <= date.last_day),
            );
        }
        days.sort_unstable();
        days.dedup();
        Preview {
            pictures: self.pictures(after, &weeks),
            changed_days: days.len() as u32,
            weeks,
            workouts,
            dates,
            typical_weeks: self.typical_compared(after),
        }
    }

    fn pictures(&self, after: &Self, weeks: &[WeekPreview]) -> Vec<Picture> {
        let [completing, completing_after] =
            [self, after].map(|known| known.actual.completing(&known.shown.workouts));
        let pictures = weeks.iter().map(|WeekPreview { monday, .. }| {
            let columns = |known: &Self, completing: &Completing<'_>| {
                let days = monday.series(1.day()).take(7);
                let mut columns =
                    columns(&known.shown, &known.actual, completing, days, known.today);
                let parts = columns.iter_mut().flat_map(|column| &mut column.parts);
                parts.for_each(|part| part.workout = None);
                columns
            };
            Picture {
                monday: *monday,
                before: columns(self, &completing),
                after: columns(after, &completing_after),
            }
        });
        let mut pictures: Vec<_> = pictures.collect();
        // One that only has another hint has nothing to show.
        let is_other = |week: &WeekPreview| {
            let [before, after] = [&week.before, &week.after].map(|sums| {
                sums.as_ref()
                    .map(|sums| (&sums.draft, sums.minutes, sums.climb))
            });
            before != after
        };
        let mut weeks = weeks.iter();
        pictures.retain(|picture| {
            weeks.next().is_some_and(is_other) || picture.before != picture.after
        });
        pictures.iter_mut().for_each(Picture::scale);
        pictures
    }

    fn typical_compared(&self, after: &Self) -> Vec<TypicalWeekPreview> {
        let drafts = |week: &TypicalWeek| -> Vec<_> {
            let workouts = week.draft.workouts.iter().map(|workout| {
                let id = workout.id.clone().unwrap_or_default();
                (
                    id,
                    TypicalWorkout {
                        id: None,
                        ..workout.clone()
                    },
                )
            });
            workouts.collect()
        };
        let weeks = after.planned.typical.iter().map(|week| {
            let old = self.planned.typical.iter().find(|old| old.id == week.id);
            let workouts = changed(old.map(drafts).unwrap_or_default(), drafts(week), &[]);
            TypicalWeekPreview {
                name: week.draft.name.clone(),
                is_new: old.is_none(),
                workouts: workouts
                    .into_iter()
                    .map(|workout| Changed {
                        is_proposed: true,
                        ..workout
                    })
                    .collect(),
            }
        });
        weeks
            .filter(|week| week.is_new || !week.workouts.is_empty())
            .collect()
    }

    fn weeks_compared(&self, after: &Self, workouts: &[Changed<WorkoutDraft>]) -> Vec<WeekPreview> {
        let mondays = |known: &Self| -> Vec<Date> {
            let weeks = known.planned.weeks.iter().map(|(monday, _)| *monday);
            weeks.filter(|m| sunday_of(*m) >= known.today).collect()
        };
        let mut all = mondays(self);
        all.extend(mondays(after));
        all.sort_unstable();
        all.dedup();
        let has_workout = |monday: Date| {
            let drafts = workouts
                .iter()
                .flat_map(|w| w.before.iter().chain(&w.after));
            drafts.into_iter().any(|w| monday_of(w.day) == monday)
        };
        let [completing, completing_after] =
            [self, after].map(|known| known.actual.completing(&known.shown.workouts));
        let weeks = all.into_iter().map(|monday| WeekPreview {
            monday,
            before: self.week(monday, &completing),
            after: after.week(monday, &completing_after),
        });
        weeks
            .filter(|week| week.before != week.after || has_workout(week.monday))
            .collect()
    }

    fn week(&self, monday: Date, completing: &Completing<'_>) -> Option<WeekSums> {
        let mut draft = self.planned.week(monday)?.clone();
        if let Source::Other(id) = &mut draft.source
            && let Some(typical) = self
                .planned
                .typical
                .iter()
                .find(|typical| typical.id == *id)
        {
            id.clone_from(&typical.draft.name);
        }
        let totals = self.actual.totals(
            monday,
            &self.shown,
            completing,
            self.today,
            &self.without_climb,
        );
        let open = self.shown.workouts.iter();
        let open = open.filter(|w| monday_of(w.draft.day) == monday && self.open.contains(&w.id));
        let mut floors: Vec<_> = open.filter_map(|w| self.floor(w)).collect();
        if totals.minutes.done > Some(0) {
            floors.push(Floor::Done);
        }
        floors.sort_by_key(|floor| *floor as u8);
        floors.dedup();
        let longest = totals.longest;
        let sum = |progress: Progress| progress.done.unwrap_or(0) + progress.planned;
        Some(WeekSums {
            draft,
            minutes: sum(totals.minutes),
            lacks_time: totals.minutes.lacks_some(),
            distance: sum(totals.distance),
            lacks_distance: totals.distance.lacks_some(),
            done: totals.minutes.done.unwrap_or(0),
            climb: sum(totals.climb),
            longest: longest.done.unwrap_or(0).max(longest.planned),
            floors,
            hints: hints(&self.planned, monday),
        })
    }

    /// Why one still to come takes the time it does.
    fn floor(&self, workout: &Workout) -> Option<Floor> {
        let is_open_race = workout.race.is_some() && workout.draft.minutes.is_none();
        if !workout.draft.kind.is_on_foot() || is_open_race || usual_minutes(&workout.draft) == 0 {
            return None;
        }
        Some(match workout {
            _ if workout.race.is_some() => Floor::Race,
            _ if self.own.contains(&workout.id) => Floor::Own,
            _ if workout.draft.is_hard => Floor::Hard,
            _ if workout.is_long_one => Floor::Long,
            _ if workout.draft.day == self.today => Floor::Today,
            _ => Floor::Half,
        })
    }
}

/// Those that differ, the old ones in their order and then the new.
fn changed<T: PartialEq>(
    before: Vec<(String, T)>,
    mut after: Vec<(String, T)>,
    proposed: &[String],
) -> Vec<Changed<T>> {
    let mut all = Vec::new();
    for (id, before) in before {
        let index = after.iter().position(|(other, _)| *other == id);
        let after = index.map(|index| after.remove(index).1);
        if after.as_ref() != Some(&before) {
            all.push(Changed {
                before: Some(before),
                after,
                is_proposed: proposed.contains(&id),
            });
        }
    }
    all.extend(after.into_iter().map(|(id, after)| Changed {
        before: None,
        after: Some(after),
        is_proposed: proposed.contains(&id),
    }));
    all
}
