//! Garmin Connect: the Personal API client, the sync and the imported health data.

use hugin_store::Migrations;

mod client;
mod failure;
mod interval;
mod key;
mod paging;
mod plan;
mod record;
mod state;
mod sync;
mod tables;
mod view;

pub use client::{Client, Token};
pub use failure::{Failure, GarminError};
pub use interval::{DEFAULT_INTERVAL, INTERVALS, interval, set_interval};
pub use key::{KeyHint, Validity, key_hint};
pub use plan::Trigger;
pub use state::{Import, KeyState, Status, old_watch_data, status, watch_data_until};
pub use sync::{PAUSE, Synced, check_key, import_step, key_stored, sync};
pub use tables::holding;
pub use view::{
    Activity, Beats, Latest, Length, MoreNumbers, Night, Numbers, Sport, Trend, WeekNight,
    activities, beats, body_battery, has_data, has_fetched_activities, has_fetched_sleep, in_words,
    last_night, more_numbers, nights, numbers, week,
};

/// Each record is stored whole in `raw`, next to the values Hugin uses. Local times are the wall
/// clock where they were recorded. `garmin_kind` holds how far each kind of data is: `synced_day`
/// is the day of its last sync, `reached` the oldest day imported, and `stuck` keeps the import
/// off a kind that failed until its next sync succeeds.
/// The key and the token are never stored: an export holds the whole database.
pub const MIGRATIONS: Migrations = Migrations {
    module: "garmin",
    steps: &[
        "CREATE TABLE garmin_day (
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
        INSERT INTO garmin_sync (id) VALUES (1)",
        // Publishes what was imported before: the workouts, and which days are complete.
        "INSERT INTO daily_metric (day, key, value)
            SELECT day, 'workout', CAST(round(max(coalesce(seconds, 0))) AS INTEGER) / 60
            FROM garmin_activity WHERE day IS NOT NULL GROUP BY day
            UNION ALL
            SELECT day, 'workout:' || type,
                CAST(round(max(coalesce(seconds, 0))) AS INTEGER) / 60
            FROM garmin_activity WHERE day IS NOT NULL AND type IS NOT NULL GROUP BY day, type;
        INSERT INTO metric_complete (key, from_day, until_day)
            SELECT key, reached, iif(
                EXISTS (SELECT 1 FROM garmin_day WHERE day >= date(synced_day, '-1 day')
                    AND json_extract(raw, '$.wellnessChronology.endTimestampLocal') >= synced_day),
                synced_day, date(synced_day, '-1 day'))
            FROM garmin_kind JOIN (
                SELECT 'daily' AS of_kind, 'steps' AS key
                UNION ALL SELECT 'daily', 'floors'
                UNION ALL SELECT 'daily', 'resting_heart_rate'
                UNION ALL SELECT 'daily', 'stress'
                UNION ALL SELECT 'daily', 'body_battery'
                UNION ALL SELECT 'daily', 'active_kcal'
                UNION ALL SELECT 'daily', 'total_kcal'
                UNION ALL SELECT 'daily', 'intensity_minutes'
                UNION ALL SELECT 'sleep', 'sleep_minutes'
                UNION ALL SELECT 'hrv', 'hrv'
                UNION ALL SELECT 'activities', 'workout'
            ) ON of_kind = kind",
        // Publishes the values of a morning's signal from what was imported before.
        "INSERT INTO daily_metric (day, key, value)
            SELECT day, 'sleep_score', score FROM garmin_sleep WHERE score IS NOT NULL
            UNION ALL
            SELECT day, key, round(CAST(value AS REAL)) FROM (
                SELECT day, 'body_battery_highest' AS key,
                    json_extract(raw, '$.bodyBattery.maxValue') AS value FROM garmin_day
                UNION ALL SELECT day, 'hrv_low',
                    json_extract(raw, '$.baseline.balancedLow') FROM garmin_hrv
                UNION ALL SELECT day, 'hrv_high',
                    json_extract(raw, '$.baseline.balancedUpper') FROM garmin_hrv
            ) WHERE trim(value) GLOB '[0-9]*';
        INSERT INTO metric_complete (key, from_day, until_day)
            SELECT new_key, from_day, until_day FROM metric_complete JOIN (
                SELECT 'body_battery' AS of_key, 'body_battery_highest' AS new_key
                UNION ALL SELECT 'sleep_minutes', 'sleep_score'
                UNION ALL SELECT 'hrv', 'hrv_low'
                UNION ALL SELECT 'hrv', 'hrv_high'
            ) ON of_key = key",
        // Null until the next sync.
        "ALTER TABLE garmin_sync ADD COLUMN daily_synced_at INTEGER",
        // Publishes the activities that were imported before.
        "INSERT OR REPLACE INTO activity (id, day, started_local, type, seconds, metres, kcal,
                moving_seconds, climb, load, zone_1, zone_2, zone_3, zone_4, zone_5)
            SELECT id, day, started_local, type, seconds, metres, kcal,
                iif(trim(moving_seconds) GLOB '[0-9]*', CAST(moving_seconds AS REAL), NULL),
                iif(trim(climb) GLOB '[0-9]*', CAST(climb AS REAL), NULL),
                iif(trim(load) GLOB '[0-9]*', CAST(load AS REAL), NULL),
                iif(trim(zone_1) GLOB '[0-9]*', CAST(zone_1 AS REAL), NULL),
                iif(trim(zone_2) GLOB '[0-9]*', CAST(zone_2 AS REAL), NULL),
                iif(trim(zone_3) GLOB '[0-9]*', CAST(zone_3 AS REAL), NULL),
                iif(trim(zone_4) GLOB '[0-9]*', CAST(zone_4 AS REAL), NULL),
                iif(trim(zone_5) GLOB '[0-9]*', CAST(zone_5 AS REAL), NULL)
            FROM (
                SELECT id, day, started_local, type, seconds, metres, kcal,
                    json_extract(raw, '$.movingDuration') AS moving_seconds,
                    json_extract(raw, '$.elevationGain') AS climb,
                    json_extract(raw, '$.activityTrainingLoad') AS load,
                    json_extract(raw, '$.hrTimeInZone_1') AS zone_1,
                    json_extract(raw, '$.hrTimeInZone_2') AS zone_2,
                    json_extract(raw, '$.hrTimeInZone_3') AS zone_3,
                    json_extract(raw, '$.hrTimeInZone_4') AS zone_4,
                    json_extract(raw, '$.hrTimeInZone_5') AS zone_5
                FROM garmin_activity WHERE day IS NOT NULL
            );
        INSERT OR REPLACE INTO metric_complete (key, from_day, until_day)
            SELECT 'activity', reached, min(synced_day, uploaded) FROM garmin_kind, (
                SELECT date(json_extract(raw, '$.wellnessChronology.endTimestampLocal')) AS uploaded
                FROM garmin_day WHERE uploaded IS NOT NULL ORDER BY day DESC LIMIT 1)
            WHERE kind = 'activities'",
    ],
};

#[cfg(test)]
mod tests;
