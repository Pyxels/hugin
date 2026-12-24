//! Days as columns, with a part for each workout.

use hugin_training as training;
use jiff::civil::Date;

use crate::plan::{PlanTypicalWeekDraft, PlanWorkoutKind};

#[derive(uniffi::Record)]
pub struct PlanColumn {
    pub day: Date,
    /// Of the day, from the ground up. A rest is one without minutes.
    pub parts: Vec<PlanColumnPart>,
    /// The name of the race that is on.
    pub race: Option<String>,
    pub time_off: Option<String>,
    pub note: Option<String>,
}

#[derive(uniffi::Record)]
pub struct PlanColumnPart {
    /// Its id. None for what was done beside the plan, and in a preview.
    pub workout: Option<String>,
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    pub is_race: bool,
    pub state: PlanPartState,
    /// As done, else as planned.
    pub minutes: u32,
    /// The plan says no time, and `minutes` only gives it a height.
    pub is_guess: bool,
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
            state: part.state.into(),
            minutes: part.minutes,
            is_guess: part.is_guess,
            share: part.share,
            moved_share: part.moved_share,
        }
    }
}
