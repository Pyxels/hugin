//! What the pages of Health share: the mornings as `health` takes them from the other modules, and
//! the records of a value.

use hugin_checkins as checkins;
use hugin_garmin::{self as garmin, GarminError};
use hugin_health as health;
use hugin_store::Store;
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::BridgeError;

/// In the order of the rows.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum HealthMeasure {
    /// The last 7 days as a factor of the usual week, to two decimals.
    Load,
    /// In milliseconds.
    Hrv,
    RestingHeartRate,
    /// Minutes without naps.
    Sleep,
    SleepScore,
    /// The highest of the day.
    BodyBattery,
}

#[derive(uniffi::Enum)]
pub enum HealthSide {
    Low,
    High,
}

/// Both ends belong to it. One is left out for "6 h or more" and "up to 56".
#[derive(uniffi::Record)]
pub struct HealthRange {
    pub low: Option<f64>,
    pub high: Option<f64>,
}

/// A value of a day against the range it had then. The usual and the normal are None while they are
/// not known.
#[derive(uniffi::Record)]
pub struct HealthJudged {
    pub measure: HealthMeasure,
    pub day: Date,
    pub value: Option<f64>,
    pub normal: Option<HealthRange>,
    pub gauge: Option<HealthGauge>,
    pub usual: Option<f64>,
    /// How much more than usual, less below 0.
    pub off: Option<f64>,
    /// None while it is inside, and before the check-in.
    pub streak: Option<HealthStreak>,
}

/// "Low for 3 days".
#[derive(uniffi::Record)]
pub struct HealthStreak {
    pub side: HealthSide,
    pub days: u32,
    pub first: Date,
}

/// A short bar with the normal range and the value on it, from 0 to 1.
#[derive(uniffi::Record)]
pub struct HealthGauge {
    pub from: f64,
    pub to: f64,
    /// None without a value.
    pub at: Option<f64>,
}

/// What a chart spans. An open end of a range goes to its edge.
#[derive(uniffi::Record)]
pub struct HealthScale {
    pub low: f64,
    pub high: f64,
}

#[derive(uniffi::Record)]
pub struct HealthPoint {
    pub day: Date,
    pub value: Option<f64>,
    pub normal: Option<HealthRange>,
    pub outside: Option<HealthSide>,
    /// Why there is no night. None for the load.
    pub gap: Option<HealthGap>,
    /// For sleep over time.
    pub short: Option<HealthShort>,
}

/// Why a day has no night.
#[derive(uniffi::Enum)]
pub enum HealthGap {
    /// The watch has not sent it.
    NotHereYet,
    NotWorn,
}

/// How much less than the sleep needed, below 0 for more.
#[derive(uniffi::Record)]
pub struct HealthShort {
    pub minutes: i64,
    /// Of the longest bar beside it, below 0 as well.
    pub share: f64,
}

#[derive(uniffi::Record)]
pub struct HealthSleepNeeded {
    /// Below 0 it was more than needed.
    pub minutes: i64,
    /// "6 of 7 nights".
    pub nights: u32,
    pub of: u32,
    /// "5 nights so far": there are none before these.
    pub is_beginning: bool,
    /// "with the nap".
    pub has_nap: bool,
    pub bars: Vec<HealthNeedBar>,
}

#[derive(uniffi::Record)]
pub struct HealthNeedBar {
    pub day: Date,
    /// None without the night or its need.
    pub short: Option<HealthShort>,
    pub gap: Option<HealthGap>,
}

#[derive(uniffi::Record)]
pub struct HealthOutside {
    pub measure: HealthMeasure,
    pub side: HealthSide,
}

/// The time a page of Health is drawn at.
#[derive(Clone, Copy, uniffi::Record)]
pub struct HealthMoment {
    pub today: Date,
    /// The local time.
    pub now: DateTime,
    pub has_garmin_key: bool,
}

pub(crate) fn known(store: &Store, moment: HealthMoment) -> Result<health::Known, BridgeError> {
    let HealthMoment {
        today,
        now,
        has_garmin_key: has_key,
    } = moment;
    let nights = checkins::nights(store, today)?;
    Ok(health::Known {
        today,
        has_key,
        is_check_in_open: checkins::is_morning_open(store, today, now, has_key)?,
        watch_until: garmin::watch_data_until(store.conn()).map_err(GarminError::from)?,
        has_fetched_nights: garmin::has_fetched_sleep(store, today)?,
        nights: nights.map_or(0, |nights| nights.count),
        first_night: nights.map(|nights| nights.first),
        last_night: nights.map(|nights| nights.last),
    })
}

/// The days from `from` to `to`.
pub(crate) fn history(
    store: &Store,
    past: &training::Past,
    known: health::Known,
    from: Date,
    to: Date,
) -> Result<health::History, BridgeError> {
    let loads = past.loads(from, to).into_iter();
    let efforts = past.efforts(from, to).into_iter();
    let mornings = checkins::past_days(store, from, to)?.into_iter();
    let days = mornings.zip(loads.zip(efforts));
    let days = days.map(|(morning, ((_, load), (_, effort)))| day(morning, load, effort));
    // The nights are compared with those of the four weeks before.
    let nights = garmin::nights(store, from.saturating_sub(28.days()), to)?;
    let nights = nights.into_iter().map(night).collect();
    Ok(health::History::new(known, days.collect(), nights))
}

fn day(
    morning: checkins::PastDay,
    load: Option<training::Load>,
    effort: Option<training::Effort>,
) -> health::Day {
    let reading = |measure| {
        let measure = match measure {
            health::Measure::Load => return load.map(load_reading).unwrap_or_default(),
            health::Measure::Hrv => checkins::Measure::Hrv,
            health::Measure::RestingHeartRate => checkins::Measure::RestingHeartRate,
            health::Measure::Sleep => checkins::Measure::SleepMinutes,
            health::Measure::SleepScore => checkins::Measure::SleepScore,
            health::Measure::BodyBattery => checkins::Measure::BodyBattery,
        };
        let mut readings = morning.readings.iter();
        let found = readings.find(|past| past.reading.measure == measure);
        found
            .map(|past| health::Reading {
                value: past.reading.value.map(f64::from),
                normal: past.reading.normal.map(|normal| health::Range {
                    low: normal.low.map(f64::from),
                    high: normal.high.map(f64::from),
                }),
                usual: past.usual,
            })
            .unwrap_or_default()
    };
    health::Day {
        day: morning.day,
        readings: health::Measure::ALL.map(reading),
        growth: load.map(|load| growth(load.growth)),
        level: morning.level.map(level),
        tags: morning.tags,
        effort: effort.map(effort_of),
    }
}

fn load_reading(load: training::Load) -> health::Reading {
    health::Reading {
        value: Some(load.ratio),
        normal: Some(health::Range {
            low: None,
            high: Some(training::STEADY_UP_TO),
        }),
        usual: None,
    }
}

fn night(night: garmin::Night) -> health::Night {
    health::Night {
        day: night.day,
        times: night.times,
        asleep: night.minutes,
        nap: night.nap_minutes,
        deep: night.deep_minutes,
        light: night.light_minutes,
        rem: night.rem_minutes,
        awake: night.awake_minutes,
        score: night.score,
        needed: night.needed_minutes,
    }
}

fn growth(growth: training::Growth) -> health::Growth {
    match growth {
        training::Growth::Steady => health::Growth::Steady,
        training::Growth::Rising => health::Growth::Rising,
        training::Growth::TooFast => health::Growth::TooFast,
    }
}

fn effort_of(effort: training::Effort) -> health::Effort {
    match effort {
        training::Effort::Rest => health::Effort::Rest,
        training::Effort::Easy => health::Effort::Easy,
        training::Effort::Hard => health::Effort::Hard,
        training::Effort::Long => health::Effort::Long,
    }
}

fn level(level: checkins::Level) -> health::Level {
    match level {
        checkins::Level::Green => health::Level::Green,
        checkins::Level::Amber => health::Level::Amber,
        checkins::Level::Red => health::Level::Red,
    }
}

same_variants!(health::Measure => HealthMeasure:
    Load Hrv RestingHeartRate Sleep SleepScore BodyBattery);
same_variants!(HealthMeasure => health::Measure:
    Load Hrv RestingHeartRate Sleep SleepScore BodyBattery);
same_variants!(health::Side => HealthSide: Low High);
same_variants!(health::Gap => HealthGap: NotHereYet NotWorn);

impl From<health::Range> for HealthRange {
    fn from(range: health::Range) -> Self {
        Self {
            low: range.low,
            high: range.high,
        }
    }
}

impl From<health::Judged> for HealthJudged {
    fn from(judged: health::Judged) -> Self {
        Self {
            measure: judged.measure.into(),
            day: judged.day,
            value: judged.value,
            normal: judged.normal.map(Into::into),
            gauge: judged.gauge.map(Into::into),
            usual: judged.usual,
            off: judged.off,
            streak: judged.streak.map(|streak| HealthStreak {
                side: streak.side.into(),
                days: streak.days,
                first: streak.first,
            }),
        }
    }
}

impl From<health::Gauge> for HealthGauge {
    fn from(gauge: health::Gauge) -> Self {
        Self {
            from: gauge.from,
            to: gauge.to,
            at: gauge.at,
        }
    }
}

impl From<health::Scale> for HealthScale {
    fn from(scale: health::Scale) -> Self {
        Self {
            low: scale.low,
            high: scale.high,
        }
    }
}

impl From<health::Point> for HealthPoint {
    fn from(point: health::Point) -> Self {
        Self {
            day: point.day,
            value: point.value,
            normal: point.normal.map(Into::into),
            outside: point.outside.map(Into::into),
            gap: point.gap.map(Into::into),
            short: point.short.map(Into::into),
        }
    }
}

impl From<health::Short> for HealthShort {
    fn from(short: health::Short) -> Self {
        Self {
            minutes: short.minutes,
            share: short.share,
        }
    }
}

impl From<health::SleepNeeded> for HealthSleepNeeded {
    fn from(needed: health::SleepNeeded) -> Self {
        let bars = needed.bars.into_iter();
        Self {
            minutes: needed.minutes,
            nights: needed.nights,
            of: needed.of,
            is_beginning: needed.is_beginning,
            has_nap: needed.has_nap,
            bars: bars
                .map(|bar| HealthNeedBar {
                    day: bar.day,
                    short: bar.short.map(Into::into),
                    gap: bar.gap.map(Into::into),
                })
                .collect(),
        }
    }
}

impl From<(health::Measure, health::Side)> for HealthOutside {
    fn from((measure, side): (health::Measure, health::Side)) -> Self {
        Self {
            measure: measure.into(),
            side: side.into(),
        }
    }
}
