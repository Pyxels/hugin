//! Stores the records. A record fetched again replaces the one before.

use std::collections::{BTreeSet, HashSet};

use hugin_store::{Holding, Store, activity, metric};
use jiff::civil::Date;
use rusqlite::Connection;
use serde_json::Value;

use crate::GarminError;
use crate::plan::{Kind, Range};
use crate::record::{Activity, Day, Hrv, Sleep, activity_id};

pub(crate) fn save(conn: &Connection, kind: Kind, records: &[Value]) -> rusqlite::Result<()> {
    for record in records {
        let raw = record.to_string();
        match kind {
            Kind::Daily => Day::parse(record).map(|day| save_day(conn, &day, &raw)),
            Kind::Sleep => Sleep::parse(record).map(|sleep| save_sleep(conn, &sleep, &raw)),
            Kind::Hrv => Hrv::parse(record).map(|hrv| save_hrv(conn, &hrv, &raw)),
            Kind::Activities => Activity::parse(record).map(|a| save_activity(conn, &a, &raw)),
        }
        .transpose()?;
    }
    Ok(())
}

fn save_day(conn: &Connection, d: &Day, raw: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO garmin_day (day, steps, steps_goal, floors, resting_heart_rate,
             stress, body_battery, active_kcal, total_kcal, moderate_minutes, vigorous_minutes, raw)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        (
            d.day,
            d.steps,
            d.steps_goal,
            d.floors,
            d.resting_heart_rate,
            d.stress,
            d.body_battery,
            d.active_kcal,
            d.total_kcal,
            d.moderate_minutes,
            d.vigorous_minutes,
            raw,
        ),
    )?;
    for (key, value) in [
        (metric::STEPS, d.steps),
        (metric::FLOORS, d.floors),
        (metric::RESTING_HEART_RATE, d.resting_heart_rate),
        (metric::STRESS, d.stress),
        (metric::BODY_BATTERY, d.body_battery),
        (metric::BODY_BATTERY_HIGHEST, d.body_battery_highest),
        (metric::ACTIVE_KCAL, d.active_kcal),
        (metric::TOTAL_KCAL, d.total_kcal),
        (metric::INTENSITY_MINUTES, d.intensity_minutes()),
    ] {
        metric::publish(conn, d.day, key, value.map(|v| v as f64))?;
    }
    Ok(())
}

fn save_sleep(conn: &Connection, s: &Sleep, raw: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO garmin_sleep (day, started_local, ended_local, asleep_seconds,
             nap_seconds, deep_seconds, light_seconds, rem_seconds, awake_seconds, score,
             need_minutes, raw)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        (
            s.day,
            s.started_local,
            s.ended_local,
            s.asleep_seconds,
            s.nap_seconds,
            s.deep_seconds,
            s.light_seconds,
            s.rem_seconds,
            s.awake_seconds,
            s.score,
            s.need_minutes,
            raw,
        ),
    )?;
    let minutes = s.asleep_seconds.map(|s| (s / 60) as f64);
    metric::publish(conn, s.day, metric::SLEEP_MINUTES, minutes)?;
    let score = s.score.map(|v| v as f64);
    metric::publish(conn, s.day, metric::SLEEP_SCORE, score)
}

fn save_hrv(conn: &Connection, h: &Hrv, raw: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO garmin_hrv (day, last_night, raw) VALUES (?1, ?2, ?3)",
        (h.day, h.last_night, raw),
    )?;
    for (key, value) in [
        (metric::HRV, h.last_night),
        (metric::HRV_LOW, h.balanced_low),
        (metric::HRV_HIGH, h.balanced_high),
    ] {
        metric::publish(conn, h.day, key, value.map(|v| v as f64))?;
    }
    Ok(())
}

fn save_activity(conn: &Connection, a: &Activity, raw: &str) -> rusqlite::Result<()> {
    let before = activity_day(conn, a.id)?;
    conn.execute(
        "INSERT OR REPLACE INTO garmin_activity (id, day, started_local, type, name, seconds,
             metres, kcal, raw)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            a.id,
            a.day,
            a.started_local,
            &a.kind,
            &a.name,
            a.seconds,
            a.metres,
            a.kcal,
            raw,
        ),
    )?;
    publish_activity(conn, a)?;
    publish_workouts(conn, before.into_iter().chain(a.day).collect())
}

/// One without a day is of no use to other modules.
fn publish_activity(conn: &Connection, a: &Activity) -> rusqlite::Result<()> {
    let Some(day) = a.day else {
        return activity::withdraw(conn, a.id);
    };
    let published = activity::Activity {
        id: a.id,
        day,
        started: a.started_local,
        kind: a.kind.clone(),
        seconds: a.seconds,
        moving_seconds: a.moving_seconds,
        metres: a.metres,
        climb: a.climb,
        kcal: a.kcal,
        load: a.load,
        zones: a.zones,
    };
    activity::publish(conn, &published)
}

fn activity_day(conn: &Connection, id: i64) -> rusqlite::Result<Option<Date>> {
    let mut stmt = conn.prepare("SELECT day FROM garmin_activity WHERE id = ?1")?;
    let mut days = stmt.query_map([id], |row| row.get(0))?;
    Ok(days.next().transpose()?.flatten())
}

/// Publishes the stored activities of these days anew. One without a duration has 0 minutes.
fn publish_workouts(conn: &Connection, days: BTreeSet<Date>) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(
        "SELECT type, CAST(round(coalesce(seconds, 0)) AS INTEGER) / 60
         FROM garmin_activity WHERE day = ?1",
    )?;
    for day in days {
        let workouts = stmt.query_map([day], |row| Ok((row.get(0)?, row.get(1)?)))?;
        metric::publish_workouts(conn, day, &workouts.collect::<rusqlite::Result<Vec<_>>>()?)?;
    }
    Ok(())
}

/// The stored activities of a completely fetched range that Garmin no longer has. Those of its
/// first day are left out: if Garmin goes by UTC, it files some of them under the day before.
pub(crate) fn missing(
    conn: &Connection,
    range: Range,
    fetched: &[Value],
) -> rusqlite::Result<Vec<i64>> {
    let ids: Option<HashSet<i64>> = fetched.iter().map(activity_id).collect();
    // A record without a readable id could be any of them.
    let Some(ids) = ids else {
        return Ok(Vec::new());
    };
    let mut stmt = conn.prepare("SELECT id FROM garmin_activity WHERE day > ?1 AND day <= ?2")?;
    let stored = stmt.query_map((range.from, range.to), |row| row.get(0))?;
    let mut stored = stored.collect::<rusqlite::Result<Vec<i64>>>()?;
    stored.retain(|id| !ids.contains(id));
    Ok(stored)
}

pub(crate) fn delete(conn: &Connection, activities: &[i64]) -> rusqlite::Result<()> {
    let mut days = BTreeSet::new();
    for id in activities {
        days.extend(activity_day(conn, *id)?);
        conn.execute("DELETE FROM garmin_activity WHERE id = ?1", [id])?;
        activity::withdraw(conn, *id)?;
    }
    publish_workouts(conn, days)
}

/// The first day with anything measured. Records that are empty or only hold estimates do not
/// count, else the import might never end.
pub(crate) fn oldest_data(conn: &Connection) -> rusqlite::Result<Option<Date>> {
    conn.query_row(
        "SELECT min(day) FROM (
             SELECT min(day) AS day FROM garmin_day WHERE steps > 0 OR resting_heart_rate > 0
             UNION ALL SELECT min(day) FROM garmin_sleep WHERE asleep_seconds > 0
             UNION ALL SELECT min(day) FROM garmin_hrv WHERE last_night > 0
             UNION ALL SELECT min(day) FROM garmin_activity)",
        (),
        |row| row.get(0),
    )
}

/// The days with any record. No first entry, because the user entered none of it.
pub fn holding(store: &Store) -> Result<Holding, GarminError> {
    let count = store.conn().query_row(
        "SELECT count(day) FROM (
             SELECT day FROM garmin_day UNION SELECT day FROM garmin_sleep
             UNION SELECT day FROM garmin_hrv UNION SELECT day FROM garmin_activity)",
        (),
        |row| row.get(0),
    )?;
    Ok(Holding { count, since: None })
}
