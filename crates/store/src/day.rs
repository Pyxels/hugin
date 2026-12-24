//! Which day a time counts for when the day is over only once one goes to bed.

use jiff::civil::{Date, DateTime};

/// The hour before which it is still the evening before.
pub const MORNING: i8 = 4;

/// The day whose evening `at` belongs to: until 4:00 the day before.
pub fn of_evening(at: DateTime) -> Date {
    if at.hour() < MORNING {
        at.date().yesterday().unwrap_or(at.date())
    } else {
        at.date()
    }
}
