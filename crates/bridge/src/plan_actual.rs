//! The plan against what was done: the week, the sheets of a workout and of an activity, and the
//! load. Times are in minutes moving, distances and climbing in metres.

use hugin_garmin as garmin;
use hugin_training as training;
use jiff::civil::Date;
use uuid::Uuid;

use crate::health::Sport;
use crate::plan::PlanWorkout;
use crate::{BridgeError, Hugin, now};

/// Goes with [`crate::plan::PlanWeek`], which has the state, the hints and the key dates of the same
/// days.
#[derive(uniffi::Record)]
pub struct PlanWeekActual {
    pub monday: Date,
    /// None outside the plan.
    pub totals: Option<PlanTotals>,
    /// Of all activities on foot. None without any heart rate.
    pub easy_share: Option<PlanEasyShare>,
    /// From Monday to Sunday, outside the plan too.
    pub days: Vec<PlanDayActual>,
}

#[derive(uniffi::Record)]
pub struct PlanTotals {
    /// Whether anything is known of what was done. If so, a `done` without a value was not measured.
    pub is_known: bool,
    /// On foot.
    pub minutes: PlanProgress,
    /// On foot and touring.
    pub climb: PlanProgress,
    /// The distance on foot of the longest day.
    pub longest: PlanProgress,
}

#[derive(uniffi::Record)]
pub struct PlanProgress {
    pub target: Option<u32>,
    pub done: Option<u32>,
    /// Of the workouts still to come, or of all while nothing is known of the week. For the longest
    /// day, how long it will be.
    pub planned: u32,
    /// Of the target, for the bar. None without one.
    pub done_share: Option<f64>,
    /// What the bar goes on with. Both together are at most 1.
    pub planned_share: Option<f64>,
    /// In a week with a typical week that is not over: how much more than the target both are
    /// together, less below 0. None if it fits.
    pub off: Option<i32>,
    /// Whether something in it has no value, so that `off` may be nearer to the target.
    pub lacks_some: bool,
}

/// The shares add up to 1.
#[derive(uniffi::Record)]
pub struct PlanEasyShare {
    /// Heart rate zones 1 and 2.
    pub easy: PlanZones,
    /// Zone 3.
    pub medium: PlanZones,
    /// Zones 4 and 5.
    pub hard: PlanZones,
    /// Where the bar has its mark, 0 to 1.
    pub goal: f64,
}

#[derive(uniffi::Record)]
pub struct PlanZones {
    pub minutes: u32,
    pub share: f64,
}

#[derive(uniffi::Record)]
pub struct PlanDayActual {
    pub day: Date,
    pub workouts: Vec<PlanWorkoutActual>,
    /// The activities that complete no workout.
    pub extra: Vec<PlanActivity>,
}

#[derive(uniffi::Record)]
pub struct PlanWorkoutActual {
    pub workout: PlanWorkout,
    /// None for a rest.
    pub outcome: Option<PlanOutcome>,
}

#[derive(uniffi::Enum)]
pub enum PlanOutcome {
    /// Of today or a day to come, and not done yet.
    Ahead,
    /// The day is over, but the watch has not uploaded all of it.
    Waiting,
    /// The day is over, and there is no data of Garmin for it.
    Unknown,
    NotDone,
    /// On purpose, after a bad morning.
    Skipped,
    Done {
        /// None if it is only marked as done, then its planned values count.
        activity: Option<PlanActivity>,
        /// "Shorter than planned".
        is_shorter: bool,
        /// "Faster than planned".
        is_faster: bool,
    },
}

#[derive(uniffi::Record)]
pub struct PlanActivity {
    pub id: i64,
    pub day: Date,
    pub sport: Sport,
    /// Garmin's type in words, such as "Trail running".
    pub name: Option<String>,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    /// As entered by hand, or else as measured.
    pub climb: Option<u32>,
    /// Whether climbing can be entered, changed or removed: on a treadmill. An incline also needs a
    /// `distance`.
    pub takes_climb: bool,
    /// What was entered by hand.
    pub entered: Option<PlanClimb>,
}

#[derive(uniffi::Enum)]
pub enum PlanClimb {
    Metres { climb: u32 },
    Incline { percent: f64 },
}

/// What the sheet of a workout shows and offers, besides its draft.
#[derive(uniffi::Record)]
pub struct PlanWorkoutLinks {
    pub outcome: PlanOutcome,
    pub by_hand: Option<PlanByHand>,
    /// Whether something was linked or unlinked, which [`PlanCorrection::Automatic`] forgets.
    pub is_corrected: bool,
    /// The other activities of its week, which can be linked, those of its day first.
    pub choices: Vec<PlanChoice>,
    pub can_be_marked: bool,
}

#[derive(uniffi::Record)]
pub struct PlanChoice {
    pub activity: PlanActivity,
    /// It completes another workout, which loses it if it is linked here.
    pub is_taken: bool,
}

#[derive(uniffi::Enum)]
pub enum PlanByHand {
    /// Linked to this one.
    Activity { id: i64 },
    /// Marked as done. Its planned values count until an activity matches it.
    Done,
    /// [`crate::plan_adapting::PlanRelief::Rest`] was chosen.
    Skipped,
}

/// What the user puts right about a workout.
#[derive(uniffi::Enum)]
pub enum PlanCorrection {
    Link {
        activity: i64,
    },
    /// This activity never matches it again, another one can.
    Unlink {
        activity: i64,
    },
    /// As done.
    Mark,
    /// Neither done nor skipped on purpose.
    Unmark,
    /// Forgets what was linked and unlinked.
    Automatic,
}

#[derive(uniffi::Record)]
pub struct PlanLoad {
    /// The training load of the last 7 days against the weekly average of the last 28, to two
    /// decimals.
    pub ratio: f64,
    pub growth: PlanGrowth,
}

#[derive(uniffi::Enum)]
pub enum PlanGrowth {
    Steady,
    Rising,
    /// The plan card on Health says so.
    TooFast,
}

/// The metres of climbing on a treadmill of this distance. Reads no data, so sheets call it
/// directly.
#[uniffi::export]
pub fn plan_climb_of_incline(distance: u32, percent: f64) -> u32 {
    training::climb_of_incline(f64::from(distance), percent)
}

#[uniffi::export]
impl Hugin {
    /// What was done in the week of `day`, whether the plan has it or not.
    pub fn plan_week_actual(&self, day: Date, today: Date) -> Result<PlanWeekActual, BridgeError> {
        let store = self.adapted(today)?;
        Ok(training::week_actual(&store, day, today)?.into())
    }

    /// None for a rest and once the workout is deleted.
    pub fn plan_workout_links(
        &self,
        id: String,
        today: Date,
    ) -> Result<Option<PlanWorkoutLinks>, BridgeError> {
        let store = self.adapted(today)?;
        let sheet = training::workout_sheet(&store, &id, today)?;
        Ok(sheet.map(Into::into))
    }

    pub fn correct_plan_workout(
        &self,
        id: String,
        correction: PlanCorrection,
    ) -> Result<(), BridgeError> {
        Ok(training::correct(
            &self.store(),
            Uuid::now_v7(),
            now(),
            &id,
            correction.into(),
        )?)
    }

    /// None once Garmin has deleted it.
    pub fn plan_activity(&self, id: i64) -> Result<Option<PlanActivity>, BridgeError> {
        Ok(training::activity(&self.store(), id)?.map(Into::into))
    }

    /// Enters the climbing of an activity. None removes what was entered.
    pub fn set_plan_activity_climb(
        &self,
        id: i64,
        climb: Option<PlanClimb>,
    ) -> Result<(), BridgeError> {
        Ok(training::set_climb(
            &self.store(),
            Uuid::now_v7(),
            now(),
            id,
            climb.map(Into::into),
        )?)
    }

    /// None in the first 28 days since the first activity, and when Garmin gave no load.
    pub fn plan_load(&self, today: Date) -> Result<Option<PlanLoad>, BridgeError> {
        let load = training::load(&self.store(), today)?;
        Ok(load.map(|load| PlanLoad {
            ratio: load.ratio,
            growth: load.growth.into(),
        }))
    }
}

same_variants!(training::Growth => PlanGrowth: Steady Rising TooFast);

impl From<training::WeekActual> for PlanWeekActual {
    fn from(week: training::WeekActual) -> Self {
        Self {
            monday: week.monday,
            totals: week.totals.map(|totals| PlanTotals {
                is_known: totals.is_known,
                minutes: totals.minutes.into(),
                climb: totals.climb.into(),
                longest: totals.longest.into(),
            }),
            easy_share: week.easy_share.map(|share| PlanEasyShare {
                easy: share.easy.into(),
                medium: share.medium.into(),
                hard: share.hard.into(),
                goal: share.goal,
            }),
            days: week.days.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::Progress> for PlanProgress {
    fn from(progress: training::Progress) -> Self {
        Self {
            target: progress.target,
            done: progress.done,
            planned: progress.planned,
            done_share: progress.done_share,
            planned_share: progress.planned_share,
            off: progress.off,
            lacks_some: progress.lacks_some,
        }
    }
}

impl From<training::Part> for PlanZones {
    fn from(part: training::Part) -> Self {
        Self {
            minutes: part.minutes,
            share: part.share,
        }
    }
}

impl From<training::DayActual> for PlanDayActual {
    fn from(day: training::DayActual) -> Self {
        let workouts = day.workouts.into_iter();
        Self {
            day: day.day,
            workouts: workouts.map(Into::into).collect(),
            extra: day.extra.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::WorkoutActual> for PlanWorkoutActual {
    fn from(workout: training::WorkoutActual) -> Self {
        Self {
            workout: workout.workout.into(),
            outcome: workout.outcome.map(Into::into),
        }
    }
}

impl From<training::Outcome> for PlanOutcome {
    fn from(outcome: training::Outcome) -> Self {
        match outcome {
            training::Outcome::Ahead => Self::Ahead,
            training::Outcome::Waiting => Self::Waiting,
            training::Outcome::Unknown => Self::Unknown,
            training::Outcome::NotDone => Self::NotDone,
            training::Outcome::Skipped => Self::Skipped,
            training::Outcome::Done {
                activity,
                is_shorter,
                is_faster,
            } => Self::Done {
                activity: activity.map(Into::into),
                is_shorter,
                is_faster,
            },
        }
    }
}

impl From<training::Activity> for PlanActivity {
    fn from(activity: training::Activity) -> Self {
        let sport = activity.sport.as_deref().unwrap_or_default();
        Self {
            id: activity.id,
            day: activity.day,
            sport: garmin::Sport::of(sport).into(),
            name: garmin::in_words(sport),
            minutes: activity.minutes(),
            distance: activity.distance(),
            climb: activity.climb(),
            takes_climb: activity.takes_climb(),
            entered: activity.entered.map(Into::into),
        }
    }
}

impl From<training::WorkoutSheet> for PlanWorkoutLinks {
    fn from(sheet: training::WorkoutSheet) -> Self {
        let choices = sheet.choices.into_iter();
        Self {
            outcome: sheet.outcome.into(),
            by_hand: sheet.by_hand.map(Into::into),
            is_corrected: sheet.is_corrected,
            choices: choices
                .map(|choice| PlanChoice {
                    activity: choice.activity.into(),
                    is_taken: choice.is_taken,
                })
                .collect(),
            can_be_marked: sheet.can_be_marked,
        }
    }
}

impl From<training::ByHand> for PlanByHand {
    fn from(by_hand: training::ByHand) -> Self {
        match by_hand {
            training::ByHand::Activity(id) => Self::Activity { id },
            training::ByHand::Done => Self::Done,
            training::ByHand::Skipped => Self::Skipped,
        }
    }
}

impl From<PlanCorrection> for training::Correction {
    fn from(correction: PlanCorrection) -> Self {
        match correction {
            PlanCorrection::Link { activity } => Self::Link(activity),
            PlanCorrection::Unlink { activity } => Self::Unlink(activity),
            PlanCorrection::Mark => Self::Mark,
            PlanCorrection::Unmark => Self::Unmark,
            PlanCorrection::Automatic => Self::Automatic,
        }
    }
}

impl From<training::Climb> for PlanClimb {
    fn from(climb: training::Climb) -> Self {
        match climb {
            training::Climb::Metres(climb) => Self::Metres { climb },
            training::Climb::Incline(percent) => Self::Incline { percent },
        }
    }
}

impl From<PlanClimb> for training::Climb {
    fn from(climb: PlanClimb) -> Self {
        match climb {
            PlanClimb::Metres { climb } => Self::Metres(climb),
            PlanClimb::Incline { percent } => Self::Incline(percent),
        }
    }
}
