//! Garmin Connect: the Personal API client, the sync and the imported health data.

use hugin_store::Migrations;

mod client;
mod failure;
mod key;
mod paging;
mod plan;
mod record;
mod state;
mod sync;
mod tables;

pub use client::{Client, Token};
pub use failure::{Failure, GarminError};
pub use key::{KeyHint, Validity, key_hint};
pub use plan::Trigger;
pub use state::{Import, KeyState, Status, status};
pub use sync::{PAUSE, Synced, check_key, import_step, key_stored, sync};
pub use tables::holding;

/// Each record is stored whole in `raw`, next to the values Hugin uses. Local times are the wall
/// clock where they were recorded. `garmin_kind` holds how far each kind of data is: `synced_day`
/// is the day of its last sync, `reached` the oldest day imported, and `stuck` keeps the import
/// off a kind that failed until its next sync succeeds.
/// The key and the token are never stored: an export holds the whole database.
pub const MIGRATIONS: Migrations = Migrations {
    module: "garmin",
    steps: &["CREATE TABLE garmin_day (
            day TEXT PRIMARY KEY,
            steps INTEGER,
            steps_goal INTEGER,
            floors INTEGER,
            resting_heart_rate INTEGER,
            stress INTEGER,
            body_battery INTEGER,
            active_kcal INTEGER,
            total_kcal INTEGER,
            moderate_minutes INTEGER,
            vigorous_minutes INTEGER,
            raw TEXT NOT NULL
        ) STRICT;
        CREATE TABLE garmin_sleep (
            day TEXT PRIMARY KEY,
            started_local TEXT,
            ended_local TEXT,
            asleep_seconds INTEGER,
            nap_seconds INTEGER,
            deep_seconds INTEGER,
            light_seconds INTEGER,
            rem_seconds INTEGER,
            awake_seconds INTEGER,
            score INTEGER,
            need_minutes INTEGER,
            raw TEXT NOT NULL
        ) STRICT;
        CREATE TABLE garmin_hrv (
            day TEXT PRIMARY KEY,
            last_night INTEGER,
            raw TEXT NOT NULL
        ) STRICT;
        CREATE TABLE garmin_activity (
            id INTEGER PRIMARY KEY,
            day TEXT,
            started_local TEXT,
            type TEXT,
            name TEXT,
            seconds REAL,
            metres REAL,
            kcal REAL,
            raw TEXT NOT NULL
        ) STRICT;
        CREATE INDEX garmin_activity_day ON garmin_activity (day);
        CREATE TABLE garmin_kind (
            kind TEXT PRIMARY KEY,
            synced_day TEXT NOT NULL,
            reached TEXT NOT NULL,
            stuck INTEGER NOT NULL DEFAULT 0
        ) STRICT;
        CREATE TABLE garmin_sync (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            synced_at INTEGER,
            unanswered_at INTEGER,
            failure TEXT,
            wait_until INTEGER,
            key_rejected INTEGER NOT NULL DEFAULT 0
        ) STRICT;
        INSERT INTO garmin_sync (id) VALUES (1)"],
};

#[cfg(test)]
mod tests;
