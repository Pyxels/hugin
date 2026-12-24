//! The daily numbers modules publish for each other: one value per day and key.

use std::ops::Range;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};

use crate::Migrations;

/// `metric_complete` keeps for which days a key has all its values, up to but not including
/// `until_day`: a day in there without a value never gets one, unless the past is corrected.
/// A value in there can be partial, if the watch stopped uploading during that day.
/// Frozen steps of other modules write to these tables, so they may only gain columns that are
/// nullable or have a default.
pub const MIGRATIONS: Migrations = Migrations {
    module: "metric",
    steps: &[
        "CREATE TABLE daily_metric (
            day TEXT NOT NULL,
            key TEXT NOT NULL,
            value REAL NOT NULL,
            PRIMARY KEY (day, key)
        ) STRICT, WITHOUT ROWID",
        "CREATE TABLE metric_complete (
            key TEXT PRIMARY KEY,
            from_day TEXT NOT NULL,
            until_day TEXT NOT NULL
        ) STRICT, WITHOUT ROWID",
        "CREATE INDEX daily_metric_key ON daily_metric (key, day)",
    ],
};

pub const STEPS: &str = "steps";
pub const FLOORS: &str = "floors";
/// Whole minutes, without naps, on the day of waking up.
pub const SLEEP_MINUTES: &str = "sleep_minutes";
/// Of the night, 0 to 100.
pub const SLEEP_SCORE: &str = "sleep_score";
/// Vigorous minutes count twice.
pub const INTENSITY_MINUTES: &str = "intensity_minutes";
pub const RESTING_HEART_RATE: &str = "resting_heart_rate";
/// The average of the night, in milliseconds.
pub const HRV: &str = "hrv";
/// The ends of the range that is balanced for this person, on the day of the night.
pub const HRV_LOW: &str = "hrv_low";
pub const HRV_HIGH: &str = "hrv_high";
/// The average of the day, 0 to 100.
pub const STRESS: &str = "stress";
/// The latest of the day, 0 to 100.
pub const BODY_BATTERY: &str = "body_battery";
/// The highest of the day so far, 0 to 100.
pub const BODY_BATTERY_HIGHEST: &str = "body_battery_highest";
pub const ACTIVE_KCAL: &str = "active_kcal";
pub const TOTAL_KCAL: &str = "total_kcal";
/// Whole minutes of the longest workout that started on the day. [`workout`] has it per type.
pub const WORKOUT: &str = "workout";

/// What the workouts of a day of the plan burn beyond what the body does at rest, and their minutes,
/// also of those done already. Only of the current week, and then of all its days.
pub const PLANNED_KCAL: &str = "planned_kcal";
pub const PLANNED_MINUTES: &str = "planned_minutes";
/// The same of an average week of the four before, on the Monday after them.
pub const USUAL_KCAL: &str = "usual_kcal";
pub const USUAL_MINUTES: &str = "usual_minutes";

const WORKOUT_TYPE: &str = "workout:";

/// The key of one type of workout, as Garmin names it. [`WORKOUT`] says which days are complete.
pub fn workout(kind: &str) -> String {
    format!("{WORKOUT_TYPE}{kind}")
}

/// Publishes a day's value, or takes it back when there is none.
pub fn publish(
    conn: &Connection,
    day: Date,
    key: &str,
    value: Option<f64>,
) -> rusqlite::Result<()> {
    match value {
        Some(value) => conn.execute(
            "INSERT OR REPLACE INTO daily_metric (day, key, value) VALUES (?1, ?2, ?3)",
            (day, key, value),
        )?,
        None => conn.execute(
            "DELETE FROM daily_metric WHERE day = ?1 AND key = ?2",
            (day, key),
        )?,
    };
    Ok(())
}

/// The values of `key` from `from` up to and including `to`, without the days that have none.
pub fn values(conn: &Connection, key: &str, from: Date, to: Date) -> rusqlite::Result<Vec<f64>> {
    let days = days(conn, key, from, to)?;
    Ok(days.into_iter().map(|(_, value)| value).collect())
}

/// Like [`values`], each with its day.
pub fn days(
    conn: &Connection,
    key: &str,
    from: Date,
    to: Date,
) -> rusqlite::Result<Vec<(Date, f64)>> {
    let mut stmt = conn.prepare(
        "SELECT day, value FROM daily_metric WHERE key = ?1 AND day BETWEEN ?2 AND ?3 ORDER BY day",
    )?;
    let days = stmt.query_map((key, from, to), |row| Ok((row.get(0)?, row.get(1)?)))?;
    days.collect()
}

/// Publishes all workouts of a day, each with its type and whole minutes, in place of those before.
pub fn publish_workouts(
    conn: &Connection,
    day: Date,
    workouts: &[(Option<String>, i64)],
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM daily_metric WHERE day = ?1 AND (key = ?2 OR key GLOB ?3)",
        (day, WORKOUT, format!("{WORKOUT_TYPE}*")),
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO daily_metric (day, key, value) VALUES (?1, ?2, ?3)
         ON CONFLICT (day, key) DO UPDATE SET value = max(value, excluded.value)",
    )?;
    for (kind, minutes) in workouts {
        let typed = kind.as_deref().map(workout);
        for key in typed.as_deref().into_iter().chain([WORKOUT]) {
            stmt.execute((day, key, *minutes as f64))?;
        }
    }
    Ok(())
}

/// The types of the published workouts, those of the most days first.
pub fn workout_types(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT substr(key, length(?1) + 1) FROM daily_metric WHERE key GLOB ?1 || '*'
         GROUP BY key ORDER BY count(*) DESC, key",
    )?;
    let types = stmt.query_map([WORKOUT_TYPE], |row| row.get(0))?;
    types.collect()
}

/// Notes the days for which `key` has all its values.
pub fn set_complete(conn: &Connection, key: &str, days: Range<Date>) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO metric_complete (key, from_day, until_day) VALUES (?1, ?2, ?3)",
        (key, days.start, days.end),
    )?;
    Ok(())
}

/// The days for which `key` has all its values. None before its first ones came.
pub fn complete(conn: &Connection, key: &str) -> rusqlite::Result<Option<Range<Date>>> {
    conn.query_row(
        "SELECT from_day, until_day FROM metric_complete WHERE key = ?1",
        [key],
        |row| Ok(row.get(0)?..row.get(1)?),
    )
    .optional()
}
