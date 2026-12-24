//! The training plan: the card on Health, the week, the list of all weeks, their sheets, and the
//! import of a file. Times are in minutes, distances and climbing in metres.

use hugin_training::{self as training, FileError, Problem, TrainingError};
use jiff::civil::Date;
use uuid::Uuid;

use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct PlanCard {
    /// The workouts of today, or of the next day that has any besides rest. Empty when none are
    /// left.
    pub workouts: Vec<PlanWorkout>,
    /// The next race, or the one that is on.
    pub race: Option<PlanRace>,
}

#[derive(uniffi::Record)]
pub struct PlanRace {
    pub name: String,
    pub first_day: Date,
    /// 0 once it has begun.
    pub days_left: u32,
}

#[derive(uniffi::Record)]
pub struct PlanWeek {
    pub monday: Date,
    pub state: PlanWeekState,
    /// From Monday to Sunday, outside the plan too.
    pub days: Vec<PlanDay>,
}

#[derive(uniffi::Enum)]
pub enum PlanWeekState {
    InPlan {
        draft: PlanWeekDraft,
        /// On foot.
        minutes: PlanGoal,
        /// On foot and touring.
        climb: PlanGoal,
        /// The distance on foot of the longest day.
        longest: PlanGoal,
    },
    /// The plan has no weeks.
    NoPlan,
    BeforePlan {
        first_monday: Date,
    },
    /// Removed from the middle of the plan. Saving a draft puts it back.
    Gap,
    AfterPlan {
        last_sunday: Date,
    },
}

/// A target with what the workouts add up to.
#[derive(uniffi::Record)]
pub struct PlanGoal {
    pub target: Option<u32>,
    pub planned: u32,
    /// Of the target, at most 1. None without one.
    pub share: Option<f64>,
}

#[derive(uniffi::Record)]
pub struct PlanDay {
    pub day: Date,
    pub workouts: Vec<PlanWorkout>,
    /// Those the day belongs to.
    pub dates: Vec<PlanDate>,
}

#[derive(uniffi::Record)]
pub struct PlanWorkout {
    pub id: String,
    pub draft: PlanWorkoutDraft,
}

#[derive(uniffi::Record)]
pub struct PlanDate {
    pub id: String,
    pub draft: PlanDateDraft,
}

/// All weeks with the key dates between them, from the first day on.
#[derive(uniffi::Record)]
pub struct PlanOverview {
    pub items: Vec<PlanItem>,
    /// The index of this week, else of the next one, else of the last. None without weeks.
    pub open_at: Option<u32>,
}

#[derive(uniffi::Enum)]
pub enum PlanItem {
    Week { week: PlanWeekRow },
    Date { date: PlanDate },
}

#[derive(uniffi::Record)]
pub struct PlanWeekRow {
    pub monday: Date,
    pub sunday: Date,
    pub phase: Option<String>,
    pub is_key: bool,
    pub is_lighter: bool,
    pub is_this_week: bool,
    /// On foot: the target, or what is planned without one. None if there is neither.
    pub minutes: Option<u32>,
    /// The length of the bar, 0 to 1.
    pub share: f64,
}

/// Here and in the other drafts an empty text counts as none.
#[derive(uniffi::Record)]
pub struct PlanWeekDraft {
    pub minutes: Option<u32>,
    pub climb: Option<u32>,
    pub longest: Option<u32>,
    pub phase: Option<String>,
    pub note: Option<String>,
    pub is_key: bool,
    pub is_lighter: bool,
}

#[derive(uniffi::Record)]
pub struct PlanWorkoutDraft {
    pub day: Date,
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
    pub note: Option<String>,
}

#[derive(Clone, uniffi::Record)]
pub struct PlanDateDraft {
    pub name: String,
    pub first_day: Date,
    pub last_day: Date,
    pub kind: PlanDateKind,
    pub note: Option<String>,
}

#[derive(uniffi::Enum)]
pub enum PlanWorkoutKind {
    Run,
    Hike,
    Touring,
    Bike,
    Strength,
    /// On foot.
    Race,
    Rest,
    Other,
}

#[derive(Clone, uniffi::Enum)]
pub enum PlanDateKind {
    Race,
    NoRunning,
    Note,
}

#[derive(Debug, uniffi::Enum)]
pub enum PlanNumber {
    WeekMinutes,
    WeekClimb,
    WeekLongest,
    WorkoutMinutes,
    WorkoutDistance,
    WorkoutClimb,
}

/// What a checked file holds.
#[derive(uniffi::Record)]
pub struct PlanPreview {
    pub weeks: u32,
    pub workouts: u32,
    pub dates: u32,
}

#[derive(Debug, uniffi::Enum)]
pub enum PlanFileProblem {
    NotJson,
    Missing,
    /// Of another type, no date, or a word that is not among those allowed.
    NotUnderstood,
    NotMonday,
    /// Not between 0 and `high`.
    OutOfRange {
        high: u32,
    },
    /// No such list or field.
    Unknown,
    /// A list or field, or the week with this Monday.
    Repeated,
    /// A rest has only a note.
    OnRest,
    /// No week of the file has the day.
    OutsideWeeks,
    EndsBeforeStart,
}

/// The next number up or down, None past the limits. Reads no data, so sheets call it directly.
#[uniffi::export]
pub fn step_plan_number(number: PlanNumber, value: u32, up: bool) -> Option<u32> {
    training::Number::from(number).step(value, up)
}

/// A value as it is shown and typed: hours for a week, minutes for a workout, km, and metres of
/// climbing. Reads no data, like the next ones.
#[uniffi::export]
pub fn show_plan_number(number: PlanNumber, value: u32) -> f64 {
    training::Number::from(number).shown(value)
}

/// The value of what is typed as [`show_plan_number`] shows it. None if nothing is.
#[uniffi::export]
pub fn read_plan_number(number: PlanNumber, typed: String) -> Result<Option<u32>, BridgeError> {
    Ok(training::Number::from(number).typed(&typed)?)
}

/// The key date with another first day, as long as before.
#[uniffi::export]
pub fn move_plan_date(draft: PlanDateDraft, first_day: Date) -> PlanDateDraft {
    let last_day = training::DateDraft::from(draft.clone()).last_day_from(first_day);
    PlanDateDraft {
        first_day,
        last_day,
        ..draft
    }
}

/// Checks a plan file without changing anything; `import_plan` with the same bytes then replaces
/// the plan. Reads no data, so it is called directly.
#[uniffi::export]
pub fn check_plan_file(file: Vec<u8>) -> Result<PlanPreview, BridgeError> {
    let plan = training::read(&file)?;
    Ok(PlanPreview {
        weeks: plan.weeks.len() as u32,
        workouts: plan.workouts.len() as u32,
        dates: plan.dates.len() as u32,
    })
}

#[uniffi::export]
impl Hugin {
    /// None without a plan.
    pub fn plan_card(&self, today: Date) -> Result<Option<PlanCard>, BridgeError> {
        let card = training::card(&self.store(), today)?;
        Ok(card.map(|card| PlanCard {
            workouts: card.workouts.into_iter().map(Into::into).collect(),
            race: card.race.map(|race| PlanRace {
                name: race.name,
                first_day: race.first_day,
                days_left: race.days_left,
            }),
        }))
    }

    /// The week of `day`, whether the plan has it or not.
    pub fn plan_week(&self, day: Date) -> Result<PlanWeek, BridgeError> {
        let week = training::week(&self.store(), day)?;
        Ok(PlanWeek {
            monday: week.monday,
            state: week.state.into(),
            days: week.days.into_iter().map(Into::into).collect(),
        })
    }

    pub fn plan_overview(&self, today: Date) -> Result<PlanOverview, BridgeError> {
        let overview = training::overview(&self.store(), today)?;
        Ok(PlanOverview {
            items: overview.items.into_iter().map(Into::into).collect(),
            open_at: overview.open_at.map(|index| index as u32),
        })
    }

    /// None once it is deleted, as below.
    pub fn plan_workout(&self, id: String) -> Result<Option<PlanWorkoutDraft>, BridgeError> {
        let workout = training::workout(&self.store(), &id)?;
        Ok(workout.map(|workout| workout.draft.into()))
    }

    pub fn plan_date(&self, id: String) -> Result<Option<PlanDateDraft>, BridgeError> {
        let date = training::key_date(&self.store(), &id)?;
        Ok(date.map(|date| date.draft.into()))
    }

    /// Adds a week after the last one, or this week to an empty or finished plan. Returns its
    /// Monday.
    pub fn add_plan_week(&self, today: Date) -> Result<Date, BridgeError> {
        let id = Uuid::now_v7();
        Ok(training::add_week(&self.store(), id, now(), today)?)
    }

    /// Changes the week of `day`, or puts it back into a gap.
    pub fn save_plan_week(&self, day: Date, draft: PlanWeekDraft) -> Result<(), BridgeError> {
        let id = Uuid::now_v7();
        Ok(training::save_week(
            &self.store(),
            id,
            now(),
            day,
            draft.into(),
        )?)
    }

    /// Removes the week of `day` with its workouts. Key dates stay.
    pub fn delete_plan_week(&self, day: Date) -> Result<(), BridgeError> {
        Ok(training::delete_week(&self.store(), now(), day)?)
    }

    /// `id` is None for a new one. Another day in the draft moves it.
    pub fn save_plan_workout(
        &self,
        id: Option<String>,
        draft: PlanWorkoutDraft,
    ) -> Result<(), BridgeError> {
        let id = id.unwrap_or_else(new_id);
        Ok(training::save_workout(
            &self.store(),
            &id,
            now(),
            draft.into(),
        )?)
    }

    pub fn delete_plan_workout(&self, id: String) -> Result<(), BridgeError> {
        Ok(training::delete_workout(&self.store(), now(), &id)?)
    }

    /// `id` is None for a new one.
    pub fn save_plan_date(
        &self,
        id: Option<String>,
        draft: PlanDateDraft,
    ) -> Result<(), BridgeError> {
        let id = id.unwrap_or_else(new_id);
        Ok(training::save_date(
            &self.store(),
            &id,
            now(),
            draft.into(),
        )?)
    }

    pub fn delete_plan_date(&self, id: String) -> Result<(), BridgeError> {
        Ok(training::delete_date(&self.store(), now(), &id)?)
    }

    /// Replaces the whole plan. A faulty file changes nothing.
    pub fn import_plan(&self, file: Vec<u8>) -> Result<(), BridgeError> {
        let plan = training::read(&file)?;
        Ok(training::replace(
            &self.store(),
            Uuid::now_v7,
            now(),
            &plan,
        )?)
    }
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

impl From<TrainingError> for BridgeError {
    fn from(e: TrainingError) -> Self {
        match e {
            TrainingError::Sqlite(e) => Self::Store(e.to_string()),
            TrainingError::DayOutsidePlan => Self::PlanDayOutside,
            TrainingError::Deleted => Self::PlanEntryDeleted,
            TrainingError::DateNameMissing => Self::PlanDateNameMissing,
            TrainingError::DaysReversed => Self::PlanDateReversed,
            TrainingError::NotNumber { number } => Self::PlanNumberInvalid {
                number: number.into(),
            },
            TrainingError::OutOfRange { number, high } => Self::PlanNumberOutOfRange {
                number: number.into(),
                high,
            },
        }
    }
}

impl From<FileError> for BridgeError {
    fn from(e: FileError) -> Self {
        Self::PlanFileInvalid {
            place: e.place,
            problem: match e.problem {
                Problem::NotJson => PlanFileProblem::NotJson,
                Problem::Missing => PlanFileProblem::Missing,
                Problem::NotUnderstood => PlanFileProblem::NotUnderstood,
                Problem::NotMonday => PlanFileProblem::NotMonday,
                Problem::OutOfRange { high } => PlanFileProblem::OutOfRange { high },
                Problem::Unknown => PlanFileProblem::Unknown,
                Problem::Repeated => PlanFileProblem::Repeated,
                Problem::OnRest => PlanFileProblem::OnRest,
                Problem::OutsideWeeks => PlanFileProblem::OutsideWeeks,
                Problem::EndsBeforeStart => PlanFileProblem::EndsBeforeStart,
            },
        }
    }
}

same_variants!(training::Kind => PlanWorkoutKind:
    Run Hike Touring Bike Strength Race Rest Other);
same_variants!(PlanWorkoutKind => training::Kind:
    Run Hike Touring Bike Strength Race Rest Other);
same_variants!(training::DateKind => PlanDateKind: Race NoRunning Note);
same_variants!(PlanDateKind => training::DateKind: Race NoRunning Note);
same_variants!(training::Number => PlanNumber:
    WeekMinutes WeekClimb WeekLongest WorkoutMinutes WorkoutDistance WorkoutClimb);
same_variants!(PlanNumber => training::Number:
    WeekMinutes WeekClimb WeekLongest WorkoutMinutes WorkoutDistance WorkoutClimb);

impl From<training::WeekState> for PlanWeekState {
    fn from(state: training::WeekState) -> Self {
        match state {
            training::WeekState::InPlan { week, targets } => Self::InPlan {
                draft: week.into(),
                minutes: targets.minutes.into(),
                climb: targets.climb.into(),
                longest: targets.longest.into(),
            },
            training::WeekState::NoPlan => Self::NoPlan,
            training::WeekState::BeforePlan { first_monday } => Self::BeforePlan { first_monday },
            training::WeekState::Gap => Self::Gap,
            training::WeekState::AfterPlan { last_sunday } => Self::AfterPlan { last_sunday },
        }
    }
}

impl From<training::Goal> for PlanGoal {
    fn from(goal: training::Goal) -> Self {
        Self {
            target: goal.target,
            planned: goal.planned,
            share: goal.share,
        }
    }
}

impl From<training::Day> for PlanDay {
    fn from(day: training::Day) -> Self {
        Self {
            day: day.day,
            workouts: day.workouts.into_iter().map(Into::into).collect(),
            dates: day.dates.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::Item> for PlanItem {
    fn from(item: training::Item) -> Self {
        match item {
            training::Item::Week(week) => Self::Week { week: week.into() },
            training::Item::Date(date) => Self::Date { date: date.into() },
        }
    }
}

impl From<training::WeekRow> for PlanWeekRow {
    fn from(week: training::WeekRow) -> Self {
        Self {
            monday: week.monday,
            sunday: week.sunday,
            phase: week.phase,
            is_key: week.is_key,
            is_lighter: week.is_lighter,
            is_this_week: week.is_this_week,
            minutes: week.minutes,
            share: week.share,
        }
    }
}

impl From<training::Workout> for PlanWorkout {
    fn from(workout: training::Workout) -> Self {
        Self {
            id: workout.id,
            draft: workout.draft.into(),
        }
    }
}

impl From<training::KeyDate> for PlanDate {
    fn from(date: training::KeyDate) -> Self {
        Self {
            id: date.id,
            draft: date.draft.into(),
        }
    }
}

/// Maps a record to one with the same fields, and back.
macro_rules! same_fields {
    ($ours:ty, $theirs:ty: $($field:ident)*) => {
        impl From<$theirs> for $ours {
            fn from(draft: $theirs) -> Self {
                Self { $($field: draft.$field.into(),)* }
            }
        }
        impl From<$ours> for $theirs {
            fn from(draft: $ours) -> Self {
                Self { $($field: draft.$field.into(),)* }
            }
        }
    };
}

same_fields!(PlanWeekDraft, training::WeekDraft:
    minutes climb longest phase note is_key is_lighter);
same_fields!(PlanWorkoutDraft, training::WorkoutDraft:
    day kind is_hard minutes distance climb note);
same_fields!(PlanDateDraft, training::DateDraft: name first_day last_day kind note);
