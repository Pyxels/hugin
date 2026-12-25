//! The one rule for which day it is.

use jiff::civil::{Date, DateTime};

/// The hour at which a day begins: until then the evening before goes on.
pub const MORNING: i8 = 4;

/// The day it is at the local time `at`: until 4:00 still the one before.
pub fn of(at: DateTime) -> Date {
    if at.hour() < MORNING {
        at.date().yesterday().unwrap_or(at.date())
    } else {
        at.date()
    }
}

/// For food until spec 030 has reached it.
pub fn of_evening(at: DateTime) -> Date {
    of(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{Weekday, date};
    use jiff::tz::TimeZone;
    use jiff::{Timestamp, ToSpan};

    #[test]
    fn a_day_ends_at_four_also_that_of_a_week_a_month_and_a_year() {
        for (last, first) in [
            (date(2026, 12, 23), date(2026, 12, 24)),
            // Sunday and Monday.
            (date(2026, 12, 27), date(2026, 12, 28)),
            (date(2026, 11, 30), date(2026, 12, 1)),
            (date(2026, 12, 31), date(2027, 1, 1)),
            (date(2028, 2, 29), date(2028, 3, 1)),
        ] {
            assert_eq!(of(last.at(4, 0, 0, 0)), last);
            assert_eq!(of(last.at(23, 59, 59, 0)), last);
            assert_eq!(of(first.at(0, 0, 0, 0)), last);
            assert_eq!(of(first.at(1, 0, 0, 0)), last);
            assert_eq!(of(first.at(3, 59, 59, 999_999_999)), last);
            assert_eq!(of(first.at(4, 0, 0, 0)), first);
        }
        let monday = date(2026, 12, 28);
        assert_eq!(of(monday.at(3, 59, 0, 0)).weekday(), Weekday::Sunday);
    }

    #[test]
    fn a_change_of_the_clock_moves_no_day() {
        let germany = TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        let begins = |day: Date| germany.to_timestamp(day.at(4, 0, 0, 0)).unwrap();
        for (sunday, hours) in [(date(2026, 3, 29), 23), (date(2026, 10, 25), 25)] {
            let (saturday, monday) = (sunday.yesterday().unwrap(), sunday.tomorrow().unwrap());
            let minutes = |from: Date, to: Date| {
                let times = begins(from).series(1.minute());
                let times = times.take_while(move |at| *at < begins(to));
                times.map(|at| of(germany.to_datetime(at)))
            };
            // Although 2:00 to 3:00 comes twice or never.
            assert_eq!(minutes(saturday, sunday).count(), hours * 60, "{sunday}");
            assert!(minutes(saturday, sunday).all(|day| day == saturday));
            assert!(minutes(sunday, monday).all(|day| day == sunday));
        }
    }

    #[test]
    fn a_new_time_zone_goes_by_its_own_clock() {
        // 23:30 in Germany.
        let at: Timestamp = "2026-12-24T22:30:00Z".parse().unwrap();
        for (offset, day) in [(1, 24), (5, 24), (6, 25), (-8, 24)] {
            let there = jiff::tz::offset(offset).to_datetime(at);
            assert_eq!(of(there), date(2026, 12, day), "{offset}");
        }
    }
}
