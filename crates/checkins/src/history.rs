//! Past check-ins: a month, and one day in full.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::{CheckIn, CheckInError, Part, Signal, check_in, signal};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonthDay {
    pub day: Date,
    /// How the day was, 1 to 5.
    pub rating: Option<u8>,
    /// Whether it has any check-in, such as only a morning.
    pub has_check_in: bool,
}

#[derive(Debug, PartialEq)]
pub struct Day {
    pub morning: Option<CheckIn>,
    pub evening: Option<CheckIn>,
    /// Only once the morning is finished. None without the night.
    pub signal: Option<Signal>,
}

/// Every day of the month `day` is in.
pub fn month(store: &Store, day: Date) -> Result<Vec<MonthDay>, CheckInError> {
    let mut stmt = store.conn().prepare(
        "SELECT day, max(iif(part = ?1, nullif(rating, 0), NULL)) FROM checkin
         WHERE day BETWEEN ?2 AND ?3 AND deleted_at IS NULL GROUP BY day",
    )?;
    let (first, last) = (day.first_of_month(), day.last_of_month());
    let rated = stmt.query_map((Part::Evening.name(), first, last), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    let rated = rated.collect::<rusqlite::Result<Vec<(Date, Option<u8>)>>>()?;
    let days = first.series(1.day()).take_while(|day| *day <= last);
    Ok(days
        .map(|day| {
            let found = rated.iter().find(|(rated, _)| *rated == day);
            MonthDay {
                day,
                rating: found.and_then(|(_, rating)| *rating),
                has_check_in: found.is_some(),
            }
        })
        .collect())
}

pub fn day(store: &Store, day: Date) -> Result<Day, CheckInError> {
    let morning = check_in(store, day, Part::Morning)?;
    let finished = morning.as_ref().is_some_and(|morning| morning.finished);
    Ok(Day {
        signal: if finished { signal(store, day)? } else { None },
        evening: check_in(store, day, Part::Evening)?,
        morning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, publish, rated, store};
    use crate::{delete, finish};
    use hugin_store::metric;
    use jiff::civil::date;

    #[test]
    fn a_month_has_every_day_with_how_it_was() {
        let store = store();
        let (first, last) = (date(2026, 11, 1), date(2026, 11, 30));
        rated(&store, first, Part::Evening, 2);
        rated(&store, first, Part::Morning, 5);
        rated(&store, last, Part::Morning, 4);
        rated(&store, date(2026, 11, 9), Part::Evening, 1);
        delete(&store, 1, date(2026, 11, 9), &[Part::Evening]).unwrap();
        rated(&store, date(2026, 10, 31), Part::Evening, 3);

        let month = month(&store, date(2026, 11, 15)).unwrap();
        assert_eq!(month.len(), 30);
        let shown = |day: MonthDay| (day.day, day.rating, day.has_check_in);
        assert_eq!(shown(month[0]), (first, Some(2), true));
        assert_eq!(shown(month[29]), (last, None, true));
        assert_eq!(month.iter().filter(|day| day.has_check_in).count(), 2);
    }

    #[test]
    fn a_day_shows_no_signal_before_its_morning_is_finished() {
        let store = store();
        publish(&store, TODAY, metric::SLEEP_MINUTES, 450);
        rated(&store, TODAY, Part::Morning, 3);
        assert_eq!(day(&store, TODAY).unwrap().signal, None);
        finish(&store, 1, TODAY, Part::Morning).unwrap();
        assert!(day(&store, TODAY).unwrap().signal.is_some());
    }
}
