//! What the screens show: the last nights, the daily numbers and the activities. A value Garmin
//! left out stays None, and one from before today comes with its day.

use hugin_store::Store;
use jiff::civil::{Date, DateTime};
use jiff::{Span, ToSpan};
use rusqlite::{OptionalExtension, Row};

use crate::GarminError;
use crate::plan::{Kind, next_import};
use crate::record::whole;
use crate::state::{progress, reached};
use crate::tables::oldest_data;

/// How far back a value is still shown, with today.
const DAYS: i32 = 7;
/// Up to how many days before a day its active calories are compared with.
const AVERAGE_DAYS: i32 = 30;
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

/// A bar of the week.
#[derive(Debug, PartialEq)]
pub struct WeekNight {
    pub day: Date,
    pub asleep: Option<Length>,
    /// The sleep Garmin says was needed.
    pub needed: Option<Length>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length {
    pub minutes: i64,
    /// Of the longest in the week.
    pub share: f64,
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

/// The other daily numbers of Health.
#[derive(Debug, PartialEq)]
pub struct MoreNumbers {
    pub hrv: Trend,
    /// Out of 100.
    pub stress: Option<Latest>,
    /// Against their average of the 30 days before, without those the watch was not worn on.
    pub active_kcal: Option<Latest>,
}

#[derive(Debug, PartialEq)]
pub struct Activity {
    pub id: i64,
    pub day: Option<Date>,
    pub sport: Sport,
    /// Garmin's type in words, such as "Trail running".
    pub name: Option<String>,
    pub minutes: Option<i64>,
    /// None for one without a distance.
    pub metres: Option<f64>,
    pub kcal: Option<i64>,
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

/// Whether every activity was fetched, so that an empty list means that there is none.
pub fn has_fetched_activities(store: &Store, today: Date) -> Result<bool, GarminError> {
    let mut reached = reached(&progress(store.conn())?);
    reached.retain(|(kind, _)| *kind == Kind::Activities);
    let oldest = oldest_data(store.conn())?;
    Ok(!reached.is_empty() && next_import(&reached, oldest, today).is_none())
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

/// The latest Body Battery of `today`.
pub fn body_battery(store: &Store, today: Date) -> Result<Option<i64>, GarminError> {
    let of_today = daily(store, "garmin_day", "body_battery", today, 1)?;
    Ok(of_today.into_iter().find_map(|(_, value)| value))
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

/// The last seven days, each with its night if there was one.
pub fn week(store: &Store, today: Date) -> Result<Vec<WeekNight>, GarminError> {
    let asleep = daily(store, "garmin_sleep", "asleep_seconds / 60", today, DAYS)?;
    let needed = daily(store, "garmin_sleep", "need_minutes", today, DAYS)?;
    let longest = asleep.iter().chain(&needed).filter_map(|(_, m)| *m).max();
    let length = |minutes: Option<i64>| {
        Some(Length {
            minutes: minutes.filter(|m| *m > 0)?,
            share: minutes? as f64 / longest? as f64,
        })
    };
    let nights = asleep.into_iter().zip(needed);
    Ok(nights
        .map(|((day, asleep), (_, needed))| WeekNight {
            day,
            asleep: length(asleep),
            needed: length(needed),
        })
        .collect())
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

pub fn more_numbers(store: &Store, today: Date) -> Result<MoreNumbers, GarminError> {
    let active = daily(
        store,
        "garmin_day",
        "active_kcal",
        today,
        DAYS + AVERAGE_DAYS,
    )?;
    let average = |day| {
        let from = first_day(day, AVERAGE_DAYS + 1);
        let before = active.iter().filter(|(d, _)| (from..day).contains(d));
        let known: Vec<i64> = before
            .filter_map(|(_, kcal)| kcal.filter(|k| *k > 0))
            .collect();
        let sum: i64 = known.iter().sum();
        (!known.is_empty()).then(|| (sum as f64 / known.len() as f64).round() as i64)
    };
    Ok(MoreNumbers {
        hrv: trend(&daily(
            store,
            "garmin_hrv",
            "nullif(last_night, 0)",
            today,
            DAYS,
        )?),
        stress: latest(&daily(store, "garmin_day", "stress", today, DAYS)?, |_| {
            Some(100)
        }),
        active_kcal: latest(&active[AVERAGE_DAYS as usize..], average),
    })
}

/// Newest first, at most `limit` of them.
pub fn activities(store: &Store, limit: Option<u32>) -> Result<Vec<Activity>, GarminError> {
    let mut stmt = store.conn().prepare(
        "SELECT id, day, type, seconds, metres, kcal FROM garmin_activity
         ORDER BY day DESC, started_local DESC, id DESC LIMIT ?1",
    )?;
    let limit = limit.map_or(-1, i64::from);
    let activities = stmt.query_map([limit], activity)?;
    Ok(activities.collect::<rusqlite::Result<_>>()?)
}

fn activity(row: &Row<'_>) -> rusqlite::Result<Activity> {
    let kind: String = row.get::<_, Option<String>>(2)?.unwrap_or_default();
    Ok(Activity {
        id: row.get(0)?,
        day: row.get(1)?,
        sport: Sport::of(&kind),
        name: in_words(&kind),
        minutes: row.get::<_, Option<f64>>(3)?.map(|s| s.round() as i64 / 60),
        metres: row.get::<_, Option<f64>>(4)?.filter(|m| *m > 0.0),
        kcal: row.get::<_, Option<f64>>(5)?.map(|k| k.round() as i64),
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
