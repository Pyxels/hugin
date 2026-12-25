//! What the screens show: the last nights and the daily numbers. A value Garmin left out stays
//! None, and one from before today comes with its day.

use hugin_store::Store;
use jiff::civil::{Date, DateTime};
use jiff::{Span, ToSpan};
use rusqlite::OptionalExtension;

use crate::GarminError;
use crate::plan::Kind;
use crate::record::whole;
use crate::state::{progress, sent_until};

/// How far back a value is still shown, with today.
const DAYS: i32 = 7;
/// The least a trend's scale spans, so that a beat more or less looks like one.
const TREND_SPAN: f64 = 6.0;

#[derive(Debug, PartialEq)]
pub struct Night {
    /// The day of waking up.
    pub day: Date,
    /// The start and end on the local clock.
    pub times: Option<(DateTime, DateTime)>,
    /// Without naps.
    pub minutes: i64,
    /// Of naps on that day.
    pub nap_minutes: Option<i64>,
    pub deep_minutes: Option<i64>,
    pub light_minutes: Option<i64>,
    pub rem_minutes: Option<i64>,
    pub awake_minutes: Option<i64>,
    pub score: Option<i64>,
    /// The sleep Garmin says was needed.
    pub needed_minutes: Option<i64>,
}

/// The latest value of the last seven days.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Latest {
    pub day: Date,
    pub value: i64,
    /// What it is measured against, None when that is not known.
    pub whole: Option<i64>,
    /// Of the whole, at most 1.
    pub share: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct Trend {
    pub latest: Option<Latest>,
    /// One for each of the last seven days.
    pub values: Vec<Option<i64>>,
    pub low: f64,
    pub high: f64,
}

/// The daily numbers of Today.
#[derive(Debug, PartialEq)]
pub struct Numbers {
    /// Against the goal of their day.
    pub steps: Option<Latest>,
    pub resting_heart_rate: Trend,
    /// Out of 100.
    pub body_battery: Option<Latest>,
}

/// The kinds of activity that have an icon of their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sport {
    Run,
    Walk,
    Ride,
    Swim,
    Strength,
    Other,
}

/// Whether anything was ever imported.
pub fn has_data(store: &Store) -> Result<bool, GarminError> {
    Ok(store.conn().query_row(
        "SELECT EXISTS (SELECT 1 FROM garmin_day) OR EXISTS (SELECT 1 FROM garmin_sleep)
             OR EXISTS (SELECT 1 FROM garmin_hrv) OR EXISTS (SELECT 1 FROM garmin_activity)",
        (),
        |row| row.get(0),
    )?)
}

/// Whether the nights up to today were fetched, so that a missing one means that there is none.
pub fn has_fetched_sleep(store: &Store, today: Date) -> Result<bool, GarminError> {
    let progress = progress(store.conn())?;
    Ok(progress
        .iter()
        .any(|p| p.kind == Kind::Sleep && p.synced_day >= today))
}

/// The latest night of the last seven days.
pub fn last_night(store: &Store, today: Date) -> Result<Option<Night>, GarminError> {
    Ok(nights(store, first_day(today, DAYS), today)?.pop())
}

/// The nights from `from` to `to`, without the days that have none.
pub fn nights(store: &Store, from: Date, to: Date) -> Result<Vec<Night>, GarminError> {
    let mut stmt = store.conn().prepare(
        "SELECT day, started_local, ended_local, asleep_seconds, nap_seconds, deep_seconds,
             light_seconds, rem_seconds, awake_seconds, score, need_minutes
         FROM garmin_sleep WHERE asleep_seconds > 0 AND day BETWEEN ?1 AND ?2 ORDER BY day",
    )?;
    let nights = stmt.query_map((from, to), |row| {
        let started: Option<DateTime> = row.get(1)?;
        let ended: Option<DateTime> = row.get(2)?;
        let minutes =
            |index| Ok::<_, rusqlite::Error>(row.get::<_, Option<i64>>(index)?.map(|s| s / 60));
        Ok(Night {
            day: row.get(0)?,
            times: started.zip(ended),
            minutes: row.get::<_, i64>(3)? / 60,
            nap_minutes: minutes(4)?.filter(|m| *m > 0),
            deep_minutes: minutes(5)?,
            light_minutes: minutes(6)?,
            rem_minutes: minutes(7)?,
            awake_minutes: minutes(8)?,
            score: row.get(9)?,
            needed_minutes: row.get::<_, Option<i64>>(10)?.filter(|m| *m > 0),
        })
    })?;
    Ok(nights.collect::<rusqlite::Result<_>>()?)
}

/// The latest Body Battery of `today`, and until when the watch has sent that day.
pub fn body_battery(
    store: &Store,
    today: Date,
) -> Result<Option<(i64, Option<DateTime>)>, GarminError> {
    let found = store.conn().query_row(
        "SELECT body_battery, raw FROM garmin_day WHERE day = ?1 AND body_battery IS NOT NULL",
        [today],
        |row| Ok((row.get(0)?, row.get::<_, String>(1)?)),
    );
    let found = found.optional()?;
    Ok(found.map(|(value, raw)| (value, sent_until(&raw))))
}

/// The average and the highest heart rate of an activity, where Garmin says so.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Beats {
    pub average: Option<i64>,
    pub highest: Option<i64>,
}

pub fn beats(store: &Store, activity: i64) -> Result<Beats, GarminError> {
    let raw: Option<String> = store
        .conn()
        .query_row(
            "SELECT raw FROM garmin_activity WHERE id = ?1",
            [activity],
            |row| row.get(0),
        )
        .optional()?;
    let record = raw.and_then(|raw| serde_json::from_str(&raw).ok());
    let beats = record.map(|record| Beats {
        average: whole(&record, "/averageHR").filter(|beats| *beats > 0),
        highest: whole(&record, "/maxHR").filter(|beats| *beats > 0),
    });
    Ok(beats.unwrap_or_default())
}

pub fn numbers(store: &Store, today: Date) -> Result<Numbers, GarminError> {
    let week = |value| daily(store, "garmin_day", value, today, DAYS);
    let goals = week("steps_goal")?;
    let goal = |day| goals.iter().find(|(d, _)| *d == day)?.1;
    Ok(Numbers {
        steps: latest(&week("steps")?, goal),
        resting_heart_rate: trend(&week("nullif(resting_heart_rate, 0)")?),
        body_battery: latest(&week("body_battery")?, |_| Some(100)),
    })
}

impl Sport {
    /// Garmin has many types of each, such as `trail_running` and `virtual_ride`.
    pub fn of(kind: &str) -> Self {
        let is = |parts: &[&str]| parts.iter().any(|part| kind.contains(part));
        if is(&["run"]) {
            Self::Run
        } else if is(&["walk", "hik"]) {
            Self::Walk
        } else if is(&["cycling", "biking", "bike", "ride", "bmx"]) {
            Self::Ride
        } else if is(&["swim"]) {
            Self::Swim
        } else if is(&["strength"]) {
            Self::Strength
        } else {
            Self::Other
        }
    }
}

/// A type of activity such as `trail_running` as "Trail running".
pub fn in_words(kind: &str) -> Option<String> {
    let words = kind.trim_end_matches("_v2").replace('_', " ");
    if words == "hiit" {
        return Some(words.to_uppercase());
    }
    let first = words.chars().next()?;
    Some(first.to_uppercase().chain(words.chars().skip(1)).collect())
}

/// The first of `days` days that end with `last`.
fn first_day(last: Date, days: i32) -> Date {
    last.saturating_sub(Span::new().days(days - 1))
}

/// A value for each of the last `days` days, None where there is none.
fn daily(
    store: &Store,
    table: &str,
    value: &str,
    today: Date,
    days: i32,
) -> Result<Vec<(Date, Option<i64>)>, GarminError> {
    let from = first_day(today, days);
    let mut stmt = store.conn().prepare(&format!(
        "SELECT day, {value} FROM {table} WHERE day BETWEEN ?1 AND ?2"
    ))?;
    let stored = stmt.query_map((from, today), |row| Ok((row.get(0)?, row.get(1)?)))?;
    let stored = stored.collect::<rusqlite::Result<Vec<(Date, Option<i64>)>>>()?;
    let value = |day| stored.iter().find(|(d, _)| *d == day)?.1;
    Ok(from
        .series(1.day())
        .take_while(|day| *day <= today)
        .map(|day| (day, value(day)))
        .collect())
}

/// The last value there is, as a share of the `whole` of its day.
fn latest(values: &[(Date, Option<i64>)], whole: impl Fn(Date) -> Option<i64>) -> Option<Latest> {
    let (day, value) = values
        .iter()
        .rev()
        .find_map(|(day, v)| Some((*day, (*v)?)))?;
    let whole = whole(day).filter(|whole| *whole > 0);
    Some(Latest {
        day,
        value,
        whole,
        share: whole.map(|whole| (value as f64 / whole as f64).min(1.0)),
    })
}

fn trend(values: &[(Date, Option<i64>)]) -> Trend {
    let known = || values.iter().filter_map(|(_, value)| *value);
    let low = known().min().unwrap_or_default() as f64;
    let high = known().max().unwrap_or_default() as f64;
    let room = (TREND_SPAN - (high - low)).max(0.0) / 2.0;
    Trend {
        latest: latest(values, |_| None),
        values: values.iter().map(|(_, value)| *value).collect(),
        low: low - room,
        high: high + room,
    }
}
