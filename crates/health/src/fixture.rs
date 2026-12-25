//! What the tests of this crate share.

use jiff::civil::{Date, date};

use crate::history::{before, days};
use crate::{Day, History, Known, Measure, Night, Range, Reading};

pub const TODAY: Date = date(2027, 3, 4);

pub fn ago(days: i32) -> Date {
    before(TODAY, days)
}

pub fn hrv(value: f64) -> Reading {
    Reading {
        value: Some(value),
        normal: Some(Range {
            low: Some(52.0),
            high: Some(68.0),
        }),
        usual: Some(60.0),
    }
}

/// With a normal range from `low` on.
pub fn from(low: f64, value: f64) -> Reading {
    Reading {
        value: Some(value),
        normal: Some(Range {
            low: Some(low),
            high: None,
        }),
        usual: None,
    }
}

/// The watch has sent all of `today`.
pub fn known(today: Date) -> Known {
    Known {
        today,
        has_key: true,
        is_check_in_open: false,
        watch_until: Some(today.at(12, 0, 0, 0)),
        has_fetched_nights: true,
        nights: 100,
        first_night: Some(before(today, 1000)),
        last_night: Some(today),
    }
}

pub fn empty_days(from: Date, to: Date) -> Vec<Day> {
    let empty = |day| Day {
        day,
        readings: Default::default(),
        growth: None,
        level: None,
        tags: Vec::new(),
        effort: None,
    };
    days(from, to).map(empty).collect()
}

/// The readings of some days ago, on days from the oldest of them to today.
pub fn only(measure: Measure, readings: Vec<(i32, Reading)>) -> History {
    let oldest = readings.iter().map(|(days, _)| *days).max().unwrap_or(0);
    let mut days = empty_days(ago(oldest), TODAY);
    for (days_ago, reading) in &readings {
        let day = days.iter_mut().find(|d| d.day == ago(*days_ago)).unwrap();
        day.readings[measure as usize] = *reading;
    }
    let known = Known {
        first_night: Some(ago(oldest)),
        ..known(TODAY)
    };
    History::new(known, days, Vec::new())
}

/// In bed from an hour of the evening or the night to one of the morning, with 8 hours needed.
pub fn night(day: Date, from: i8, to: i8, asleep: i64) -> Night {
    let evening = if from >= 12 { before(day, 1) } else { day };
    Night {
        day,
        times: Some((evening.at(from, 0, 0, 0), day.at(to, 0, 0, 0))),
        asleep,
        nap: None,
        deep: None,
        light: None,
        rem: None,
        awake: None,
        score: None,
        needed: Some(480),
    }
}
