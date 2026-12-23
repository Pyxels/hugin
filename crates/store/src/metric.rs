//! The daily numbers modules publish for each other: one value per day and key.

use jiff::civil::Date;
use rusqlite::Connection;

use crate::Migrations;

pub const MIGRATIONS: Migrations = Migrations {
    module: "metric",
    steps: &["CREATE TABLE daily_metric (
            day TEXT NOT NULL,
            key TEXT NOT NULL,
            value REAL NOT NULL,
            PRIMARY KEY (day, key)
        ) STRICT, WITHOUT ROWID"],
};

pub const STEPS: &str = "steps";
pub const FLOORS: &str = "floors";
/// Whole minutes, without naps, on the day of waking up.
pub const SLEEP_MINUTES: &str = "sleep_minutes";
/// Vigorous minutes count twice.
pub const INTENSITY_MINUTES: &str = "intensity_minutes";
pub const RESTING_HEART_RATE: &str = "resting_heart_rate";
/// The average of the night, in milliseconds.
pub const HRV: &str = "hrv";
/// The average of the day, 0 to 100.
pub const STRESS: &str = "stress";
/// The latest of the day, 0 to 100.
pub const BODY_BATTERY: &str = "body_battery";
pub const ACTIVE_KCAL: &str = "active_kcal";
pub const TOTAL_KCAL: &str = "total_kcal";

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
    let mut stmt = conn.prepare(
        "SELECT value FROM daily_metric WHERE key = ?1 AND day BETWEEN ?2 AND ?3 ORDER BY day",
    )?;
    let values = stmt.query_map((key, from, to), |row| row.get(0))?;
    values.collect()
}
