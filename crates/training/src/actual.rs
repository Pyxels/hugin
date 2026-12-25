//! The plan against what was done: which activity completes which workout, and what a week adds up
//! to.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use hugin_store::{Store, activity, metric};
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::Connection;
use uuid::Uuid;

use crate::activity::{Activity, activities, whole_minutes};
use crate::fill::{CLIMB_STEP, MINUTES_STEP};
use crate::load::{EasyShare, easy_share, is_mostly_above_easy};
use crate::plan::{Kind, Plan, WORKOUTS, Workout, WorkoutDraft, monday_of, sunday_of};
use crate::size::OnFoot;
use crate::view::share;
use crate::{Number, TrainingError};

named!(
    /// How a workout was done, as the user said.
    How: Activity "activity" Done "done" Skipped "skipped"
);

/// What the user said about a workout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ByHand {
    /// This one completes it. While Garmin does not have it, the workout is matched as others are.
    Activity(i64),
    /// It is done. Its planned values count until an activity matches it, and then that one does.
    /// Before its day it counts for nothing.
    Done,
    /// It is skipped on purpose. Only one linked by hand completes it.
    Skipped,
}

/// What the user puts right about a workout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Correction {
    /// This activity completes it.
    Link(i64),
    /// This one does not. Another one can still match it.
    Unlink(i64),
    /// It is done.
    Mark,
    /// It is neither done nor skipped on purpose after all.
    Unmark,
    /// Forgets what was linked and unlinked.
    Automatic,
}

/// A workout against what was done.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// It is of today or a day to come, and not done yet.
    Ahead,
    /// Its day is over, but the watch has not uploaded it to its end. For a week, then it is unknown.
    Waiting,
    /// Its day is over, and there is nothing from Garmin for it.
    Unknown,
    NotDone,
    /// On purpose.
    Skipped,
    Done {
        /// None if it is only marked as done, then its planned values count.
        activity: Option<Activity>,
        /// Less than half of what was planned, and not marked as done.
        is_shorter: bool,
        /// An easy run with more than half of its time above zone 2.
        is_faster: bool,
    },
}

#[derive(Debug, PartialEq)]
pub struct WeekActual {
    pub monday: Date,
    /// None outside the plan.
    pub totals: Option<Totals>,
    /// In the plan or not. None if neither Garmin nor the user says anything about the week.
    pub done: Option<Done>,
    /// Of all activities on foot. None without any heart rate.
    pub easy_share: Option<EasyShare>,
    /// From Monday to Sunday.
    pub days: Vec<DayActual>,
}

/// What was done in a week, workouts marked as done included. Each is None if none of what was done
/// has a value for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Done {
    /// Moving on foot.
    pub minutes: Option<u32>,
    /// On foot and touring.
    pub climb: Option<u32>,
    /// On foot, in metres.
    pub distance: Option<u32>,
    /// Garmin's training load of everything.
    pub load: Option<f64>,
}

/// The targets of a week with what is done and still planned.
#[derive(Debug, PartialEq)]
pub struct Totals {
    /// Whether Garmin or the user says anything about what was done.
    pub is_known: bool,
    /// Moving on foot.
    pub minutes: Progress,
    /// On foot and touring.
    pub climb: Progress,
    /// The distance on foot of the longest day.
    pub longest: Progress,
    /// All the distance on foot, without a target.
    pub distance: Progress,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub target: Option<u32>,
    /// None if it is not known, also when none of the activities has a value for it.
    pub done: Option<u32>,
    /// Of the workouts ahead and those the watch may still upload, or of all while nothing is known
    /// of the week. For the longest day, the longest one with such a workout, together with what is
    /// done on it.
    pub planned: u32,
    /// Both together, or for the longest day the longest there will be.
    pub total: u32,
    /// Of the target, at most 1 and 0 if it is not known. None without a target.
    pub done_share: Option<f64>,
    /// How much further what is planned leads. Both together are at most 1.
    pub planned_share: Option<f64>,
    /// In a week with a typical week that is not over: how much more than the target both are
    /// together, less below 0. None if it fits. Never for the longest day.
    pub off: Option<i32>,
    /// Whether something that is planned has no value, so that it is more than it says.
    pub lacks_planned: bool,
    /// The same for something that is done, also if nothing of it has one.
    pub lacks_done: bool,
}

impl Progress {
    /// Whether all of it is at least what it says, so that nobody can say that it is too little.
    pub fn lacks_some(&self) -> bool {
        self.lacks_planned || self.lacks_done
    }
}

#[derive(Debug, PartialEq)]
pub struct DayActual {
    pub day: Date,
    pub workouts: Vec<WorkoutActual>,
    /// The activities of the day that complete no workout. They count too.
    pub extra: Vec<Activity>,
}

#[derive(Debug, PartialEq)]
pub struct WorkoutActual {
    pub workout: Workout,
    /// None for a rest.
    pub outcome: Option<Outcome>,
}

/// What the sheet of a workout shows and offers.
#[derive(Debug, PartialEq)]
pub struct WorkoutSheet {
    pub outcome: Outcome,
    pub by_hand: Option<ByHand>,
    /// Whether something was linked or unlinked, which [`Correction::Automatic`] forgets.
    pub is_corrected: bool,
    /// The other activities of its week, which can be linked: those of its day first, then in their
    /// order.
    pub choices: Vec<Choice>,
    /// It is not done and not in days to come.
    pub can_be_marked: bool,
    /// What was measured beside what was planned, of those both have.
    pub measures: Vec<Measure>,
}

/// The shares are of one bar, which the larger one nearly fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    pub number: Number,
    pub done: u32,
    pub planned: u32,
    pub done_share: f64,
    pub planned_share: f64,
}

impl Measure {
    const FILLED: f64 = 0.95;

    /// Of those that both have.
    pub(crate) fn all(done: &Activity, planned: &WorkoutDraft) -> Vec<Self> {
        let measures = [
            Self::new(Number::WorkoutMinutes, done.minutes(), planned.minutes),
            Self::new(Number::WorkoutDistance, done.distance(), planned.distance),
            Self::new(Number::WorkoutClimb, done.climb(), planned.climb),
        ];
        measures.into_iter().flatten().collect()
    }

    fn new(number: Number, done: Option<u32>, planned: Option<u32>) -> Option<Self> {
        let (done, planned) = (done?, planned.filter(|planned| *planned > 0)?);
        let part = |value| Self::FILLED * f64::from(value) / f64::from(done.max(planned));
        Some(Self {
            number,
            done,
            planned,
            done_share: part(done),
            planned_share: part(planned),
        })
    }
}

#[derive(Debug, PartialEq)]
pub struct Choice {
    pub activity: Activity,
    /// Whether it completes another workout, which then loses it.
    pub is_taken: bool,
}

/// The week of `day`, whether the plan has it or not.
pub fn week_actual(store: &Store, day: Date, today: Date) -> Result<WeekActual, TrainingError> {
    let plan = Plan::adapted(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&plan.workouts);
    let monday = monday_of(day);
    let in_week = |day: Date| monday_of(day) == monday;
    let on_foot = actual
        .activities
        .iter()
        .filter(|a| in_week(a.day) && a.kind.is_on_foot());
    let day = |day: Date| {
        let workouts = plan.workouts.iter().filter(|w| w.draft.day == day);
        DayActual {
            day,
            workouts: workouts
                .map(|workout| WorkoutActual {
                    outcome: actual.outcome(workout, &completing, today),
                    workout: workout.clone(),
                })
                .collect(),
            extra: actual.extras(day, &completing).cloned().collect(),
        }
    };
    let no_climb = own_without_climb(store.conn())?;
    let efforts = actual.efforts(monday, &plan.workouts, &completing, today);
    let is_known = actual.is_known(monday, &efforts, today);
    let done = Sums::of(&efforts);
    let [has_time, has_climb, has_distance] = done.is_measured;
    let loads = actual.activities.iter().filter(|a| in_week(a.day));
    let loads: Vec<_> = loads.filter_map(|a| a.load).collect();
    Ok(WeekActual {
        monday,
        done: is_known.then(|| Done {
            minutes: has_time.then(|| done.minutes()),
            climb: has_climb.then(|| done.climb()),
            distance: has_distance.then(|| done.distances.values().sum::<f64>().round() as u32),
            load: (!loads.is_empty()).then(|| loads.iter().sum()),
        }),
        totals: plan
            .week(monday)
            .map(|_| actual.totals(monday, &plan, &completing, today, &no_climb)),
        easy_share: easy_share(on_foot),
        days: (0..7)
            .map(|days| day(monday.saturating_add(days.days())))
            .collect(),
    })
}

/// The own workouts that say no climbing. A filled one without it has none.
pub(crate) fn own_without_climb(conn: &Connection) -> rusqlite::Result<HashSet<String>> {
    conn.prepare(&format!(
        "SELECT id FROM {WORKOUTS} WHERE state = 'own' AND climb IS NULL"
    ))?
    .query_map((), |row| row.get(0))?
    .collect()
}

/// None for a rest and once the workout is deleted.
pub fn workout_sheet(
    store: &Store,
    id: &str,
    today: Date,
) -> Result<Option<WorkoutSheet>, TrainingError> {
    let plan = Plan::adapted(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&plan.workouts);
    let Some(workout) = plan.workouts.iter().find(|w| w.id == id) else {
        return Ok(None);
    };
    let Some(outcome) = actual.outcome(workout, &completing, today) else {
        return Ok(None);
    };
    let day = workout.draft.day;
    let is_taken = |activity: &Activity| completing.values().any(|used| used.id == activity.id);
    let in_week = actual.activities.iter();
    let mut in_week: Vec<_> = in_week
        .filter(|a| monday_of(a.day) == monday_of(day))
        .filter(|a| completing.get(id).is_none_or(|used| used.id != a.id))
        // Nobody looks for what is still to come at what another one has.
        .filter(|a| day <= today || !is_taken(a))
        .collect();
    in_week.sort_by_key(|a| a.day != day);
    let activity = completing.get(id);
    Ok(Some(WorkoutSheet {
        measures: activity
            .map(|done| Measure::all(done, &workout.draft))
            .unwrap_or_default(),
        by_hand: actual.by_hand.get(id).copied(),
        is_corrected: matches!(actual.by_hand.get(id), Some(ByHand::Activity(_)))
            || actual.refused.contains_key(id),
        choices: in_week
            .into_iter()
            .map(|activity| Choice {
                is_taken: is_taken(activity),
                activity: activity.clone(),
            })
            .collect(),
        can_be_marked: day <= today && !matches!(outcome, Outcome::Done { .. }),
        outcome,
    }))
}

/// Notes what the user says about a workout.
pub fn correct(
    store: &Store,
    new_id: Uuid,
    now: i64,
    workout: &str,
    correction: Correction,
) -> Result<(), TrainingError> {
    crate::workout(store, workout)?.ok_or(TrainingError::Deleted)?;
    let tx = store.transaction()?;
    let take_back = |how| take_back(&tx, now, workout, how);
    let note = |how, activity| note(&tx, new_id, now, workout, how, activity);
    match correction {
        Correction::Link(id) => {
            crate::activity(store, id)?.ok_or(TrainingError::Deleted)?;
            // An activity completes only one workout.
            tx.execute(
                "UPDATE plan_actual SET updated_at = ?1, deleted_at = ?1
                 WHERE activity = ?2 AND workout <> ?3 AND deleted_at IS NULL",
                (now, id, workout),
            )?;
            tx.execute(
                "UPDATE plan_refused SET updated_at = ?1, deleted_at = ?1
                 WHERE activity = ?2 AND workout = ?3 AND deleted_at IS NULL",
                (now, id, workout),
            )?;
            note(How::Activity, Some(id))?;
        }
        Correction::Unlink(id) => {
            take_back(How::Activity)?;
            tx.execute(
                "INSERT INTO plan_refused (id, workout, activity, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (workout, activity) DO UPDATE SET updated_at = excluded.updated_at,
                     deleted_at = NULL",
                (new_id.to_string(), workout, id, now),
            )?;
        }
        Correction::Mark => {
            note(How::Done, None)?;
        }
        Correction::Unmark => {
            take_back(How::Done)?;
            take_back(How::Skipped)?;
        }
        Correction::Automatic => {
            take_back(How::Activity)?;
            tx.execute(
                "UPDATE plan_refused SET updated_at = ?1, deleted_at = ?1
                 WHERE workout = ?2 AND deleted_at IS NULL",
                (now, workout),
            )?;
        }
    }
    Ok(tx.commit()?)
}

/// Notes how the workout was done, instead of what was noted before.
pub(crate) fn note(
    conn: &Connection,
    new_id: Uuid,
    now: i64,
    workout: &str,
    how: How,
    activity: Option<i64>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO plan_actual (id, workout, how, activity, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (workout) DO UPDATE SET how = excluded.how, activity = excluded.activity,
             updated_at = excluded.updated_at, deleted_at = NULL",
        (new_id.to_string(), workout, how.name(), activity, now),
    )?;
    Ok(())
}

/// Forgets that the workout was done like this, if that is what was noted.
pub(crate) fn take_back(
    conn: &Connection,
    now: i64,
    workout: &str,
    how: How,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE plan_actual SET updated_at = ?1, deleted_at = ?1
         WHERE workout = ?2 AND how = ?3 AND deleted_at IS NULL",
        (now, workout, how.name()),
    )?;
    Ok(())
}

/// Moves what the user said about the workouts `before` to those of another plan `after` that have
/// the same day, type and place among such. The rest is dropped.
pub(crate) fn carry_over(
    conn: &Connection,
    now: i64,
    before: &[Workout],
    after: &[Workout],
) -> rusqlite::Result<()> {
    let is_like = |w: &Workout, other: &Workout| {
        (w.draft.day, w.draft.kind) == (other.draft.day, other.draft.kind)
    };
    for (index, old) in before.iter().enumerate() {
        let place = before[..index].iter().filter(|w| is_like(w, old)).count();
        let new = after.iter().filter(|w| is_like(w, old)).nth(place);
        for table in ["plan_actual", "plan_refused", "plan_eased"] {
            conn.execute(
                &format!(
                    "UPDATE {table} SET updated_at = ?1, workout = coalesce(?2, workout),
                         deleted_at = iif(?2 IS NULL, ?1, NULL)
                     WHERE workout = ?3 AND deleted_at IS NULL"
                ),
                (now, new.map(|w| &w.id), &old.id),
            )?;
        }
    }
    Ok(())
}

/// The activity that completes each workout, by its id.
pub(crate) type Completing<'a> = HashMap<&'a str, &'a Activity>;

/// Everything that was done, with what the user said about it.
pub(crate) struct Actual {
    pub activities: Vec<Activity>,
    /// By the id of the workout.
    by_hand: HashMap<String, ByHand>,
    /// The activities that do not complete a workout, by its id.
    refused: HashMap<String, Vec<i64>>,
    /// The days whose activities are all there. None without Garmin.
    pub(crate) complete: Option<Range<Date>>,
}

impl Actual {
    pub fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let by_hand = conn
            .prepare("SELECT workout, how, activity FROM plan_actual WHERE deleted_at IS NULL")?
            .query_map((), |row| {
                let by_hand = match row.get(1)? {
                    How::Activity => ByHand::Activity(row.get(2)?),
                    How::Done => ByHand::Done,
                    How::Skipped => ByHand::Skipped,
                };
                Ok((row.get(0)?, by_hand))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut refused: HashMap<String, Vec<i64>> = HashMap::new();
        let mut stmt =
            conn.prepare("SELECT workout, activity FROM plan_refused WHERE deleted_at IS NULL")?;
        for row in stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?)))? {
            let (workout, activity) = row?;
            refused.entry(workout).or_default().push(activity);
        }
        Ok(Self {
            refused,
            activities: activities(conn)?,
            by_hand,
            complete: metric::complete(conn, activity::COMPLETE)?,
        })
    }

    /// A linked workout as it was done: as long, far and high as its activity, where that says so.
    /// None for one that is not linked.
    pub fn as_linked(&self, workout: &Workout) -> Option<WorkoutDraft> {
        let ByHand::Activity(id) = self.by_hand.get(&workout.id)? else {
            return None;
        };
        let activity = self.activities.iter().find(|a| a.id == *id)?;
        (workout.draft.kind != Kind::Rest).then(|| activity.size_of(workout))
    }

    /// The Mondays of the weeks that are not over and have a race on foot whose time nobody knows
    /// yet: it has none, and was neither done nor missed nor skipped. In them nothing else on foot
    /// gets longer. `shown` is what `completing` is for.
    pub fn open_races(
        &self,
        shown: &[Workout],
        completing: &Completing<'_>,
        today: Date,
    ) -> HashSet<Date> {
        let races = shown.iter().filter(|w| w.race.is_some());
        let races = races.filter(|w| w.draft.kind.is_on_foot() && w.draft.minutes.is_none());
        let is_open = |w: &&Workout| {
            let outcome = self.outcome(w, completing, today);
            matches!(
                outcome,
                Some(Outcome::Ahead | Outcome::Waiting | Outcome::Unknown)
            )
        };
        let mondays = races.filter(is_open).map(|w| monday_of(w.draft.day));
        mondays.filter(|m| sunday_of(*m) >= today).collect()
    }

    /// First what is linked by hand. Then on each day the longest activity goes to the longest
    /// workout, first of the same type, then of any on foot. A race comes before the other workouts. What was unlinked is never matched again, and one that is skipped takes
    /// nothing.
    pub fn completing<'a>(&'a self, workouts: &'a [Workout]) -> Completing<'a> {
        let mut completing = HashMap::new();
        let mut free: BTreeMap<Date, Vec<&Activity>> = BTreeMap::new();
        for activity in &self.activities {
            let mut linked = workouts.iter();
            let linked = linked
                .find(|w| self.by_hand.get(&w.id) == Some(&ByHand::Activity(activity.id)))
                .filter(|w| w.draft.kind != Kind::Rest);
            match linked {
                Some(workout) => {
                    completing.insert(workout.id.as_str(), activity);
                }
                None => free.entry(activity.day).or_default().push(activity),
            }
        }
        for (day, mut free) in free {
            free.sort_by_key(|a| Reverse(size(a.seconds, a.metres)));
            let is_open = |w: &&Workout| {
                let is_skipped = self.by_hand.get(&w.id) == Some(&ByHand::Skipped);
                w.draft.kind != Kind::Rest && !is_skipped && !completing.contains_key(&*w.id)
            };
            let on_day = workouts.iter().filter(|w| w.draft.day == day);
            let mut open: Vec<_> = on_day.filter(is_open).collect();
            open.sort_by_key(|w| {
                let planned = Effort::planned(&w.draft);
                let size = size(planned.seconds, planned.metres);
                Reverse((w.race.is_some(), size))
            });
            let is_same = |w: &Workout, a: &Activity| a.kind == w.draft.kind;
            let are_on_foot =
                |w: &Workout, a: &Activity| w.draft.kind.is_on_foot() && a.kind.is_on_foot();
            for fits in [
                &is_same as &dyn Fn(&Workout, &Activity) -> bool,
                &are_on_foot,
            ] {
                open.retain(|workout| {
                    let refused = self.refused.get(&workout.id);
                    let found = free.iter().position(|activity| {
                        fits(workout, activity)
                            && !refused.is_some_and(|refused| refused.contains(&activity.id))
                    });
                    if let Some(index) = found {
                        completing.insert(&workout.id, free.remove(index));
                    }
                    found.is_none()
                });
            }
        }
        completing
    }

    /// What was done on `day` and completes no workout.
    pub fn extras<'a>(
        &'a self,
        day: Date,
        completing: &'a Completing<'a>,
    ) -> impl Iterator<Item = &'a Activity> {
        let is_extra =
            move |a: &&Activity| a.day == day && !completing.values().any(|used| used.id == a.id);
        self.activities.iter().filter(is_extra)
    }

    /// Whether anything comes from a watch.
    pub fn has_watch(&self) -> bool {
        self.complete.is_some()
    }

    /// None for a rest.
    pub fn outcome(
        &self,
        workout: &Workout,
        completing: &Completing<'_>,
        today: Date,
    ) -> Option<Outcome> {
        let draft = &workout.draft;
        if draft.kind == Kind::Rest {
            return None;
        }
        if let Some(activity) = completing.get(workout.id.as_str()) {
            return Some(Outcome::Done {
                activity: Some((*activity).clone()),
                is_shorter: !self.is_marked(workout, today) && is_shorter(draft, activity),
                is_faster: draft.kind == Kind::Run
                    && !draft.is_hard
                    && is_mostly_above_easy(activity),
            });
        }
        if self.is_marked(workout, today) {
            return Some(Outcome::Done {
                activity: None,
                is_shorter: false,
                is_faster: false,
            });
        }
        if self.by_hand.get(&workout.id) == Some(&ByHand::Skipped) {
            return Some(Outcome::Skipped);
        }
        if draft.day >= today {
            return Some(Outcome::Ahead);
        }
        Some(match &self.complete {
            Some(days) if days.contains(&draft.day) => Outcome::NotDone,
            Some(days)
                if draft.day >= days.end
                    && draft.day.saturating_add(WAITING_DAYS.days()) >= today =>
            {
                Outcome::Waiting
            }
            _ => Outcome::Unknown,
        })
    }

    fn is_marked(&self, workout: &Workout, today: Date) -> bool {
        let draft = &workout.draft;
        let is_past = draft.kind != Kind::Rest && draft.day <= today;
        is_past && self.by_hand.get(&workout.id) == Some(&ByHand::Done)
    }

    /// What the week of `monday` has in all. `plan` is as the screens show it. `no_climb` are the workouts of
    /// [`own_without_climb`].
    pub fn totals(
        &self,
        monday: Date,
        plan: &Plan,
        completing: &Completing<'_>,
        today: Date,
        no_climb: &HashSet<String>,
    ) -> Totals {
        let workouts = &plan.workouts;
        let week = plan.week(monday).cloned().unwrap_or_default();
        let efforts = self.efforts(monday, workouts, completing, today);
        let is_known = self.is_known(monday, &efforts, today);
        let done = Sums::of(&efforts);
        let [has_time, has_climb, has_distance] = done.is_measured;
        let ahead: Vec<_> = workouts
            .iter()
            .filter(|workout| monday_of(workout.draft.day) == monday)
            .filter(|workout| {
                let outcome = self.outcome(workout, completing, today);
                matches!(outcome, Some(Outcome::Ahead | Outcome::Waiting))
                    || (!is_known && matches!(outcome, Some(Outcome::Unknown | Outcome::NotDone)))
            })
            .collect();
        let efforts: Vec<_> = ahead.iter().map(|w| Effort::planned(&w.draft)).collect();
        let planned = Sums::of(&efforts);
        let can_be_off = plan.typical_of(&week).is_some() && sunday_of(monday) >= today;
        let add = |target: Option<u32>, done: Option<u32>, planned: u32, step| {
            let total = done.unwrap_or(0) + planned;
            // Less than a step is only rounding.
            let off = target.filter(|target| can_be_off && total.abs_diff(*target) >= step);
            Progress {
                off: off.map(|target| total.cast_signed() - target.cast_signed()),
                lacks_done: is_known && done.is_none(),
                ..progress(target, done, planned, total)
            }
        };
        let lacks_time = |w: &&Workout| w.draft.kind.is_on_foot() && w.draft.minutes.is_none();
        let lacks_distance = |w: &&Workout| w.draft.kind.is_on_foot() && w.draft.distance.is_none();
        let lacks_climb = |w: &&Workout| w.draft.kind.climbs() && no_climb.contains(&w.id);
        let days_ahead = planned.distances.iter();
        let longest = longest(days_ahead.map(|(day, metres)| metres + done.distance_on(*day)));
        let longest_done = self::longest(done.distances.values().copied());
        let known = |done, is_measured: bool| (is_known && is_measured).then_some(done);
        Totals {
            is_known,
            minutes: Progress {
                lacks_planned: ahead.iter().any(lacks_time),
                lacks_done: is_known && done.lacks_time,
                ..add(
                    week.minutes,
                    known(done.minutes(), has_time),
                    planned.minutes(),
                    MINUTES_STEP,
                )
            },
            climb: Progress {
                lacks_planned: ahead.iter().any(lacks_climb),
                ..add(
                    week.climb,
                    known(done.climb(), has_climb),
                    planned.climb(),
                    CLIMB_STEP,
                )
            },
            longest: progress(
                week.longest,
                known(longest_done, has_distance),
                longest,
                longest.max(longest_done),
            ),
            distance: Progress {
                lacks_planned: ahead.iter().any(lacks_distance),
                lacks_done: is_known && done.lacks_distance,
                ..add(
                    None,
                    known(done.distance(), has_distance),
                    planned.distance(),
                    0,
                )
            },
        }
    }

    /// Whether anything is known of what was done in the week of `monday`. That it was nothing is
    /// known only once the watch has uploaded one of its days, or all of them if it is over.
    fn is_known(&self, monday: Date, efforts: &[Effort], today: Date) -> bool {
        let sunday = sunday_of(monday);
        let is_uploaded = self.complete.as_ref().is_some_and(|days| {
            if sunday < today {
                days.contains(&monday) && days.contains(&sunday)
            } else {
                days.start < days.end && days.start <= sunday && days.end > monday
            }
        });
        is_uploaded || !efforts.is_empty()
    }

    /// What was done in the week of `monday`: its activities, and the workouts marked as done that
    /// no activity completes.
    fn efforts(
        &self,
        monday: Date,
        workouts: &[Workout],
        completing: &Completing<'_>,
        today: Date,
    ) -> Vec<Effort> {
        let done = self.activities.iter();
        let done = done.filter(|a| monday_of(a.day) == monday).map(Effort::of);
        let marked = workouts.iter().filter(|w| {
            let is_counted = self.is_marked(w, today) && !completing.contains_key(&*w.id);
            is_counted && monday_of(w.draft.day) == monday
        });
        done.chain(marked.map(|w| Effort::planned(&w.draft)))
            .collect()
    }

    /// What was done on foot in a week that has begun, in hours or km. None if nothing is known of it.
    pub fn done_on_foot(
        &self,
        monday: Date,
        number: Number,
        workouts: &[Workout],
        completing: &Completing<'_>,
        today: Date,
    ) -> Option<OnFoot> {
        if monday > today {
            return None;
        }
        let efforts = self.efforts(monday, workouts, completing, today);
        let done = Sums::of(&efforts);
        let [has_time, _, has_distance] = done.is_measured;
        let (is_measured, amount, is_least) = match number {
            Number::WeekDistance => (has_distance, done.distance(), done.lacks_distance),
            _ => (has_time, done.minutes(), done.lacks_time),
        };
        (self.is_known(monday, &efforts, today) && is_measured).then_some(OnFoot {
            number,
            amount,
            is_least,
        })
    }
}

/// For how many days a workout waits for the watch, which may have been given up.
const WAITING_DAYS: i32 = 7;

/// A second for each of these metres stands for the time of what has only a distance: 6 min per km.
const METRES_A_SECOND: f64 = 1000.0 / 360.0;

/// How long something is or likely is, in seconds, and then how far, to compare it with others.
fn size(seconds: Option<f64>, metres: Option<f64>) -> (u32, u32) {
    let guess = metres.map(|metres| metres / METRES_A_SECOND);
    let whole = |value: Option<f64>| value.unwrap_or(0.0).round() as u32;
    (whole(seconds.or(guess)), whole(metres))
}

/// `total` is what is done once everything planned is done as well.
fn progress(target: Option<u32>, done: Option<u32>, planned: u32, total: u32) -> Progress {
    let share_of = |part| target.and_then(|target| share(part, target));
    let done_share = share_of(done.unwrap_or(0));
    Progress {
        target,
        done,
        planned,
        total,
        done_share,
        planned_share: share_of(total)
            .zip(done_share)
            .map(|(all, done)| all - done),
        off: None,
        lacks_planned: false,
        lacks_done: false,
    }
}

fn longest(distances: impl Iterator<Item = f64>) -> u32 {
    distances.fold(0.0, f64::max).round() as u32
}

/// Below half of the planned time, or of the distance without one.
fn is_shorter(planned: &WorkoutDraft, done: &Activity) -> bool {
    let is_below =
        |done: Option<f64>, planned: u32| done.is_some_and(|done| 2.0 * done < f64::from(planned));
    match (planned.minutes, planned.distance) {
        (Some(minutes), _) => is_below(done.seconds, minutes * 60),
        (None, Some(metres)) => is_below(done.metres, metres),
        (None, None) => false,
    }
}

/// What a workout or an activity adds to its week.
struct Effort {
    day: Date,
    kind: Kind,
    seconds: Option<f64>,
    metres: Option<f64>,
    climb: Option<f64>,
}

impl Effort {
    fn planned(workout: &WorkoutDraft) -> Self {
        Self {
            day: workout.day,
            kind: workout.kind,
            seconds: workout.minutes.map(|minutes| f64::from(minutes * 60)),
            metres: workout.distance.map(f64::from),
            climb: workout.climb.map(f64::from),
        }
    }

    fn of(activity: &Activity) -> Self {
        Self {
            day: activity.day,
            kind: activity.kind,
            seconds: activity.seconds,
            metres: activity.metres,
            climb: activity.climb().map(f64::from),
        }
    }
}

/// What is not known adds nothing.
struct Sums {
    seconds: f64,
    climb: f64,
    /// On foot, of each day that has something on foot.
    distances: BTreeMap<Date, f64>,
    /// For the time, the climbing and the distance: false if all that could have it lack it.
    is_measured: [bool; 3],
    /// Whether some on foot lack it.
    lacks_time: bool,
    lacks_distance: bool,
}

impl Sums {
    fn of(efforts: &[Effort]) -> Self {
        let on_foot = || efforts.iter().filter(|e| e.kind.is_on_foot());
        let mut distances = BTreeMap::new();
        for effort in on_foot() {
            *distances.entry(effort.day).or_default() += effort.metres.unwrap_or(0.0);
        }
        let climbing = || efforts.iter().filter(|e| e.kind.climbs());
        let has_any = |mut values: Vec<Option<f64>>| {
            let count = values.len();
            values.retain(Option::is_some);
            count == 0 || !values.is_empty()
        };
        Self {
            seconds: on_foot().filter_map(|e| e.seconds).sum(),
            climb: climbing().filter_map(|e| e.climb).sum(),
            distances,
            lacks_time: on_foot().any(|e| e.seconds.is_none()),
            lacks_distance: on_foot().any(|e| e.metres.is_none()),
            is_measured: [
                has_any(on_foot().map(|e| e.seconds).collect()),
                has_any(climbing().map(|e| e.climb).collect()),
                has_any(on_foot().map(|e| e.metres).collect()),
            ],
        }
    }

    fn minutes(&self) -> u32 {
        whole_minutes(self.seconds)
    }

    fn climb(&self) -> u32 {
        self.climb.round() as u32
    }

    /// To 100 m, as a week says it.
    fn distance(&self) -> u32 {
        let hundreds = self.distances.values().sum::<f64>() / 100.0;
        hundreds.round() as u32 * 100
    }

    fn distance_on(&self, day: Date) -> f64 {
        self.distances.get(&day).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use hugin_store::activity::Activity as Published;
    use jiff::civil::{Weekday, date};

    use super::*;
    use crate::fixture::{
        add_build_week, add_typical_week, add_weeks, add_workout, build, date_of, done, edit,
        minutes, publish, store, typical, workout, workouts,
    };
    use crate::{
        Climb, DateDraft, DateKind, Item, Source, WeekDraft, overview, read, replace, replace_own,
        save_date, save_week, save_workout, set_climb,
    };

    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);
    const LATER: Date = date(2027, 1, 20);

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(offset.days())
    }

    /// The watch has uploaded everything before `until`, since long ago.
    fn upload(store: &Store, until: Date) {
        let days = date(2026, 1, 1)..until;
        metric::set_complete(store.conn(), activity::COMPLETE, days).unwrap();
    }

    fn planned(offset: i32, kind: Kind, minutes: u32) -> WorkoutDraft {
        WorkoutDraft {
            minutes: Some(minutes),
            ..workout(day(offset), kind)
        }
    }

    fn put_right(store: &Store, workout: &str, correction: Correction) {
        correct(store, Uuid::now_v7(), 1, workout, correction).unwrap();
    }

    /// For each workout of the week the activity that completes it, -1 if it is marked as done and
    /// 0 without one; and the extra activities.
    fn matched(store: &Store) -> (Vec<i64>, Vec<i64>) {
        let days = week_actual(store, MONDAY, LATER).unwrap().days;
        let completes = |w: &WorkoutActual| match &w.outcome {
            Some(Outcome::Done { activity, .. }) => activity.as_ref().map_or(-1, |a| a.id),
            _ => 0,
        };
        let workouts = days.iter().flat_map(|day| &day.workouts).map(completes);
        let extra = days.iter().flat_map(|day| &day.extra).map(|a| a.id);
        (workouts.collect(), extra.collect())
    }

    fn outcomes(store: &Store, today: Date) -> Vec<Option<Outcome>> {
        let days = week_actual(store, MONDAY, today).unwrap().days.into_iter();
        days.flat_map(|day| day.workouts.into_iter().map(|w| w.outcome))
            .collect()
    }

    #[test]
    fn an_activity_completes_a_workout_of_its_type_and_then_any_on_foot() {
        // Below 1000 the sizes are minutes, else metres without a time.
        type Case<'a> = (
            &'a [(Kind, u32)],
            &'a [(&'a str, u32)],
            &'a [i64],
            &'a [i64],
        );
        let cases: [Case<'_>; 9] = [
            // Two workouts, each with its type.
            (
                &[(Kind::Run, 40), (Kind::Strength, 30)],
                &[("strength_training", 60), ("trail_running", 40)],
                &[2, 1],
                &[],
            ),
            // The longest activity goes to the longest workout.
            (
                &[(Kind::Run, 30), (Kind::Run, 90)],
                &[("running", 28), ("running", 95)],
                &[1, 2],
                &[],
            ),
            // One without a time is as long as its distance takes at 6 min per km.
            (
                &[(Kind::Run, 30), (Kind::Run, 20_000)],
                &[("running", 118), ("running", 31)],
                &[2, 1],
                &[],
            ),
            (
                &[(Kind::Run, 60), (Kind::Run, 20)],
                &[("running", 30), ("running", 10_000)],
                &[2, 1],
                &[],
            ),
            // A hike for a run, but not where there is a run.
            (&[(Kind::Run, 60)], &[("hiking", 50)], &[1], &[]),
            (
                &[(Kind::Run, 60)],
                &[("hiking", 90), ("running", 20)],
                &[2],
                &[1],
            ),
            // The hike takes its type before the run takes any on foot.
            (
                &[(Kind::Run, 60), (Kind::Hike, 60)],
                &[("walking", 70)],
                &[0, 1],
                &[],
            ),
            // Not on foot only the same type fits.
            (
                &[(Kind::Touring, 60), (Kind::Bike, 60), (Kind::Other, 60)],
                &[("running", 60), ("road_biking", 60)],
                &[0, 2, 0],
                &[1],
            ),
            (&[(Kind::Rest, 0)], &[("yoga", 30)], &[0], &[1]),
        ];
        for (planned_ones, done_ones, expected, extra) in cases {
            let store = store();
            add_weeks(&store, &[MONDAY]);
            for (kind, minutes) in planned_ones {
                let mut draft = planned(2, *kind, *minutes);
                if *minutes >= 1000 {
                    draft.distance = draft.minutes.take();
                }
                add_workout(&store, draft);
            }
            for (id, (sport, minutes)) in (1..).zip(done_ones) {
                let mut activity = done(id, day(2), sport, *minutes, 0);
                if *minutes >= 1000 {
                    activity.metres = Some(f64::from(*minutes));
                    (activity.seconds, activity.moving_seconds) = (None, None);
                }
                publish(&store, &activity);
            }
            // One of the next day never counts.
            publish(&store, &done(99, day(3), "running", 60, 0));
            let mut extra = extra.to_vec();
            extra.push(99);
            assert_eq!(matched(&store), (expected.to_vec(), extra), "{done_ones:?}");
        }
    }

    #[test]
    fn a_race_takes_the_longest_of_its_sport_first() {
        let is_done_by = |sport, others: &[(Kind, u32)], done_ones: &[(&str, u32)]| {
            let store = store();
            add_weeks(&store, &[MONDAY]);
            let race = DateDraft {
                sport: Some(sport),
                minutes: Some(40),
                ..date_of(DateKind::Race, day(2))
            };
            save_date(&store, &edit(MONDAY), "race", race).unwrap();
            for (kind, minutes) in others {
                add_workout(&store, planned(2, *kind, *minutes));
            }
            for (id, (sport, minutes)) in (1..).zip(done_ones) {
                publish(&store, &done(id, day(2), sport, *minutes, 0));
            }
            matched(&store).0
        };
        let runs = [("running", 15), ("running", 45)];
        assert_eq!(is_done_by(Kind::Run, &[(Kind::Run, 60)], &runs), [2, 1]);
        assert_eq!(is_done_by(Kind::Run, &[], &[("hiking", 300)]), [1]);
        let ride = [("running", 90), ("road_biking", 60)];
        assert_eq!(is_done_by(Kind::Bike, &[], &ride), [2]);
    }

    #[test]
    fn what_is_set_by_hand_outlives_a_sync() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let first = add_workout(&store, planned(1, Kind::Run, 60));
        let second = add_workout(&store, planned(1, Kind::Run, 30));
        let third = add_workout(&store, planned(3, Kind::Strength, 30));
        let all = [
            done(1, day(1), "running", 60, 0),
            done(2, day(1), "running", 30, 0),
            done(3, day(2), "yoga", 30, 0),
        ];
        let sync = || all.iter().for_each(|a| publish(&store, a));
        sync();
        assert_eq!(matched(&store), (vec![1, 2, 0], vec![3]));

        // The wrong way round, and a link to another day and type.
        put_right(&store, &first, Correction::Link(2));
        put_right(&store, &third, Correction::Link(3));
        sync();
        assert_eq!(matched(&store), (vec![2, 1, 3], vec![]));
        // An activity completes one workout: the one it is taken from is matched as others are.
        put_right(&store, &second, Correction::Link(2));
        assert_eq!(matched(&store), (vec![1, 2, 3], vec![]));
        // What is unlinked does not come back.
        put_right(&store, &first, Correction::Unlink(1));
        sync();
        assert_eq!(matched(&store), (vec![0, 2, 3], vec![1]));
        put_right(&store, &first, Correction::Automatic);
        assert_eq!(matched(&store), (vec![1, 2, 3], vec![]));

        // Deleted in Garmin, and there again.
        activity::withdraw(store.conn(), 2).unwrap();
        assert_eq!(matched(&store), (vec![1, 0, 3], vec![]));
        sync();
        assert_eq!(matched(&store), (vec![1, 2, 3], vec![]));
        let gone = correct(&store, Uuid::now_v7(), 1, &first, Correction::Link(7));
        assert!(matches!(gone, Err(TrainingError::Deleted)));
    }

    #[test]
    fn a_wrong_match_leaves_the_place_for_the_right_one() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let run = add_workout(&store, planned(1, Kind::Run, 60));
        publish(&store, &done(1, day(1), "walking", 90, 0));
        put_right(&store, &run, Correction::Unlink(1));
        assert_eq!(matched(&store), (vec![0], vec![1]));
        // Marking it does not bring the walk back, and neither does another wrong one.
        put_right(&store, &run, Correction::Mark);
        assert_eq!(matched(&store), (vec![-1], vec![1]));
        put_right(&store, &run, Correction::Unmark);
        publish(&store, &done(2, day(1), "hiking", 80, 0));
        put_right(&store, &run, Correction::Unlink(2));
        assert_eq!(matched(&store), (vec![0], vec![1, 2]));
        publish(&store, &done(3, day(1), "running", 55, 0));
        assert_eq!(matched(&store), (vec![3], vec![1, 2]));
        let is_corrected = || {
            let sheet = workout_sheet(&store, &run, LATER).unwrap().unwrap();
            sheet.is_corrected
        };
        assert!(is_corrected());
        // Moved, it takes what is there.
        publish(&store, &done(4, day(2), "walking", 60, 0));
        save_workout(&store, &run, 1, None, planned(2, Kind::Run, 60)).unwrap();
        assert_eq!(matched(&store), (vec![4], vec![1, 2, 3]));
        put_right(&store, &run, Correction::Automatic);
        assert!(!is_corrected());
        // Linked after all, it is no longer refused.
        put_right(&store, &run, Correction::Unlink(1));
        put_right(&store, &run, Correction::Link(1));
        assert_eq!(matched(&store), (vec![1], vec![2, 3, 4]));
    }

    #[test]
    fn a_mark_counts_from_the_day_of_the_workout() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let run = add_workout(&store, planned(2, Kind::Run, 60));
        put_right(&store, &run, Correction::Mark);
        let minutes = |today| {
            let totals = week_actual(&store, MONDAY, today).unwrap().totals.unwrap();
            (totals.minutes.done, totals.minutes.planned)
        };
        assert_eq!(outcomes(&store, day(1)), [Some(Outcome::Ahead)]);
        assert_eq!(minutes(day(1)), (None, 60));
        assert_eq!(minutes(day(2)), (Some(60), 0));
    }

    #[test]
    fn another_plan_keeps_what_was_set_by_hand() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let runs = [30, 60].map(|minutes| add_workout(&store, planned(1, Kind::Run, minutes)));
        let bike = add_workout(&store, planned(2, Kind::Bike, 60));
        let strength = add_workout(&store, planned(3, Kind::Strength, 30));
        for (id, sport) in [(1, "running"), (2, "walking")] {
            publish(&store, &done(id, day(1), sport, 60, 0));
        }
        put_right(&store, &runs[0], Correction::Unlink(2));
        put_right(&store, &runs[1], Correction::Link(1));
        put_right(&store, &bike, Correction::Mark);
        put_right(&store, &strength, Correction::Mark);
        assert_eq!(matched(&store), (vec![0, 1, -1, -1], vec![2]));
        // The bike is on another day, and a hike comes first.
        let file = r#"{"weeks": [{"monday": "2026-12-28"}], "workouts": [
            {"day": "2026-12-29", "type": "hike", "effort": "hard"},
            {"day": "2026-12-29", "type": "run", "minutes": 45},
            {"day": "2026-12-29", "type": "run", "minutes": 20},
            {"day": "2026-12-31", "type": "strength"},
            {"day": "2027-01-01", "type": "bike"}]}"#;
        replace(&store, &edit(LATER), &read(file.as_bytes()).unwrap()).unwrap();
        assert_eq!(matched(&store), (vec![2, 0, 1, -1, 0], vec![]));
        assert_eq!(matched(&store).0.len(), 5);
    }

    #[test]
    fn a_workout_marked_as_done_never_counts_beside_its_activity() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let run = add_workout(&store, planned(1, Kind::Run, 60));
        put_right(&store, &run, Correction::Mark);
        let minutes = || {
            let totals = week_actual(&store, MONDAY, LATER).unwrap().totals.unwrap();
            totals.minutes.done
        };
        assert_eq!((matched(&store).0, minutes()), (vec![-1], Some(60)));
        // It comes from the watch later, and is no longer shorter than planned: the user said so.
        publish(&store, &done(1, day(1), "running", 20, 0));
        assert_eq!((matched(&store), minutes()), ((vec![1], vec![]), Some(20)));
        assert!(matches!(
            outcomes(&store, LATER)[0],
            Some(Outcome::Done {
                is_shorter: false,
                ..
            })
        ));
        let sheet = workout_sheet(&store, &run, LATER).unwrap().unwrap();
        assert_eq!(
            (sheet.by_hand, sheet.can_be_marked),
            (Some(ByHand::Done), false)
        );
        activity::withdraw(store.conn(), 1).unwrap();
        assert_eq!((matched(&store).0, minutes()), (vec![-1], Some(60)));
    }

    #[test]
    fn what_is_not_known_is_no_zero() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        add_workout(&store, planned(1, Kind::Run, 60));
        let shown = |today| {
            let totals = week_actual(&store, MONDAY, today).unwrap().totals.unwrap();
            let done = [totals.minutes, totals.climb, totals.longest].map(|p| p.done);
            (totals.is_known, done, totals.minutes.planned)
        };
        // Without Garmin the plan is all there is, also once the week is over.
        assert_eq!(shown(day(0)), (false, [None; 3], 60));
        assert_eq!(shown(LATER), (false, [None; 3], 60));
        // A treadmill says nothing about climbing.
        let treadmill = Published {
            climb: Some(0.0),
            ..done(1, day(2), "treadmill_running", 30, 5000)
        };
        publish(&store, &treadmill);
        assert_eq!(shown(LATER), (true, [Some(30), None, Some(5000)], 0));
        activity::withdraw(store.conn(), 1).unwrap();
        upload(&store, day(0));
        assert!(!shown(day(0)).0);
        upload(&store, day(2));
        assert_eq!(shown(day(2)), (true, [Some(0); 3], 0));
        assert_eq!(shown(LATER), (false, [None; 3], 60));
        upload(&store, day(7));
        assert_eq!(shown(LATER), (true, [Some(0); 3], 0));
    }

    #[test]
    fn what_is_set_by_hand_outlives_filling_the_week_again() {
        let store = store();
        add_build_week(&store);
        let before = edit(date(2026, 12, 27));
        save_week(&store, &before, MONDAY, build(260)).unwrap();
        // Friday's run was done on Monday.
        publish(&store, &done(1, MONDAY, "running", 60, 9000));
        let friday = workouts(&store, MONDAY)[3].id.clone();
        put_right(&store, &friday, Correction::Link(1));
        save_week(&store, &before, MONDAY, build(300)).unwrap();
        assert_eq!(matched(&store), (vec![0, 0, 0, 1, 0, 0], vec![]));
        // It stays as it was, so only Tuesday grows.
        let usual = |tuesday| [(2, tuesday), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), usual(60));
        replace_own(&store, &before, MONDAY).unwrap();
        assert_eq!(matched(&store).0[3], 1);
        // Shorter than planned, it leaves more to the others, and what they add up to fits.
        publish(&store, &done(1, MONDAY, "running", 40, 6000));
        save_week(&store, &before, MONDAY, build(250)).unwrap();
        assert_eq!(minutes(&store, MONDAY), usual(50));
        assert_eq!(minutes_off(&store, MONDAY), None);
        // Changed by hand it is still done, so it stays, also with another typical week.
        let mut draft = workouts(&store, MONDAY)[3].draft.clone();
        draft.note = Some("Done on Monday".to_owned());
        save_workout(&store, &friday, 1, None, draft).unwrap();
        let run = typical(Weekday::Sunday, Kind::Run, 50, 8000, 50);
        add_typical_week(&store, "Easy", vec![run]);
        let easy = WeekDraft {
            minutes: Some(100),
            source: Source::Other("Easy".to_owned()),
            ..WeekDraft::default()
        };
        save_week(&store, &before, MONDAY, easy).unwrap();
        assert_eq!(minutes(&store, MONDAY), [(5, 60), (7, 60)]);
        assert_eq!(matched(&store).0, [1, 0]);
    }

    #[test]
    fn a_workout_is_not_done_only_once_the_watch_uploaded_its_day() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        for offset in 0..4 {
            add_workout(&store, planned(offset, Kind::Run, 60));
        }
        add_workout(&store, workout(day(0), Kind::Rest));
        let of_run = |today| {
            let mut all = outcomes(&store, today);
            // The rest is the second of Monday.
            assert_eq!(all.remove(1), None);
            all.into_iter().map(Option::unwrap).collect::<Vec<_>>()
        };
        use Outcome::{Ahead, NotDone, Unknown, Waiting};
        assert_eq!(of_run(day(2)), [Unknown, Unknown, Ahead, Ahead]);
        upload(&store, day(1));
        assert_eq!(of_run(day(2)), [NotDone, Waiting, Ahead, Ahead]);
        upload(&store, day(2));
        assert_eq!(of_run(day(2)), [NotDone, NotDone, Ahead, Ahead]);
        // What was before the first data of Garmin is not known either.
        metric::set_complete(store.conn(), activity::COMPLETE, day(1)..day(9)).unwrap();
        assert_eq!(of_run(day(9)), [Unknown, NotDone, NotDone, NotDone]);
        // Nobody waits longer than a week for a watch.
        upload(&store, day(2));
        assert_eq!(of_run(day(9)), [NotDone, NotDone, Waiting, Waiting]);
        assert_eq!(of_run(day(10)), [NotDone, NotDone, Unknown, Waiting]);
        let minutes = || {
            let totals = week_actual(&store, MONDAY, day(10))
                .unwrap()
                .totals
                .unwrap();
            (totals.minutes.done, totals.minutes.planned)
        };
        // Of a week that is over and has nothing, two days say too little: the plan is all there is.
        assert_eq!(minutes(), (None, 240));
        publish(&store, &done(1, day(5), "hiking", 10, 0));
        assert_eq!(minutes(), (Some(10), 60));
    }

    #[test]
    fn a_workout_is_shorter_below_half_and_faster_above_half() {
        let is = |workout: WorkoutDraft, activity: Published| {
            let store = store();
            add_weeks(&store, &[MONDAY]);
            add_workout(&store, workout);
            publish(&store, &activity);
            match outcomes(&store, LATER).remove(0) {
                Some(Outcome::Done {
                    is_shorter,
                    is_faster,
                    ..
                }) => (is_shorter, is_faster),
                other => panic!("{other:?}"),
            }
        };
        let run = |minutes, metres| done(1, day(0), "running", minutes, metres);
        let hour = || planned(0, Kind::Run, 60);
        assert_eq!(is(hour(), run(30, 0)), (false, false));
        assert_eq!(is(hour(), run(29, 20_000)), (true, false));
        // The distance counts only without a time.
        let far = WorkoutDraft {
            distance: Some(10_000),
            ..workout(day(0), Kind::Run)
        };
        assert_eq!(is(far.clone(), run(90, 4999)), (true, false));
        assert_eq!(is(far.clone(), run(10, 5000)), (false, false));
        assert_eq!(is(far, run(10, 0)), (false, false));
        assert_eq!(is(workout(day(0), Kind::Run), run(1, 1)), (false, false));

        let zones = |zones: [u32; 5]| Published {
            zones: zones.map(|minutes| Some(f64::from(minutes * 60))),
            ..run(60, 0)
        };
        let fast = [5, 24, 20, 8, 3];
        assert_eq!(is(hour(), zones(fast)), (false, true));
        assert_eq!(is(hour(), zones([5, 25, 20, 8, 2])), (false, false));
        // Most of the hour had no heart rate or was below zone 1.
        assert_eq!(is(hour(), zones([0, 5, 20, 8, 2])), (false, false));
        assert_eq!(is(hour(), zones([0; 5])), (false, false));
        let hard = WorkoutDraft {
            is_hard: true,
            ..hour()
        };
        assert_eq!(is(hard, zones(fast)), (false, false));
        assert_eq!(is(planned(0, Kind::Hike, 60), zones(fast)), (false, false));
    }

    /// Friday, 1 January, of a week with targets of 10 h, 1500 m and 25 km. Done:
    ///
    /// |     | type        | min | m      | climb           | zones 1 to 5, min |
    /// | --- | ----------- | --- | ------ | --------------- | ----------------- |
    /// | Mon | run         | 50  | 8 000  | 60              | 10, 30, 10, 0, 0  |
    /// | Tue | treadmill   | 40  | 6 000  | 5 % makes 300   | none              |
    /// | Wed | touring     | 120 | 9 000  | 700             | 60, 60, 0, 0, 0   |
    /// | Wed | hike, extra | 90  | 7 000  | 200             | 60, 20, 5, 5, 0   |
    /// | Thu | run, marked | 45  | 7 500  | 100, as planned | none              |
    ///
    /// The bike of Monday was not done. Ahead are strength on Friday, a run of 100 min, 15 km and
    /// 200 m on Saturday with a hike of 60 min and 4 km, and a bike on Sunday.
    ///
    /// - On foot: 50 + 40 + 90 + 45 = 225 min done, 160 ahead.
    /// - Climbing: 60 + 300 + 700 + 200 + 100 = 1360 m done, 200 ahead.
    /// - Distance: 8 + 6 + 7 + 7.5 = 28.5 km done.
    /// - Longest: 8 km done, 19 km ahead.
    /// - Zones on foot: easy 10 + 30 + 60 + 20 = 120, medium 15, hard 5, of 140.
    #[test]
    fn a_week_worked_out_by_hand() {
        let store = store();
        let targets = WeekDraft {
            minutes: Some(600),
            climb: Some(1500),
            longest: Some(25_000),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(MONDAY), MONDAY, targets).unwrap();
        add_weeks(&store, &[day(7)]);
        let plan = |offset, kind, minutes, metres, climb| {
            let draft = WorkoutDraft {
                distance: Some(metres),
                climb: Some(climb),
                ..planned(offset, kind, minutes)
            };
            add_workout(&store, draft)
        };
        plan(0, Kind::Run, 45, 7000, 50);
        plan(0, Kind::Bike, 60, 30_000, 400);
        plan(1, Kind::Run, 60, 10_000, 500);
        plan(2, Kind::Touring, 100, 8000, 600);
        let marked = plan(3, Kind::Run, 45, 7500, 100);
        plan(4, Kind::Strength, 30, 0, 0);
        plan(5, Kind::Run, 100, 15_000, 200);
        plan(5, Kind::Hike, 60, 4000, 0);
        plan(6, Kind::Bike, 90, 40_000, 800);
        plan(7, Kind::Run, 500, 90_000, 5000);

        let zones = |zones: [u32; 5]| zones.map(|minutes| Some(f64::from(minutes * 60)));
        let did = |id, offset, sport, minutes, metres, climb, in_zones| {
            let activity = Published {
                climb,
                zones: in_zones,
                ..done(id, day(offset), sport, minutes, metres)
            };
            publish(&store, &activity);
        };
        let easy = zones([10, 30, 10, 0, 0]);
        did(1, 0, "running", 50, 8000, Some(60.0), easy);
        did(2, 1, "treadmill_running", 40, 6000, None, [None; 5]);
        let tour = zones([60, 60, 0, 0, 0]);
        let touring = "backcountry_skiing";
        did(3, 2, touring, 120, 9000, Some(700.0), tour);
        let hike = zones([60, 20, 5, 5, 0]);
        did(4, 2, "hiking", 90, 7000, Some(200.0), hike);
        did(5, -1, "running", 300, 50_000, Some(900.0), tour);
        did(6, 7, "running", 300, 50_000, Some(900.0), tour);
        set_climb(&store, Uuid::now_v7(), 1, 2, Some(Climb::Incline(5.0))).unwrap();
        put_right(&store, &marked, Correction::Mark);
        upload(&store, day(4));

        let week = week_actual(&store, day(6), day(4)).unwrap();
        let totals = week.totals.unwrap();
        let is = |progress: Progress, target, done, planned, shares: (f64, f64)| {
            let numbers = (progress.target, progress.done, progress.planned);
            assert_eq!(numbers, (Some(target), Some(done), planned));
            let near = |share: Option<f64>, other: f64| (share.unwrap() - other).abs() < 1e-9;
            assert!(near(progress.done_share, shares.0), "{progress:?}");
            assert!(near(progress.planned_share, shares.1), "{progress:?}");
        };
        is(totals.minutes, 600, 225, 160, (0.375, 160.0 / 600.0));
        // Together more than the target.
        let climbed = 1360.0 / 1500.0;
        is(totals.climb, 1500, 1360, 200, (climbed, 1.0 - climbed));
        is(totals.longest, 25_000, 8000, 19_000, (0.32, 0.44));
        let km = totals.distance;
        assert_eq!((km.done, km.planned), (Some(28_500), 19_000));
        let sums = Done {
            minutes: Some(225),
            climb: Some(1360),
            distance: Some(28_500),
            load: None,
        };
        assert_eq!(week.done, Some(sums));

        let share = week.easy_share.unwrap();
        let minutes = [share.easy, share.medium, share.hard].map(|part| part.minutes);
        assert_eq!(minutes, [120, 15, 5]);
        assert!((share.easy.share - 120.0 / 140.0).abs() < 1e-9);
        let all = outcomes(&store, day(4));
        assert_eq!(all[1], Some(Outcome::NotDone));
        let done = all.iter().flatten();
        let done = done.filter(|o| matches!(o, Outcome::Done { .. }));
        assert_eq!(done.count(), 4);
        assert_eq!(week.days[2].extra[0].id, 4);

        // On Friday what waits for the watch is still planned, and not once it is known.
        upload(&store, day(3));
        put_right(&store, &marked, Correction::Unmark);
        let planned = |today| {
            let totals = week_actual(&store, MONDAY, today).unwrap().totals.unwrap();
            totals.minutes.planned
        };
        assert_eq!(planned(day(4)), 205);
        upload(&store, day(7));
        assert_eq!(planned(day(7)), 0);
    }

    fn minutes_off(store: &Store, today: Date) -> Option<i32> {
        let totals = week_actual(store, MONDAY, today).unwrap().totals.unwrap();
        totals.minutes.off
    }

    #[test]
    fn what_is_missing_is_what_done_and_planned_lack_together() {
        let store = store();
        add_build_week(&store);
        save_week(&store, &edit(day(-1)), MONDAY, build(260)).unwrap();
        // Tuesday's 40 minutes are planned until they are known to be missed.
        assert_eq!(minutes_off(&store, day(2)), None);
        upload(&store, day(2));
        assert_eq!(minutes_off(&store, day(2)), Some(-40));
        // An extra run makes up for some of it.
        publish(&store, &done(1, MONDAY, "running", 25, 4000));
        assert_eq!(minutes_off(&store, day(2)), Some(-15));
        // With a late one of Tuesday it is more.
        publish(&store, &done(2, day(1), "running", 30, 5000));
        assert_eq!(minutes_off(&store, day(2)), Some(15));
        // Once the week is over, nothing is planned any more.
        assert_eq!(minutes_off(&store, day(7)), None);
    }

    #[test]
    fn an_own_workout_without_a_value_leaves_open_how_much_is_missing() {
        let store = store();
        add_build_week(&store);
        save_week(&store, &edit(day(-1)), MONDAY, build(260)).unwrap();
        let lacks = |today| {
            let totals = week_actual(&store, MONDAY, today).unwrap().totals.unwrap();
            [totals.minutes, totals.climb].map(|progress| progress.lacks_some())
        };
        assert_eq!(lacks(MONDAY), [false, false]);
        add_workout(&store, planned(1, Kind::Run, 30));
        assert_eq!(lacks(MONDAY), [false, true]);
        add_workout(&store, workout(day(1), Kind::Run));
        assert_eq!(lacks(MONDAY), [true, true]);
        // Once they are missed, it is known what the week lacks.
        upload(&store, day(2));
        assert_eq!(lacks(day(2)), [false, false]);
    }

    #[test]
    fn a_week_outside_the_plan_has_its_sums() {
        let store = store();
        add_weeks(&store, &[day(7)]);
        let done = || week_actual(&store, MONDAY, LATER).unwrap().done;
        assert_eq!(done(), None);
        let ran = Published {
            load: Some(80.0),
            ..crate::fixture::done(1, day(2), "running", 50, 8000)
        };
        publish(&store, &ran);
        let sums = done().unwrap();
        assert_eq!((sums.minutes, sums.distance), (Some(50), Some(8000)));
        assert_eq!((sums.climb, sums.load), (None, Some(80.0)));
        // Garmin has the whole week, in which nothing was done.
        activity::withdraw(store.conn(), 1).unwrap();
        upload(&store, day(7));
        let nothing = Done {
            minutes: Some(0),
            climb: Some(0),
            distance: Some(0),
            load: None,
        };
        assert_eq!(done(), Some(nothing));
    }

    #[test]
    fn a_long_day_is_added_up_from_what_is_done_and_ahead() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        for metres in [6000, 9000] {
            let draft = WorkoutDraft {
                distance: Some(metres),
                ..planned(2, Kind::Run, 60)
            };
            add_workout(&store, draft);
        }
        publish(&store, &done(1, day(2), "running", 60, 8000));
        let totals = week_actual(&store, MONDAY, day(2)).unwrap().totals.unwrap();
        // The longer workout is done, the shorter one of the evening is not.
        let longest = totals.longest;
        assert_eq!((longest.done, longest.planned), (Some(8000), 14_000));
        assert_eq!((longest.done_share, longest.planned_share), (None, None));
    }

    #[test]
    fn the_sheet_offers_what_can_be_linked() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let run = add_workout(&store, planned(1, Kind::Run, 60));
        let other = add_workout(&store, planned(3, Kind::Run, 60));
        let rest = add_workout(&store, workout(day(4), Kind::Rest));
        for (id, offset) in [(1, 0), (2, 3), (3, 4), (4, 7)] {
            publish(&store, &done(id, day(offset), "running", 60, 0));
        }
        let sheet = |id: &str, today| workout_sheet(&store, id, today).unwrap();
        let shown = sheet(&other, day(3)).unwrap();
        let choices = shown.choices.iter().map(|c| (c.activity.id, c.is_taken));
        assert_eq!(choices.collect::<Vec<_>>(), [(1, false), (3, false)]);
        assert!(!shown.can_be_marked);
        // The one it has is no choice.
        let ids = |id: &str| {
            sheet(id, day(3))
                .unwrap()
                .choices
                .into_iter()
                .map(|c| c.activity.id)
        };
        assert!(!ids(&other).any(|id| id == 2));
        assert!(
            !sheet(&run, day(0))
                .unwrap()
                .choices
                .iter()
                .any(|c| c.is_taken)
        );
        let shown = sheet(&run, day(2)).unwrap();
        assert!(
            shown
                .choices
                .iter()
                .any(|c| c.activity.id == 2 && c.is_taken)
        );
        assert_eq!((shown.can_be_marked, shown.by_hand), (true, None));
        assert!(!sheet(&run, day(0)).unwrap().can_be_marked);
        assert_eq!(sheet(&rest, day(4)), None);
    }

    #[test]
    fn what_was_given_to_the_wrong_one_of_a_day_is_put_right_today() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let hard = WorkoutDraft {
            is_hard: true,
            ..planned(1, Kind::Run, 60)
        };
        let hard = add_workout(&store, hard);
        let easy = add_workout(&store, planned(1, Kind::Run, 40));
        publish(&store, &done(1, day(1), "running", 40, 6000));
        assert_eq!(matched(&store), (vec![1, 0], vec![]));
        let sheet = workout_sheet(&store, &easy, day(1)).unwrap().unwrap();
        assert!(
            sheet
                .choices
                .iter()
                .any(|c| c.activity.id == 1 && c.is_taken)
        );
        // Either way it goes to the easy one.
        put_right(&store, &easy, Correction::Link(1));
        assert_eq!(matched(&store), (vec![0, 1], vec![]));
        put_right(&store, &easy, Correction::Automatic);
        put_right(&store, &hard, Correction::Unlink(1));
        assert_eq!(matched(&store), (vec![0, 1], vec![]));
    }

    #[test]
    fn all_weeks_show_what_was_done_until_now() {
        let store = store();
        add_weeks(&store, &[day(-14), day(-7), MONDAY]);
        let long = add_workout(&store, planned(-3, Kind::Run, 100));
        publish(&store, &done(1, day(0), "running", 200, 0));
        let shown = |today| {
            let items = overview(&store, today).unwrap().items.into_iter();
            let weeks = items.map(|item| match item {
                Item::Week(week) => (week.planned, week.done, week.done_share),
                Item::Date(date) => panic!("{date:?}"),
            });
            weeks.collect::<Vec<_>>()
        };
        let nothing = (None, None, None);
        let now = (None, Some(200), Some(1.0));
        assert_eq!(shown(day(0)), [nothing, (Some(100), None, None), now]);
        publish(&store, &done(2, day(-3), "running", 150, 0));
        let over = (Some(100), Some(150), Some(0.75));
        assert_eq!(shown(day(0)), [nothing, over, now]);
        // One without an activity is known to be empty once Garmin has all its days.
        upload(&store, day(-8));
        assert_eq!(shown(day(0))[0], nothing);
        upload(&store, day(0));
        assert_eq!(shown(day(0))[0], (None, Some(0), Some(0.0)));
        activity::withdraw(store.conn(), 2).unwrap();
        put_right(&store, &long, Correction::Mark);
        assert_eq!(shown(day(0))[1], (Some(100), Some(100), Some(0.5)));
    }
}
