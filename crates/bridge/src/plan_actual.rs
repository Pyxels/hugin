//! The plan against what was done: a workout, an activity, and the load. Times are in minutes moving, distances and climbing in metres.

use hugin_garmin as garmin;
use hugin_training as training;
use jiff::civil::Date;
use uuid::Uuid;

use crate::health::Sport;
use crate::plan::PlanNumber;
use crate::{BridgeError, Hugin, now};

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
    pub is_mostly_easy: bool,
}

#[derive(uniffi::Record)]
pub struct PlanZones {
    pub minutes: u32,
    pub share: f64,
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
    /// What was measured beside what was planned, of those both have.
    pub measures: Vec<PlanMeasure>,
}

/// The shares are of one bar, which the larger one nearly fills.
#[derive(uniffi::Record)]
pub struct PlanMeasure {
    pub number: PlanNumber,
    pub done: u32,
    pub planned: u32,
    pub done_share: f64,
    pub planned_share: f64,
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
    Activity {
        id: i64,
    },
    /// Marked as done. Its planned values count until an activity matches it.
    Done,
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
    /// Where it lies on a scale of 0 to 1.
    pub position: f64,
    /// Up to where on that scale a load is steady, and from there on rising.
    pub steady_until: f64,
    pub rising_until: f64,
}

#[derive(uniffi::Enum)]
pub enum PlanGrowth {
    Steady,
    Rising,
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
}

same_variants!(training::Growth => PlanGrowth: Steady Rising TooFast);

impl From<training::Load> for PlanLoad {
    fn from(load: training::Load) -> Self {
        Self {
            ratio: load.ratio,
            growth: load.growth.into(),
            position: load.position,
            steady_until: load.steady_until,
            rising_until: load.rising_until,
        }
    }
}

impl From<training::EasyShare> for PlanEasyShare {
    fn from(share: training::EasyShare) -> Self {
        Self {
            easy: share.easy.into(),
            medium: share.medium.into(),
            hard: share.hard.into(),
            goal: share.goal,
            is_mostly_easy: share.is_mostly_easy,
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
            measures: sheet.measures.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::Measure> for PlanMeasure {
    fn from(measure: training::Measure) -> Self {
        Self {
            number: measure.number.into(),
            done: measure.done,
            planned: measure.planned,
            done_share: measure.done_share,
            planned_share: measure.planned_share,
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
