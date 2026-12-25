//! Which day it is, for every screen.

use hugin_store::day;
use jiff::civil::{Date, DateTime};

/// The day it is at a local time: until 4:00 still the one before.
#[uniffi::export]
pub fn day_at(at: DateTime) -> Date {
    day::of(at)
}
