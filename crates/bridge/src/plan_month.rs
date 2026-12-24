//! The plan as a month calendar, and picking the days of a key date in one.

use hugin_training as training;
use jiff::civil::Date;

use crate::plan::PlanDate;
use crate::plan_column::PlanColumn;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct PlanMonthDay {
    /// Those the day belongs to.
    pub dates: Vec<PlanDate>,
    /// On the scale of the month.
    pub column: PlanColumn,
}

/// The first and the last day of a key date while they are picked one after the other.
#[derive(uniffi::Record)]
pub struct PlanPickedDays {
    pub first: Date,
    pub last: Date,
    /// Whether the next tap is the last day.
    pub awaits_last: bool,
}

/// How many days `day` is away, less than 0 once it is over. Reads no data, as below.
#[uniffi::export]
pub fn plan_days_ahead(day: Date, today: Date) -> i32 {
    training::days_ahead(day, today)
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
    /// The days of the month of `day`, whether the plan has them or not.
    pub fn plan_month(&self, day: Date, today: Date) -> Result<Vec<PlanMonthDay>, BridgeError> {
        let store = self.adapted(today)?;
        let days = training::month(&store, day, today)?.into_iter();
        Ok(days
            .map(|day| PlanMonthDay {
                dates: day.dates.into_iter().map(Into::into).collect(),
                column: day.column.into(),
            })
            .collect())
    }

    /// Whether the list of all weeks shows as a calendar.
    pub fn plan_shows_calendar(&self) -> Result<bool, BridgeError> {
        Ok(training::shows_calendar(&self.store())?)
    }

    pub fn set_plan_shows_calendar(&self, shows: bool) -> Result<(), BridgeError> {
        Ok(training::set_shows_calendar(&self.store(), shows)?)
    }
}
