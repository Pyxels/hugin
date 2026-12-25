//! Days as columns, with a part for each workout.

use hugin_training as training;
use jiff::civil::Date;

use crate::plan::{PlanTypicalWeekDraft, PlanWorkoutKind};
use crate::plan_changes::PlanOnFoot;

#[derive(uniffi::Record)]
pub struct PlanColumn {
    pub day: Date,
    /// Of the day, from the ground up. A rest is one without minutes.
    pub parts: Vec<PlanColumnPart>,
    /// The name of the race that is on.
    pub race: Option<String>,
    pub time_off: Option<String>,
    pub note: Option<String>,
    /// Of what is planned and done together, else of what was missed or skipped. None if nothing
    /// says a time.
    pub minutes: Option<u32>,
    /// The distance of the same ones, while nothing says a time.
    pub metres: Option<u32>,
    /// Whether some of them have no such value, so that it is at least this.
    pub is_least: bool,
}

#[derive(uniffi::Record)]
pub struct PlanColumnPart {
    /// Its id. None for what was done beside the plan, and in a preview.
    pub workout: Option<String>,
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    pub is_race: bool,
    /// Whether it is called a long one.
    pub is_long: bool,
    pub state: PlanPartState,
    /// As done, else as planned.
    pub minutes: u32,
    /// The plan says no time, and `minutes` only gives it a height.
    pub is_guess: bool,
    /// The planned distance, while `minutes` is a guess.
    pub metres: Option<u32>,
    /// Its height, 0 to 1 of the highest column on the screen.
    pub share: f64,
    /// How much of `share`, at its top, was moved here from missed ones.
    pub moved_share: f64,
}

#[derive(uniffi::Enum)]
pub enum PlanPartState {
    Planned,
    Done,
    Missed,
    Skipped,
    /// For the watch.
    Waiting,
    /// Its day is over, and nobody knows.
    Unknown,
}

/// A typical week as it is being edited, from the Monday `monday` on. Reads no data, so the screen
/// calls it directly.
#[uniffi::export]
pub fn plan_typical_columns(week: PlanTypicalWeekDraft, monday: Date) -> Vec<PlanColumn> {
    let columns = training::typical_columns(&week.into(), monday);
    columns.into_iter().map(Into::into).collect()
}

/// What a usual week has on foot as it is being edited. None if it has neither times nor distances.
/// Reads no data either.
#[uniffi::export]
pub fn plan_typical_on_foot(week: PlanTypicalWeekDraft) -> Option<PlanOnFoot> {
    let week = training::TypicalWeekDraft::from(week);
    week.on_foot().map(Into::into)
}

same_variants!(training::PartState => PlanPartState:
    Planned Done Missed Skipped Waiting Unknown);

impl From<training::Column> for PlanColumn {
    fn from(column: training::Column) -> Self {
        Self {
            day: column.day,
            parts: column.parts.into_iter().map(Into::into).collect(),
            race: column.race,
            time_off: column.time_off,
            note: column.note,
            minutes: column.minutes,
            metres: column.metres,
            is_least: column.is_least,
        }
    }
}

impl From<training::ColumnPart> for PlanColumnPart {
    fn from(part: training::ColumnPart) -> Self {
        Self {
            workout: part.workout,
            kind: part.kind.into(),
            is_hard: part.is_hard,
            is_race: part.is_race,
            is_long: part.is_long,
            state: part.state.into(),
            minutes: part.minutes,
            is_guess: part.is_guess,
            metres: part.metres,
            share: part.share,
            moved_share: part.moved_share,
        }
    }
}
