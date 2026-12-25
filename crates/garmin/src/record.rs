//! Garmin's records. Every field may be missing or odd: it is then None, and the record stays.
//! Times come as strings or as milliseconds, local ones as wall clock written as UTC.

use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, tz::TimeZone};
use serde_json::Value;

use crate::Failure;

/// The records of an answer. No body and null mean no data.
pub(crate) fn records(body: &str, key: &str) -> Result<Vec<Value>, Failure> {
    match content(body, key) {
        Some(Value::Null) => Ok(Vec::new()),
        _ => list(body, key),
    }
}

/// Like [`records`], but only a list counts: what an empty one leaves out may be deleted.
pub(crate) fn list(body: &str, key: &str) -> Result<Vec<Value>, Failure> {
    match content(body, key) {
        Some(Value::Array(records)) => Ok(records),
        _ => Err(Failure::NotAnswering),
    }
}

/// What an answer holds, bare or under `key`.
fn content(body: &str, key: &str) -> Option<Value> {
    if body.trim().is_empty() {
        return Some(Value::Null);
    }
    match serde_json::from_str(body).ok()? {
        Value::Object(mut map) => map.remove(key),
        other => Some(other),
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Day {
    pub day: Date,
    pub steps: Option<i64>,
    pub steps_goal: Option<i64>,
    pub floors: Option<i64>,
    pub resting_heart_rate: Option<i64>,
    pub stress: Option<i64>,
    pub body_battery: Option<i64>,
    pub body_battery_highest: Option<i64>,
    pub active_kcal: Option<i64>,
    pub total_kcal: Option<i64>,
    pub moderate_minutes: Option<i64>,
    pub vigorous_minutes: Option<i64>,
}

impl Day {
    /// None without a day to file it under.
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self {
            day: day(
                v,
                &["/calendarDate", "/wellnessChronology/startTimestampLocal"],
            )?,
            steps: whole(v, "/movement/steps/value"),
            steps_goal: whole(v, "/movement/steps/goal"),
            floors: whole(v, "/movement/floorsAscended/value"),
            resting_heart_rate: whole(v, "/heartRate/restingValue"),
            stress: whole(v, "/stress/avgLevel"),
            body_battery: whole(v, "/bodyBattery/latestValue"),
            body_battery_highest: whole(v, "/bodyBattery/maxValue"),
            active_kcal: whole(v, "/calories/burnedActive"),
            total_kcal: whole(v, "/calories/burnedTotal"),
            moderate_minutes: whole(v, "/intensityMinutes/moderate"),
            vigorous_minutes: whole(v, "/intensityMinutes/vigorous"),
        })
    }

    /// Vigorous minutes count twice, as Garmin does.
    pub fn intensity_minutes(&self) -> Option<i64> {
        match (self.moderate_minutes, self.vigorous_minutes) {
            (None, None) => None,
            (moderate, vigorous) => Some(moderate.unwrap_or(0) + 2 * vigorous.unwrap_or(0)),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Sleep {
    /// The day of waking up.
    pub day: Date,
    pub started_local: Option<DateTime>,
    pub ended_local: Option<DateTime>,
    /// Without naps.
    pub asleep_seconds: Option<i64>,
    pub nap_seconds: Option<i64>,
    pub deep_seconds: Option<i64>,
    pub light_seconds: Option<i64>,
    pub rem_seconds: Option<i64>,
    pub awake_seconds: Option<i64>,
    pub score: Option<i64>,
    pub need_minutes: Option<i64>,
}

impl Sleep {
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self {
            day: day(v, &["/calendarDate", "/sleepEndTimestampLocal"])?,
            started_local: time(v, "/sleepStartTimestampLocal"),
            ended_local: time(v, "/sleepEndTimestampLocal"),
            asleep_seconds: whole(v, "/sleepTimeSeconds"),
            nap_seconds: whole(v, "/napTimeSeconds"),
            deep_seconds: whole(v, "/deepSleepSeconds"),
            light_seconds: whole(v, "/lightSleepSeconds"),
            rem_seconds: whole(v, "/remSleepSeconds"),
            awake_seconds: whole(v, "/awakeSleepSeconds"),
            score: whole(v, "/sleepScores/overall/value"),
            need_minutes: whole(v, "/sleepNeed/actual"),
        })
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Hrv {
    pub day: Date,
    pub last_night: Option<i64>,
    pub balanced_low: Option<i64>,
    pub balanced_high: Option<i64>,
}

impl Hrv {
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self {
            day: day(v, &["/calendarDate"])?,
            last_night: whole(v, "/lastNightAvg"),
            balanced_low: whole(v, "/baseline/balancedLow"),
            balanced_high: whole(v, "/baseline/balancedUpper"),
        })
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Activity {
    pub id: i64,
    /// The day it started on.
    pub day: Option<Date>,
    pub started_local: Option<DateTime>,
    pub kind: Option<String>,
    pub name: Option<String>,
    pub seconds: Option<f64>,
    pub moving_seconds: Option<f64>,
    pub metres: Option<f64>,
    pub climb: Option<f64>,
    pub kcal: Option<f64>,
    pub load: Option<f64>,
    /// The seconds in each heart rate zone, from 1 to 5.
    pub zones: [Option<f64>; 5],
}

impl Activity {
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self {
            id: activity_id(v)?,
            day: day(v, &["/startTimeLocal", "/startTimeGMT", "/beginTimestamp"]),
            started_local: time(v, "/startTimeLocal"),
            kind: text(v, "/activityType/typeKey"),
            name: text(v, "/activityName"),
            seconds: number(v, "/duration"),
            moving_seconds: number(v, "/movingDuration"),
            metres: number(v, "/distance"),
            climb: number(v, "/elevationGain"),
            kcal: number(v, "/calories"),
            load: number(v, "/activityTrainingLoad"),
            zones: [1, 2, 3, 4, 5].map(|zone| number(v, &format!("/hrTimeInZone_{zone}"))),
        })
    }
}

pub(crate) fn activity_id(v: &Value) -> Option<i64> {
    match v.get("activityId")? {
        Value::String(s) => s.trim().parse().ok(),
        id => id.as_i64(),
    }
}

fn text(v: &Value, path: &str) -> Option<String> {
    v.pointer(path)?.as_str().map(str::to_owned)
}

/// Nothing Hugin reads can be negative: Garmin uses that for "not measurable".
fn number(v: &Value, path: &str) -> Option<f64> {
    let n = match v.pointer(path)? {
        Value::String(s) => s.trim().parse().ok(),
        n => n.as_f64(),
    }?;
    (n.is_finite() && n >= 0.0).then_some(n)
}

pub(crate) fn whole(v: &Value, path: &str) -> Option<i64> {
    number(v, path).map(|n| n.round() as i64)
}

pub(crate) fn time(v: &Value, path: &str) -> Option<DateTime> {
    let from_ms = |ms| {
        let at = Timestamp::from_millisecond(ms).ok()?;
        Some(TimeZone::UTC.to_datetime(at))
    };
    match v.pointer(path)? {
        Value::String(s) => match s.trim().parse() {
            Ok(ms) => from_ms(ms),
            Err(_) => s.trim().trim_end_matches('Z').parse().ok(),
        },
        ms => from_ms(ms.as_f64()? as i64),
    }
}

/// The day of the first of the fields that has one.
fn day(v: &Value, paths: &[&str]) -> Option<Date> {
    paths
        .iter()
        .find_map(|path| time(v, path))
        .map(DateTime::date)
}
