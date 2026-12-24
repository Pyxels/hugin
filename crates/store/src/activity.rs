//! The activities `garmin` publishes for other modules, each with what they need of it.

use jiff::civil::{Date, DateTime};
use rusqlite::{Connection, Row};

use crate::Migrations;

/// Frozen steps of other modules write to this table too, so it may only gain columns that are
/// nullable or have a default.
pub const MIGRATIONS: Migrations = Migrations {
    module: "activity",
    steps: &["CREATE TABLE activity (
            id INTEGER PRIMARY KEY,
            day TEXT NOT NULL,
            started_local TEXT,
            type TEXT,
            seconds REAL,
            moving_seconds REAL,
            metres REAL,
            climb REAL,
            kcal REAL,
            load REAL,
            zone_1 REAL,
            zone_2 REAL,
            zone_3 REAL,
            zone_4 REAL,
            zone_5 REAL
        ) STRICT;
        CREATE INDEX activity_day ON activity (day)"],
};

/// The key in [`crate::metric::complete`] of the days whose activities are all there, because the
/// watch had uploaded them to their end.
pub const COMPLETE: &str = "activity";

/// Whatever Garmin left out is None.
#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    /// Garmin's, the same after every sync.
    pub id: i64,
    /// The day it started on.
    pub day: Date,
    /// The wall clock where it was recorded.
    pub started: Option<DateTime>,
    /// As Garmin names it, such as `trail_running`.
    pub kind: Option<String>,
    pub seconds: Option<f64>,
    /// Without the time standing still.
    pub moving_seconds: Option<f64>,
    pub metres: Option<f64>,
    /// In metres.
    pub climb: Option<f64>,
    /// With the share the body burns at rest.
    pub kcal: Option<f64>,
    /// Garmin's training load.
    pub load: Option<f64>,
    /// The seconds in each heart rate zone, from 1 to 5.
    pub zones: [Option<f64>; 5],
}

/// Publishes an activity, in place of what was published of it before.
pub fn publish(conn: &Connection, a: &Activity) -> rusqlite::Result<()> {
    let [zone_1, zone_2, zone_3, zone_4, zone_5] = a.zones;
    conn.execute(
        "INSERT OR REPLACE INTO activity (id, day, started_local, type, seconds, moving_seconds,
             metres, climb, kcal, load, zone_1, zone_2, zone_3, zone_4, zone_5)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        (
            a.id,
            a.day,
            a.started,
            &a.kind,
            a.seconds,
            a.moving_seconds,
            a.metres,
            a.climb,
            a.kcal,
            a.load,
            zone_1,
            zone_2,
            zone_3,
            zone_4,
            zone_5,
        ),
    )?;
    Ok(())
}

/// Takes back the activity `id`, if it was published.
pub fn withdraw(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM activity WHERE id = ?1", [id])?;
    Ok(())
}

/// All of them in the order they were started, those of a day without a time first.
pub fn all(conn: &Connection) -> rusqlite::Result<Vec<Activity>> {
    let activity = |row: &Row<'_>| {
        Ok(Activity {
            id: row.get(0)?,
            day: row.get(1)?,
            started: row.get(2)?,
            kind: row.get(3)?,
            seconds: row.get(4)?,
            moving_seconds: row.get(5)?,
            metres: row.get(6)?,
            climb: row.get(7)?,
            kcal: row.get(8)?,
            load: row.get(9)?,
            zones: [
                row.get(10)?,
                row.get(11)?,
                row.get(12)?,
                row.get(13)?,
                row.get(14)?,
            ],
        })
    };
    conn.prepare(
        "SELECT id, day, started_local, type, seconds, moving_seconds, metres, climb, kcal, load,
             zone_1, zone_2, zone_3, zone_4, zone_5
         FROM activity ORDER BY day, started_local, id",
    )?
    .query_map((), activity)?
    .collect()
}
