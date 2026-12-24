//! The plan as a month calendar, and picking the days of a key date in one.

use hugin_training as training;
use jiff::civil::Date;

use crate::plan::{PlanDate, PlanWorkoutKind};
use crate::plan_column::PlanColumn;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct PlanMonth {
    /// Each that has a day of the month.
    pub weeks: Vec<PlanMonthWeek>,
    /// From the first to the last, outside the plan too.
    pub days: Vec<PlanMonthDay>,
}

#[derive(uniffi::Record)]
pub struct PlanMonthWeek {
    pub is_key: bool,
    pub is_lighter: bool,
}

#[derive(uniffi::Record)]
pub struct PlanMonthDay {
    /// Those the day belongs to.
    pub dates: Vec<PlanDate>,
    pub has_race: bool,
    pub has_note: bool,
    /// Its part of the bar for the days without running.
    pub bar: Option<PlanBarPart>,
    /// As the week has them, rests too.
    pub workouts: Vec<PlanMonthWorkout>,
    /// Whether there are more than those with a mark.
    pub has_more: bool,
    /// On the scale of the month.
    pub column: PlanColumn,
}

/// Without a start or an end the bar goes on, also from one week or month to the next.
#[derive(uniffi::Record)]
pub struct PlanBarPart {
    pub is_start: bool,
    pub is_end: bool,
}

#[derive(uniffi::Record)]
pub struct PlanMonthWorkout {
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    pub state: PlanMarkState,
    /// Only a few of a day have one, and never a rest.
    pub has_mark: bool,
}

#[derive(uniffi::Enum)]
pub enum PlanMarkState {
    /// Nothing is known of it yet, or ever.
    Planned,
    Done,
    NotDone,
    /// On purpose.
    Skipped,
}

/// The first and the last day of a key date while they are picked one after the other.
#[derive(uniffi::Record)]
pub struct PlanPickedDays {
    pub first: Date,
    pub last: Date,
    /// Whether the next tap is the last day.
    pub awaits_last: bool,
}

/// What a tap on `day` makes of the days. Reads no data, so sheets call it directly.
#[uniffi::export]
pub fn tap_plan_day(days: PlanPickedDays, day: Date) -> PlanPickedDays {
    let days = training::PickedDays {
        first: days.first,
        last: days.last,
        awaits_last: days.awaits_last,
    };
    let days = days.tap(day);
    PlanPickedDays {
        first: days.first,
        last: days.last,
        awaits_last: days.awaits_last,
    }
}

#[uniffi::export]
impl Hugin {
    /// The month of `day`, whether the plan has it or not.
    pub fn plan_month(&self, day: Date, today: Date) -> Result<PlanMonth, BridgeError> {
        let store = self.adapted(today)?;
        let month = training::month(&store, day, today)?;
        let weeks = month.weeks.into_iter();
        Ok(PlanMonth {
            weeks: weeks
                .map(|week| PlanMonthWeek {
                    is_key: week.is_key,
                    is_lighter: week.is_lighter,
                })
                .collect(),
            days: month.days.into_iter().map(Into::into).collect(),
        })
    }

    /// Whether the list of all weeks shows as a calendar.
    pub fn plan_shows_calendar(&self) -> Result<bool, BridgeError> {
        Ok(training::shows_calendar(&self.store())?)
    }

    pub fn set_plan_shows_calendar(&self, shows: bool) -> Result<(), BridgeError> {
        Ok(training::set_shows_calendar(&self.store(), shows)?)
    }
}

same_variants!(training::MarkState => PlanMarkState: Planned Done NotDone Skipped);

impl From<training::MonthDay> for PlanMonthDay {
    fn from(day: training::MonthDay) -> Self {
        let workouts = day.workouts.into_iter();
        Self {
            dates: day.dates.into_iter().map(Into::into).collect(),
            has_race: day.has_race,
            has_note: day.has_note,
            bar: day.bar.map(|bar| PlanBarPart {
                is_start: bar.is_start,
                is_end: bar.is_end,
            }),
            workouts: workouts
                .map(|workout| PlanMonthWorkout {
                    kind: workout.kind.into(),
                    is_hard: workout.is_hard,
                    state: workout.state.into(),
                    has_mark: workout.has_mark,
                })
                .collect(),
            has_more: day.has_more,
            column: day.column.into(),
        }
    }
}
