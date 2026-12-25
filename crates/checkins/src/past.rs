//! What Health shows of the mornings: each day with its values, the ranges and the signal it had
//! then.

use std::collections::{HashMap, HashSet};

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::signal::{OF_NIGHT, Values};
use crate::{CardState, CheckInError, Level, Part, Reading, card};

#[derive(Debug, PartialEq)]
pub struct PastDay {
    pub day: Date,
    /// One of each measure. Empty without the night.
    pub readings: Vec<PastReading>,
    /// The signal, only once the morning is finished.
    pub level: Option<Level>,
    /// The names of the tags of its evening.
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PastReading {
    pub reading: Reading,
    /// The median of the 28 days before. None with fewer than 14 values.
    pub usual: Option<f64>,
}

/// The days that have a night.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nights {
    pub count: u32,
    pub first: Date,
    pub last: Date,
}

/// Every day from `from` to `to`.
pub fn past_days(store: &Store, from: Date, to: Date) -> Result<Vec<PastDay>, CheckInError> {
    let values = Values::load(store, from, to)?;
    let finished = store
        .conn()
        .prepare(
            "SELECT day FROM checkin
             WHERE part = ?1 AND finished AND deleted_at IS NULL AND day BETWEEN ?2 AND ?3",
        )?
        .query_map((Part::Morning.name(), from, to), |row| row.get(0))?
        .collect::<rusqlite::Result<HashSet<Date>>>()?;
    let mut tags = tags(store, from, to)?;
    let past = |day| {
        let signal = values.signal(day);
        let level = signal.as_ref().map(|signal| signal.level);
        let readings = signal.map(|signal| signal.readings).unwrap_or_default();
        PastDay {
            day,
            level: level.filter(|_| finished.contains(&day)),
            readings: readings
                .into_iter()
                .map(|reading| PastReading {
                    usual: values.median(reading.measure, day),
                    reading,
                })
                .collect(),
            tags: tags.remove(&day).unwrap_or_default(),
        }
    };
    let days = from.series(1.day()).take_while(|day| *day <= to);
    Ok(days.map(past).collect())
}

fn tags(store: &Store, from: Date, to: Date) -> Result<HashMap<Date, Vec<String>>, CheckInError> {
    let mut stmt = store.conn().prepare(
        "SELECT c.day, t.name FROM checkin c
         JOIN checkin_chosen_tag chosen ON chosen.checkin_id = c.id AND chosen.deleted_at IS NULL
         JOIN checkin_tag t ON t.id = chosen.tag_id
         WHERE c.part = ?1 AND c.deleted_at IS NULL AND c.day BETWEEN ?2 AND ?3 ORDER BY t.id",
    )?;
    let rows = stmt.query_map((Part::Evening.name(), from, to), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    let mut tags: HashMap<Date, Vec<String>> = HashMap::new();
    for row in rows {
        let (day, name) = row?;
        tags.entry(day).or_default().push(name);
    }
    Ok(tags)
}

/// None before the first one.
pub fn nights(store: &Store, today: Date) -> Result<Option<Nights>, CheckInError> {
    let [minutes, score, hrv] = OF_NIGHT;
    Ok(store.conn().query_row(
        "SELECT count(DISTINCT day), min(day), max(day) FROM daily_metric
         WHERE key IN (?1, ?2, ?3) AND value > 0 AND day <= ?4",
        (minutes, score, hrv, today),
        |row| {
            let (first, last): (Option<Date>, Option<Date>) = (row.get(1)?, row.get(2)?);
            let count = row.get(0)?;
            Ok(first
                .zip(last)
                .map(|(first, last)| Nights { count, first, last }))
        },
    )?)
}

/// Whether the morning check-in of `today` is on offer at the local time `at`, neither finished nor
/// dismissed: the signal shows only after that.
pub fn is_morning_open(
    store: &Store,
    today: Date,
    at: DateTime,
    has_key: bool,
) -> Result<bool, CheckInError> {
    let card = card(store, at, has_key)?;
    Ok(card.is_some_and(|card| {
        let is_open = matches!(card.state, CardState::NotBegun | CardState::Begun);
        is_open && card.due.part == Part::Morning && card.due.day == today
    }))
}

#[cfg(test)]
mod tests {
    use hugin_store::metric;

    use super::*;
    use crate::fixture::{ALCOHOL, TODAY, publish, rated, store};
    use crate::{Measure, day, delete, dismiss, finish, set_tag, signal};

    fn ago(days: i32) -> Date {
        TODAY.saturating_sub(days.days())
    }

    fn past(store: &Store, days_ago: i32) -> PastDay {
        let days = past_days(store, ago(20), TODAY).unwrap();
        days.into_iter().find(|d| d.day == ago(days_ago)).unwrap()
    }

    #[test]
    fn a_past_day_has_the_signal_and_the_ranges_it_had_then() {
        let store = store();
        for n in 0..=30 {
            let beats = if n > 10 { 50 } else { 60 };
            publish(&store, ago(n), metric::RESTING_HEART_RATE, beats);
            publish(&store, ago(n), metric::SLEEP_MINUTES, 400 + n as u32);
            publish(&store, ago(n), metric::HRV_LOW, 40 + n as u32);
            publish(&store, ago(n), metric::HRV, 52);
            rated(&store, ago(n), Part::Morning, 3);
            finish(&store, 1, ago(n), Part::Morning).unwrap();
        }
        for (days_ago, high, low, usual, level) in [
            // The usual beats are still 50.
            (10, 54, 50, 50.0, Level::Amber),
            (13, 54, 53, 50.0, Level::Amber),
            (11, 54, 51, 50.0, Level::Green),
            // It has 10 of 60 before it, and 18 of 50.
            (0, 54, 40, 50.0, Level::Amber),
        ] {
            let past = past(&store, days_ago);
            let of = |measure| {
                let mut readings = past.readings.iter();
                *readings.find(|r| r.reading.measure == measure).unwrap()
            };
            let beats = of(Measure::RestingHeartRate);
            assert_eq!(beats.reading.normal.unwrap().high, Some(high), "{days_ago}");
            assert_eq!(beats.usual, Some(usual), "{days_ago}");
            let hrv = of(Measure::Hrv).reading.normal.unwrap();
            assert_eq!(hrv.low, Some(low), "{days_ago}");
            assert_eq!(past.level, Some(level), "{days_ago}");

            let of_day = signal(&store, past.day).unwrap().unwrap();
            assert_eq!(past.level, Some(of_day.level));
            let readings = past.readings.iter().map(|r| r.reading);
            assert_eq!(readings.collect::<Vec<_>>(), of_day.readings);
            assert_eq!(day(&store, past.day).unwrap().signal, Some(of_day));
        }
    }

    #[test]
    fn a_usual_needs_14_values_of_the_28_days_before() {
        let store = store();
        let usual = |measure| {
            let past = past(&store, 0);
            let mut readings = past.readings.iter();
            let found = readings.find(|r| r.reading.measure == measure).unwrap();
            found.usual
        };
        publish(&store, TODAY, metric::SLEEP_MINUTES, 100);
        for n in 1..=13 {
            publish(&store, ago(n), metric::SLEEP_MINUTES, 400);
        }
        publish(&store, ago(14), metric::SLEEP_MINUTES, 0);
        publish(&store, ago(29), metric::SLEEP_MINUTES, 400);
        assert_eq!(usual(Measure::SleepMinutes), None);
        publish(&store, ago(28), metric::SLEEP_MINUTES, 500);
        assert_eq!(usual(Measure::SleepMinutes), Some(400.0));
        assert_eq!(usual(Measure::Hrv), None);
    }

    #[test]
    fn a_day_has_its_tags_and_no_signal_before_its_morning_is_finished() {
        let store = store();
        publish(&store, ago(1), metric::SLEEP_MINUTES, 300);
        rated(&store, ago(1), Part::Morning, 3);
        rated(&store, ago(1), Part::Evening, 3);
        set_tag(&store, uuid::Uuid::now_v7(), 1, ago(1), ALCOHOL, true).unwrap();
        let before = past(&store, 1);
        assert_eq!((before.level, before.tags), (None, vec!["Alcohol".into()]));
        assert_eq!(before.readings.len(), 5);
        finish(&store, 1, ago(1), Part::Morning).unwrap();
        assert_eq!(past(&store, 1).level, Some(Level::Amber));
        delete(&store, 2, ago(1), &[Part::Morning, Part::Evening]).unwrap();
        let deleted = past(&store, 1);
        assert_eq!((deleted.level, deleted.tags), (None, Vec::new()));

        // A finished morning without its night.
        rated(&store, TODAY, Part::Morning, 3);
        finish(&store, 1, TODAY, Part::Morning).unwrap();
        publish(&store, TODAY, metric::RESTING_HEART_RATE, 50);
        let today = past(&store, 0);
        assert_eq!((today.level, today.readings), (None, Vec::new()));
        let nights = nights(&store, TODAY).unwrap().unwrap();
        assert_eq!((nights.count, nights.last), (1, ago(1)));
    }

    #[test]
    fn a_morning_is_open_until_it_is_finished_dismissed_or_over() {
        let is_open = |store: &Store, today, hour| {
            is_morning_open(store, today, TODAY.at(hour, 0, 0, 0), true).unwrap()
        };
        let store = store();
        for (today, hour, expected) in [
            (TODAY, 8, true),
            (TODAY, 11, true),
            (TODAY, 12, false),
            (TODAY, 20, false),
            // Before 4:00 it may still be the day before.
            (ago(1), 2, false),
            (TODAY, 2, false),
        ] {
            assert_eq!(is_open(&store, today, hour), expected, "{hour}");
        }
        rated(&store, TODAY, Part::Morning, 3);
        assert!(is_open(&store, TODAY, 8), "begun");
        finish(&store, 1, TODAY, Part::Morning).unwrap();
        assert!(!is_open(&store, TODAY, 8), "awaits its night");
        delete(&store, 1, TODAY, &[Part::Morning]).unwrap();
        assert!(is_open(&store, TODAY, 8));
        dismiss(&store, TODAY, Part::Morning).unwrap();
        assert!(!is_open(&store, TODAY, 8));
    }
}
