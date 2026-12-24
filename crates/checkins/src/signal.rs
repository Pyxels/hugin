//! The signal of a morning: how many of last night's values are out of their normal range.

use hugin_store::{Store, metric};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::CheckInError;

const SLEEP_MINUTES: u32 = 6 * 60;
const SLEEP_SCORE: u32 = 60;
const BODY_BATTERY: u32 = 50;
/// How far above its median a resting heart rate is out of range.
const BEATS_ABOVE: f64 = 5.0;
const MEDIAN_DAYS: i32 = 28;
/// The fewest days with a value a median is taken of.
const MEDIAN_NEEDS: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Green,
    /// One flag.
    Amber,
    /// Two or more.
    Red,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Measure {
    SleepMinutes,
    SleepScore,
    /// In milliseconds.
    Hrv,
    RestingHeartRate,
    /// The highest of the day.
    BodyBattery,
}

/// The normal range, both ends included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Normal {
    pub low: Option<u32>,
    pub high: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub measure: Measure,
    /// None when it is missing.
    pub value: Option<u32>,
    /// None while it is not known.
    pub normal: Option<Normal>,
    pub flagged: bool,
}

#[derive(Debug, PartialEq)]
pub struct Signal {
    pub level: Level,
    /// One of each measure.
    pub readings: Vec<Reading>,
}

/// Whether the night before `day` is here: its sleep or its HRV. The other values may be of an
/// upload before the night was over.
pub(crate) fn has_night(store: &Store, day: Date) -> Result<bool, CheckInError> {
    for key in [metric::SLEEP_MINUTES, metric::SLEEP_SCORE, metric::HRV] {
        if value(store, key, day)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The signal of `day` from its own values only. None without its night.
pub fn signal(store: &Store, day: Date) -> Result<Option<Signal>, CheckInError> {
    if !has_night(store, day)? {
        return Ok(None);
    }
    let value = |key| value(store, key, day);
    let from = |low| Normal {
        low: Some(low),
        high: None,
    };
    let hrv_high = value(metric::HRV_HIGH)?;
    let hrv = value(metric::HRV_LOW)?.map(|low| Normal {
        low: Some(low),
        high: hrv_high,
    });
    let readings = [
        (
            Measure::SleepMinutes,
            metric::SLEEP_MINUTES,
            Some(from(SLEEP_MINUTES)),
        ),
        (
            Measure::SleepScore,
            metric::SLEEP_SCORE,
            Some(from(SLEEP_SCORE)),
        ),
        (Measure::Hrv, metric::HRV, hrv),
        (
            Measure::RestingHeartRate,
            metric::RESTING_HEART_RATE,
            normal_heart_rate(store, day)?,
        ),
        (
            Measure::BodyBattery,
            metric::BODY_BATTERY_HIGHEST,
            Some(from(BODY_BATTERY)),
        ),
    ];
    let readings = readings
        .into_iter()
        .map(|(measure, key, normal)| Ok(Reading::new(measure, value(key)?, normal)))
        .collect::<Result<Vec<_>, CheckInError>>()?;
    Ok(Some(Signal {
        level: level(&readings),
        readings,
    }))
}

impl Reading {
    /// Whether a flagged value is above its normal range, not below it.
    pub fn is_high(&self) -> bool {
        self.flagged && self.measure == Measure::RestingHeartRate
    }

    fn new(measure: Measure, value: Option<u32>, normal: Option<Normal>) -> Self {
        let flagged = value.zip(normal).is_some_and(|(value, normal)| {
            if measure == Measure::RestingHeartRate {
                normal.high.is_some_and(|high| value > high)
            } else {
                // A high HRV is no flag.
                normal.low.is_some_and(|low| value < low)
            }
        });
        Self {
            measure,
            value,
            normal,
            flagged,
        }
    }
}

/// Short and poor sleep are one flag together.
fn level(readings: &[Reading]) -> Level {
    let flagged = |measure| readings.iter().any(|r| r.measure == measure && r.flagged);
    let flags = [
        flagged(Measure::SleepMinutes) || flagged(Measure::SleepScore),
        flagged(Measure::Hrv),
        flagged(Measure::RestingHeartRate),
        flagged(Measure::BodyBattery),
    ];
    match flags.iter().filter(|flag| **flag).count() {
        0 => Level::Green,
        1 => Level::Amber,
        _ => Level::Red,
    }
}

/// Below 5 beats above the median of the 28 days before `day`. None with fewer than 14 values.
fn normal_heart_rate(store: &Store, day: Date) -> Result<Option<Normal>, CheckInError> {
    let first = day.saturating_sub(MEDIAN_DAYS.days());
    let last = day.saturating_sub(1.day());
    let mut before = metric::values(store.conn(), metric::RESTING_HEART_RATE, first, last)?;
    before.retain(|beats| *beats > 0.0);
    if before.len() < MEDIAN_NEEDS {
        return Ok(None);
    }
    before.sort_by(f64::total_cmp);
    let median = (before[(before.len() - 1) / 2] + before[before.len() / 2]) / 2.0;
    Ok(Some(Normal {
        low: None,
        high: Some((median + BEATS_ABOVE).ceil() as u32 - 1),
    }))
}

/// Garmin's 0 of any of these means not measured.
fn value(store: &Store, key: &str, day: Date) -> Result<Option<u32>, CheckInError> {
    let values = metric::values(store.conn(), key, day, day)?;
    let value = values.first().map(|value| value.round() as u32);
    Ok(value.filter(|value| *value > 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, publish, store};

    /// A normal night after 14 days with a resting heart rate of 50.
    fn normal() -> Store {
        let store = store();
        for (key, value) in [
            (metric::SLEEP_MINUTES, 360),
            (metric::SLEEP_SCORE, 60),
            (metric::HRV, 45),
            (metric::HRV_LOW, 45),
            (metric::HRV_HIGH, 60),
            (metric::RESTING_HEART_RATE, 54),
            (metric::BODY_BATTERY_HIGHEST, 50),
        ] {
            publish(&store, TODAY, key, value);
        }
        for n in 1..=14 {
            heart_rate(&store, n, 50);
        }
        store
    }

    fn heart_rate(store: &Store, days_ago: i32, beats: u32) {
        let day = TODAY.saturating_sub(days_ago.days());
        publish(store, day, metric::RESTING_HEART_RATE, beats);
    }

    fn drop_value(store: &Store, key: &str) {
        metric::publish(store.conn(), TODAY, key, None).unwrap();
    }

    fn read(store: &Store) -> Signal {
        signal(store, TODAY).unwrap().unwrap()
    }

    fn reading(store: &Store, measure: Measure) -> Reading {
        let readings = read(store).readings;
        *readings.iter().find(|r| r.measure == measure).unwrap()
    }

    #[test]
    fn each_flag_begins_just_past_its_limit() {
        assert_eq!(read(&normal()).level, Level::Green);
        for (key, value, measure) in [
            (metric::SLEEP_MINUTES, 359, Measure::SleepMinutes),
            (metric::SLEEP_SCORE, 59, Measure::SleepScore),
            (metric::HRV, 44, Measure::Hrv),
            (metric::RESTING_HEART_RATE, 55, Measure::RestingHeartRate),
            (metric::BODY_BATTERY_HIGHEST, 49, Measure::BodyBattery),
        ] {
            let store = normal();
            publish(&store, TODAY, key, value);
            let signal = read(&store);
            assert_eq!(signal.level, Level::Amber, "{key}");
            let flagged = signal.readings.iter().filter(|r| r.flagged);
            assert_eq!(flagged.map(|r| r.measure).collect::<Vec<_>>(), [measure]);
        }
        let store = normal();
        publish(&store, TODAY, metric::HRV, 90);
        assert_eq!(read(&store).level, Level::Green, "a high HRV");
    }

    #[test]
    fn two_flags_are_red_but_sleep_counts_once() {
        let store = normal();
        publish(&store, TODAY, metric::SLEEP_MINUTES, 300);
        publish(&store, TODAY, metric::SLEEP_SCORE, 40);
        assert_eq!(read(&store).level, Level::Amber);
        publish(&store, TODAY, metric::HRV, 30);
        assert_eq!(read(&store).level, Level::Red);
        publish(&store, TODAY, metric::BODY_BATTERY_HIGHEST, 20);
        assert_eq!(read(&store).level, Level::Red);
    }

    #[test]
    fn a_missing_value_is_named_and_raises_no_flag() {
        let store = normal();
        for key in [
            metric::SLEEP_MINUTES,
            metric::SLEEP_SCORE,
            metric::HRV_LOW,
            metric::RESTING_HEART_RATE,
            metric::BODY_BATTERY_HIGHEST,
        ] {
            drop_value(&store, key);
        }
        publish(&store, TODAY, metric::RESTING_HEART_RATE, 0);
        let signal = read(&store);
        assert_eq!(signal.level, Level::Green);
        let missing = signal.readings.iter().filter(|r| r.value.is_none());
        assert_eq!(missing.count(), 4);
        let hrv = reading(&store, Measure::Hrv);
        assert_eq!((hrv.value, hrv.normal), (Some(45), None));
    }

    #[test]
    fn there_is_no_signal_without_last_night() {
        let store = normal();
        // An upload before going to bed has the other values of today, and yesterday has a night.
        for key in [metric::SLEEP_MINUTES, metric::SLEEP_SCORE, metric::HRV] {
            publish(&store, TODAY.yesterday().unwrap(), key, 300);
            drop_value(&store, key);
        }
        assert_eq!(signal(&store, TODAY).unwrap(), None);
        // A day with only a nap has no minutes of sleep.
        publish(&store, TODAY, metric::SLEEP_MINUTES, 0);
        assert_eq!(signal(&store, TODAY).unwrap(), None);
        publish(&store, TODAY, metric::HRV, 45);
        assert!(signal(&store, TODAY).unwrap().is_some());
    }

    #[test]
    fn the_median_is_of_the_28_days_before_and_needs_14() {
        let high = |store: &Store| {
            let normal = reading(store, Measure::RestingHeartRate).normal;
            normal.and_then(|normal| normal.high)
        };
        let store = normal();
        assert_eq!(high(&store), Some(54));
        heart_rate(&store, 14, 0);
        assert_eq!(high(&store), None, "13 days");
        assert!(!reading(&store, Measure::RestingHeartRate).flagged);
        heart_rate(&store, 29, 50);
        assert_eq!(high(&store), None, "too long ago");
        heart_rate(&store, 28, 50);
        assert_eq!(high(&store), Some(54));

        // 7 days of 50 and 7 of 51 or more: the median is 50.5, so 56 is the first that is too high.
        for n in 1..=7 {
            heart_rate(&store, n, 50 + n as u32);
        }
        assert_eq!(high(&store), Some(55));
        for (beats, flagged) in [(55, false), (56, true)] {
            heart_rate(&store, 0, beats);
            let reading = reading(&store, Measure::RestingHeartRate);
            assert_eq!((reading.flagged, reading.is_high()), (flagged, flagged));
        }
    }
}
