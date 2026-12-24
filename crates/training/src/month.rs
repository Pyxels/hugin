//! The plan as a month calendar, and picking the days of a key date in one.

use hugin_store::{Store, StoreError, setting};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::TrainingError;
use crate::actual::Actual;
use crate::column::{Column, columns, scale};
use crate::plan::{KeyDate, Plan};

/// Whether the list of all weeks shows as a calendar.
const SHOWS_CALENDAR: &str = "plan_shows_calendar";

/// A day of a month.
#[derive(Debug, PartialEq)]
pub struct MonthDay {
    /// Those the day belongs to.
    pub dates: Vec<KeyDate>,
    /// On the scale of the month.
    pub column: Column,
}

/// The first and the last day of a key date while they are picked one after the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickedDays {
    pub first: Date,
    pub last: Date,
    /// Whether the next tap is the last day.
    pub awaits_last: bool,
}

impl PickedDays {
    /// The first tap makes it a single day, and the next one its last. One before the first day
    /// starts anew.
    pub fn tap(self, day: Date) -> Self {
        let ends = self.awaits_last && day >= self.first;
        Self {
            first: if ends { self.first } else { day },
            last: day,
            awaits_last: !ends,
        }
    }
}

/// The days of the month of `day`, whether the plan has them or not.
pub fn month(store: &Store, day: Date, today: Date) -> Result<Vec<MonthDay>, TrainingError> {
    let plan = Plan::adapted(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&plan.workouts);
    let days = day.first_of_month().series(1.day());
    let days = days.take_while(|other| *other <= day.last_of_month());
    let mut columns = columns(&plan, &actual, &completing, days, today);
    scale(&mut columns.iter_mut().collect::<Vec<_>>());
    let day = |column: Column| {
        let dates = plan.dates.iter();
        MonthDay {
            dates: dates
                .filter(|d| d.draft.covers(column.day))
                .cloned()
                .collect(),
            column,
        }
    };
    Ok(columns.into_iter().map(day).collect())
}

pub fn shows_calendar(store: &Store) -> Result<bool, StoreError> {
    let shows = setting::read(store.conn(), SHOWS_CALENDAR, |shows| shows.parse().ok())?;
    Ok(shows.unwrap_or(false))
}

pub fn set_shows_calendar(store: &Store, shows: bool) -> Result<(), StoreError> {
    setting::write(store.conn(), SHOWS_CALENDAR, &shows.to_string())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn days_are_picked_first_and_then_last() {
        let day = |day| date(2026, 12, day);
        let picked = |first, last, awaits_last| PickedDays {
            first: day(first),
            last: day(last),
            awaits_last,
        };
        let tapped = |days: &[i8]| {
            // What was there is replaced.
            let start = picked(20, 25, false);
            days.iter().fold(start, |days, tap| days.tap(day(*tap)))
        };
        assert_eq!(tapped(&[22]), picked(22, 22, true));
        assert_eq!(tapped(&[22, 24]), picked(22, 24, false));
        assert_eq!(tapped(&[22, 22]), picked(22, 22, false));
        // Before the first day, and after both.
        assert_eq!(tapped(&[22, 10]), picked(10, 10, true));
        assert_eq!(tapped(&[22, 10, 12]), picked(10, 12, false));
        assert_eq!(tapped(&[22, 24, 26]), picked(26, 26, true));
    }

    #[test]
    fn the_calendar_is_remembered() {
        let store = Store::open_in_memory(&[setting::MIGRATIONS]).unwrap();
        assert!(!shows_calendar(&store).unwrap());
        set_shows_calendar(&store, true).unwrap();
        assert!(shows_calendar(&store).unwrap());
    }
}
