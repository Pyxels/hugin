//! The training plan: the card on Health, the week, the list of all weeks, their sheets, the
//! typical weeks it is filled from, and the import of a file. Times are in minutes, distances and climbing
//! in metres.

use hugin_training::{self as training, FileError, Problem, TrainingError};
use jiff::civil::{Date, Weekday};
use uuid::Uuid;

use crate::plan_actual::PlanWorkoutActual;
use crate::plan_adapting::PlanShare;
use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct PlanCard {
    /// The workouts of today with what became of them, or those of the next day that has any not
    /// done yet, without rests. Empty when none are left.
    pub workouts: Vec<PlanWorkoutActual>,
    /// The next race, or the one that is on.
    pub race: Option<PlanRace>,
    /// How many times the usual load the last week had, if that is rising too fast.
    pub too_fast: Option<f64>,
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
    /// Whether it is in the plan and has days after today, the only ones that are filled.
    pub can_be_filled: bool,
    /// Empty outside the plan.
    pub hints: Vec<PlanHint>,
    /// From Monday to Sunday, outside the plan too.
    pub days: Vec<PlanDay>,
}

#[derive(uniffi::Enum)]
pub enum PlanWeekState {
    InPlan {
        draft: Box<PlanWeekDraft>,
        /// How many workouts on foot say no time and have no activity, so the hours lack them.
        untimed: u32,
        /// The name of the typical week it is filled from.
        filled_from: Option<String>,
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

/// `percent` is how much more it is than in the last week before that was not lighter.
#[derive(uniffi::Enum)]
pub enum PlanHint {
    /// On foot.
    MoreMinutes {
        percent: u32,
    },
    MoreClimb {
        percent: u32,
    },
    /// The week is the last of `weeks` in a row.
    NoLighterWeek {
        weeks: u32,
    },
}

/// Its workouts are in [`crate::plan_actual::PlanDayActual`].
#[derive(uniffi::Record)]
pub struct PlanDay {
    pub day: Date,
    /// Those the day belongs to.
    pub dates: Vec<PlanDate>,
}

#[derive(uniffi::Record)]
pub struct PlanWorkout {
    pub id: String,
    pub draft: PlanWorkoutDraft,
    /// As it was planned, if what makes up for others or an easier day changed it.
    pub planned: Option<PlanWorkoutDraft>,
    /// What it has more than planned, for missed ones.
    pub added: Option<PlanShare>,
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
    /// Whether `minutes` is a target.
    pub has_target: bool,
    /// The length of the bar, 0 to 1.
    pub share: f64,
    /// What was done on foot in a week that is over. None if nothing is known of it.
    pub done: Option<u32>,
    /// The length of its bar, on the same scale.
    pub done_share: Option<f64>,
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
    /// The id of the typical week it is filled from. Without one it stays as it is.
    pub typical_week: Option<String>,
}

#[derive(uniffi::Record)]
pub struct PlanTypicalWeek {
    pub id: String,
    pub draft: PlanTypicalWeekDraft,
}

#[derive(uniffi::Record)]
pub struct PlanTypicalWeekDraft {
    pub name: String,
    /// By weekday when read, in any order when saved.
    pub workouts: Vec<PlanTypicalWorkout>,
}

#[derive(uniffi::Record)]
pub struct PlanTypicalWorkout {
    /// None for a new one. An old one keeps it, for it ties the filled workouts to it.
    pub id: Option<String>,
    pub weekday: Weekday,
    /// It takes the longest day of the week. At most one can be it; on another workout than an
    /// easy run or hike the mark is dropped.
    pub is_long: bool,
    /// Not a race.
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
    pub note: Option<String>,
}

/// The answer to [`PlanSaved::Asks`].
#[derive(uniffi::Enum)]
pub enum PlanOwnChanges {
    /// Fits only the other workouts.
    Keep,
    /// Fills the whole week anew.
    Replace,
}

#[derive(uniffi::Enum)]
pub enum PlanSaved {
    Done,
    /// Nothing was changed: of the `weeks` to fill, `own` have own changes in days to come. The
    /// same call with an answer does it.
    Asks {
        weeks: u32,
        own: u32,
    },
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

/// Whether a workout can be the long one of a typical week.
#[uniffi::export]
pub fn can_plan_workout_be_long(kind: PlanWorkoutKind, is_hard: bool) -> bool {
    training::can_be_long(kind.into(), is_hard)
}

/// The workout of a typical week as it will be saved, or what is wrong with it.
#[uniffi::export]
pub fn check_plan_typical_workout(
    workout: PlanTypicalWorkout,
) -> Result<PlanTypicalWorkout, BridgeError> {
    let workout = training::TypicalWorkout::from(workout).checked()?;
    Ok(workout.into())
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
        let store = self.adapted(today)?;
        let card = training::card(&store, today)?;
        Ok(card.map(|card| PlanCard {
            too_fast: card.too_fast,
            workouts: card.workouts.into_iter().map(Into::into).collect(),
            race: card.race.map(|race| PlanRace {
                name: race.name,
                first_day: race.first_day,
                days_left: race.days_left,
            }),
        }))
    }

    /// The week of `day`, whether the plan has it or not.
    pub fn plan_week(&self, day: Date, today: Date) -> Result<PlanWeek, BridgeError> {
        let store = self.adapted(today)?;
        let week = training::week(&store, day, today)?;
        Ok(PlanWeek {
            monday: week.monday,
            state: week.state.into(),
            can_be_filled: week.can_be_filled,
            hints: week.hints.into_iter().map(Into::into).collect(),
            days: week.days.into_iter().map(Into::into).collect(),
        })
    }

    pub fn plan_overview(&self, today: Date) -> Result<PlanOverview, BridgeError> {
        let store = self.adapted(today)?;
        let overview = training::overview(&store, today)?;
        Ok(PlanOverview {
            items: overview.items.into_iter().map(Into::into).collect(),
            open_at: overview.open_at.map(|index| index as u32),
        })
    }

    /// As the week showed it, also with what it makes up for others. None once it is deleted, as
    /// below.
    pub fn plan_workout(
        &self,
        id: String,
        today: Date,
    ) -> Result<Option<PlanWorkout>, BridgeError> {
        let store = self.adapted(today)?;
        let workout = training::workout(&store, &id)?;
        Ok(workout.map(Into::into))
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

    /// Changes the week of `day`, or puts it back into a gap. Its days after `today` are filled if
    /// its targets or its typical week change. `answer` is None until `Asks` was returned, here and
    /// below.
    pub fn save_plan_week(
        &self,
        day: Date,
        draft: PlanWeekDraft,
        today: Date,
        answer: Option<PlanOwnChanges>,
    ) -> Result<PlanSaved, BridgeError> {
        let edit = edit(today, answer);
        Ok(training::save_week(&self.store(), &edit, day, draft.into())?.into())
    }

    /// Fills the days after `today` of the week of `day` anew. A week without a typical week stays
    /// as it is.
    pub fn refill_plan_week(
        &self,
        day: Date,
        today: Date,
        answer: Option<PlanOwnChanges>,
    ) -> Result<PlanSaved, BridgeError> {
        Ok(training::refill_week(&self.store(), &edit(today, answer), day)?.into())
    }

    /// By name.
    pub fn plan_typical_weeks(&self) -> Result<Vec<PlanTypicalWeek>, BridgeError> {
        let weeks = training::typical_weeks(&self.store())?;
        Ok(weeks.into_iter().map(Into::into).collect())
    }

    /// `id` is None for a new one. Fills all weeks that use it if its workouts change.
    pub fn save_plan_typical_week(
        &self,
        id: Option<String>,
        draft: PlanTypicalWeekDraft,
        today: Date,
        answer: Option<PlanOwnChanges>,
    ) -> Result<PlanSaved, BridgeError> {
        let id = id.unwrap_or_else(new_id);
        let edit = edit(today, answer);
        Ok(training::save_typical_week(&self.store(), &edit, &id, draft.into())?.into())
    }

    /// The weeks that use it keep their workouts and are without a typical week.
    pub fn delete_plan_typical_week(&self, id: String) -> Result<(), BridgeError> {
        Ok(training::delete_typical_week(&self.store(), now(), &id)?)
    }

    /// Removes the week of `day` with its workouts. Key dates stay.
    pub fn delete_plan_week(&self, day: Date) -> Result<(), BridgeError> {
        Ok(training::delete_week(&self.store(), now(), day)?)
    }

    /// `id` is None for a new one. `start` is what the form began with, which may be another by now:
    /// only what the draft has otherwise is changed. Another day moves it.
    pub fn save_plan_workout(
        &self,
        id: Option<String>,
        start: PlanWorkoutDraft,
        draft: PlanWorkoutDraft,
    ) -> Result<(), BridgeError> {
        let id = id.unwrap_or_else(new_id);
        Ok(training::save_workout(
            &self.store(),
            &id,
            now(),
            Some(start.into()),
            draft.into(),
        )?)
    }

    pub fn delete_plan_workout(&self, id: String) -> Result<(), BridgeError> {
        Ok(training::delete_workout(&self.store(), now(), &id)?)
    }

    /// `id` is None for a new one. Fills the weeks whose days it changes, as deleting does.
    pub fn save_plan_date(
        &self,
        id: Option<String>,
        draft: PlanDateDraft,
        today: Date,
        answer: Option<PlanOwnChanges>,
    ) -> Result<PlanSaved, BridgeError> {
        let id = id.unwrap_or_else(new_id);
        let edit = edit(today, answer);
        Ok(training::save_date(&self.store(), &edit, &id, draft.into())?.into())
    }

    pub fn delete_plan_date(
        &self,
        id: String,
        today: Date,
        answer: Option<PlanOwnChanges>,
    ) -> Result<PlanSaved, BridgeError> {
        Ok(training::delete_date(&self.store(), &edit(today, answer), &id)?.into())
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

fn edit(today: Date, answer: Option<PlanOwnChanges>) -> training::Edit {
    training::Edit {
        new_id: Uuid::now_v7,
        now: now(),
        today,
        own_changes: answer.map(Into::into),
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
            TrainingError::TypicalWeekNameMissing => Self::PlanTypicalWeekNameMissing,
            TrainingError::SeveralLongWorkouts => Self::PlanSeveralLongWorkouts,
            TrainingError::TypicalRace => Self::PlanTypicalRace,
            TrainingError::DaysReversed => Self::PlanDateReversed,
            TrainingError::NotNumber { number } => Self::PlanNumberInvalid {
                number: number.into(),
            },
            TrainingError::OutOfRange { number, high } => Self::PlanNumberOutOfRange {
                number: number.into(),
                high,
            },
            TrainingError::InclineOutOfRange { high } => Self::PlanInclineOutOfRange { high },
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

same_variants!(PlanOwnChanges => training::OwnChanges: Keep Replace);

impl From<training::Saved> for PlanSaved {
    fn from(saved: training::Saved) -> Self {
        match saved {
            training::Saved::Done => Self::Done,
            training::Saved::Asks { weeks, own } => Self::Asks { weeks, own },
        }
    }
}

impl From<training::Hint> for PlanHint {
    fn from(hint: training::Hint) -> Self {
        match hint {
            training::Hint::MoreMinutes { percent } => Self::MoreMinutes { percent },
            training::Hint::MoreClimb { percent } => Self::MoreClimb { percent },
            training::Hint::NoLighterWeek { weeks } => Self::NoLighterWeek { weeks },
        }
    }
}

impl From<training::TypicalWeek> for PlanTypicalWeek {
    fn from(week: training::TypicalWeek) -> Self {
        let workouts = week.draft.workouts.into_iter();
        Self {
            id: week.id,
            draft: PlanTypicalWeekDraft {
                name: week.draft.name,
                workouts: workouts.map(Into::into).collect(),
            },
        }
    }
}

impl From<PlanTypicalWeekDraft> for training::TypicalWeekDraft {
    fn from(draft: PlanTypicalWeekDraft) -> Self {
        Self {
            name: draft.name,
            workouts: draft.workouts.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::WeekState> for PlanWeekState {
    fn from(state: training::WeekState) -> Self {
        match state {
            training::WeekState::InPlan {
                week,
                filled_from,
                untimed,
            } => Self::InPlan {
                draft: Box::new(week.into()),
                untimed,
                filled_from,
            },
            training::WeekState::NoPlan => Self::NoPlan,
            training::WeekState::BeforePlan { first_monday } => Self::BeforePlan { first_monday },
            training::WeekState::Gap => Self::Gap,
            training::WeekState::AfterPlan { last_sunday } => Self::AfterPlan { last_sunday },
        }
    }
}

impl From<training::Day> for PlanDay {
    fn from(day: training::Day) -> Self {
        Self {
            day: day.day,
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
            has_target: week.has_target,
            share: week.share,
            done: week.done,
            done_share: week.done_share,
        }
    }
}

impl From<training::Workout> for PlanWorkout {
    fn from(workout: training::Workout) -> Self {
        Self {
            id: workout.id,
            draft: workout.draft.into(),
            planned: workout.planned.map(Into::into),
            added: workout.added.map(Into::into),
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
    minutes climb longest phase note is_key is_lighter typical_week);
same_fields!(PlanWorkoutDraft, training::WorkoutDraft:
    day kind is_hard minutes distance climb note);
same_fields!(PlanTypicalWorkout, training::TypicalWorkout:
    id weekday is_long kind is_hard minutes distance climb note);
same_fields!(PlanDateDraft, training::DateDraft: name first_day last_day kind note);
