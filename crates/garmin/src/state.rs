//! How far the sync and the import are.

use hugin_store::{Store, activity, metric};
use jiff::civil::{Date, DateTime};
use jiff::tz::Offset;
use jiff::{Timestamp, ToSpan};
use rusqlite::{Connection, OptionalExtension};

use crate::plan::{Kind, Range, next_import};
use crate::record;
use crate::tables::oldest_data;
use crate::{Failure, GarminError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Status {
    /// When the last sync that got data began, in UTC milliseconds. Moves too when only some kinds
    /// of data were fetched.
    pub synced_at: Option<i64>,
    /// When the last sync that got the daily summaries began.
    pub daily_synced_at: Option<i64>,
    /// When Garmin did not answer at all, unless it has answered since.
    pub(crate) unanswered_at: Option<i64>,
    /// Why the last sync or import failed, also when only for one kind of data.
    pub failure: Option<Failure>,
    /// Whether that Garmin does not answer is about some kinds of data only.
    pub partly: bool,
    /// Stays through other failures until a request succeeds.
    pub key_rejected: bool,
    pub import: Import,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Import {
    /// It begins after the first sync.
    NotBegun,
    /// Everything from this day on is there, except for kinds of data that never synced.
    Reached(Date),
    Done,
}

pub fn status(conn: &Connection, today: Date) -> rusqlite::Result<Status> {
    let (synced_at, daily_synced_at, unanswered_at, failure, partly, key_rejected) = conn
        .query_row(
            "SELECT synced_at, unanswered_at, failure, wait_until, key_rejected, daily_synced_at
             FROM garmin_sync",
            (),
            |row| {
                let failure: Option<String> = row.get(2)?;
                let until: Option<i64> = row.get(3)?;
                let partly = failure.as_deref() == Some("partly");
                let failure = failure.map(|name| match name.as_str() {
                    "offline" => Failure::Offline,
                    "key_rejected" => Failure::KeyRejected,
                    "too_many_requests" => Failure::TooManyRequests {
                        until: until.unwrap_or(0),
                    },
                    _ => Failure::NotAnswering,
                });
                Ok((
                    row.get(0)?,
                    row.get(5)?,
                    row.get(1)?,
                    failure,
                    partly,
                    row.get(4)?,
                ))
            },
        )?;
    let reached = reached(&progress(conn)?);
    let import = match reached.iter().map(|(_, day)| *day).max() {
        None => Import::NotBegun,
        Some(day)
            if reached.len() < Kind::ALL.len()
                || next_import(&reached, oldest_data(conn)?, today).is_some() =>
        {
            Import::Reached(day)
        }
        Some(_) => Import::Done,
    };
    Ok(Status {
        synced_at,
        daily_synced_at,
        unanswered_at,
        failure,
        partly,
        key_rejected,
        import,
    })
}

/// How far a kind of data is. There is none before its first sync.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Progress {
    pub kind: Kind,
    pub synced_day: Date,
    pub reached: Date,
    pub stuck: bool,
}

pub(crate) fn progress(conn: &Connection) -> rusqlite::Result<Vec<Progress>> {
    let mut stmt =
        conn.prepare("SELECT synced_day, reached, stuck FROM garmin_kind WHERE kind = ?1")?;
    let mut all = Vec::new();
    for kind in Kind::ALL {
        let rows = stmt.query_map([kind.name()], |row| {
            Ok(Progress {
                kind,
                synced_day: row.get(0)?,
                reached: row.get(1)?,
                stuck: row.get(2)?,
            })
        })?;
        for row in rows {
            all.push(row?);
        }
    }
    Ok(all)
}

pub(crate) fn reached(progress: &[Progress]) -> Vec<(Kind, Date)> {
    progress.iter().map(|p| (p.kind, p.reached)).collect()
}

pub(crate) fn failed(conn: &Connection, failure: Failure) -> rusqlite::Result<()> {
    let (name, until) = match failure {
        Failure::Offline => ("offline", None),
        Failure::KeyRejected => ("key_rejected", None),
        Failure::NotAnswering => ("not_answering", None),
        Failure::TooManyRequests { until } => ("too_many_requests", Some(until)),
    };
    conn.execute(
        "UPDATE garmin_sync
         SET failure = ?1, wait_until = ?2, key_rejected = key_rejected OR ?1 = 'key_rejected'",
        (name, until),
    )?;
    Ok(())
}

/// Notes that a request succeeded. That Garmin did not answer may be about another kind of data,
/// so it stays until a whole sync succeeds.
pub(crate) fn succeeded(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE garmin_sync SET failure = iif(failure IN ('not_answering', 'partly'), failure, NULL),
             wait_until = NULL, key_rejected = 0, unanswered_at = NULL",
        (),
    )?;
    Ok(())
}

/// Notes that Garmin answered for no kind of data, or not even the sign-in.
pub(crate) fn unanswered(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE garmin_sync SET unanswered_at = ?1, failure = 'not_answering'",
        [now],
    )?;
    Ok(())
}

/// Notes that a sync got the daily summaries.
pub(crate) fn daily_synced(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE garmin_sync SET daily_synced_at = ?1", [now])?;
    Ok(())
}

/// Notes the end of a sync, `whole` when it got every kind of data.
pub(crate) fn finished(conn: &Connection, whole: bool, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE garmin_sync SET synced_at = ?1, failure = iif(?2, NULL, failure)",
        (now, whole),
    )?;
    Ok(())
}

/// Notes that `kind` has `range`; the first time is where its import begins. `before` is what the
/// sync began with: does nothing when an export was restored meanwhile.
pub(crate) fn synced(
    conn: &Connection,
    kind: Kind,
    range: Range,
    before: Option<Date>,
) -> rusqlite::Result<()> {
    let noted = match before {
        None => conn.execute(
            "INSERT OR IGNORE INTO garmin_kind (kind, synced_day, reached) VALUES (?1, ?2, ?3)",
            (kind.name(), range.to, range.from),
        )?,
        Some(before) => conn.execute(
            "UPDATE garmin_kind SET synced_day = ?1, stuck = 0 WHERE kind = ?2 AND synced_day = ?3",
            (range.to, kind.name(), before),
        )?,
    };
    if noted == 0 {
        return Ok(());
    }
    let until = if watch_reached(conn, range.to)? {
        range.to
    } else {
        range.to.saturating_sub(1.day())
    };
    for key in kind.metrics() {
        let from = metric::complete(conn, key)?.map_or(range.from, |days| days.start);
        metric::set_complete(conn, key, from..until)?;
    }
    note_complete_activities(conn, kind)
}

/// Notes for which days the watch had uploaded all activities before they were fetched. Unlike the
/// days of the other keys, one is never taken for uploaded only because it is over.
fn note_complete_activities(conn: &Connection, kind: Kind) -> rusqlite::Result<()> {
    if kind != Kind::Activities {
        return Ok(());
    }
    let days = conn
        .query_row(
            "SELECT reached, min(synced_day, uploaded) FROM garmin_kind, (
                 SELECT date(json_extract(raw, '$.wellnessChronology.endTimestampLocal')) AS uploaded
                 FROM garmin_day WHERE uploaded IS NOT NULL ORDER BY day DESC LIMIT 1)
             WHERE kind = 'activities'",
            (),
            |row| Ok(row.get(0)?..row.get(1)?),
        )
        .optional()?;
    match days {
        Some(days) => metric::set_complete(conn, activity::COMPLETE, days),
        None => Ok(()),
    }
}

/// Whether the watch had uploaded the day before `day` to its end.
fn watch_reached(conn: &Connection, day: Date) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM garmin_day WHERE day >= date(?1, '-1 day')
             AND json_extract(raw, '$.wellnessChronology.endTimestampLocal') >= ?1)",
        [day],
        |row| row.get(0),
    )
}

/// Until when the watch had sent its data, if that was more than 3 hours before the last sync that
/// got the daily summaries, which tell it. The watch tells the wall clock, so `offset` is that of
/// the phone at that sync.
pub fn old_watch_data(conn: &Connection, offset: Offset) -> rusqlite::Result<Option<DateTime>> {
    let synced_at: Option<i64> =
        conn.query_row("SELECT daily_synced_at FROM garmin_sync", (), |row| {
            row.get(0)
        })?;
    let Some(synced_at) = synced_at else {
        return Ok(None);
    };
    let until = watch_data_until(conn)?;
    let old = Timestamp::from_millisecond(synced_at)
        .ok()
        .map(|at| offset.to_datetime(at).saturating_sub(3.hours()));
    Ok(until.filter(|until| old.is_some_and(|old| *until < old)))
}

/// Until when the watch has sent its data, on the wall clock. None if the last daily summary does
/// not say.
pub fn watch_data_until(conn: &Connection) -> rusqlite::Result<Option<DateTime>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT raw FROM garmin_day ORDER BY day DESC LIMIT 1",
            (),
            |row| row.get(0),
        )
        .optional()?;
    let day = raw.and_then(|raw| serde_json::from_str(&raw).ok());
    Ok(day.and_then(|day| record::time(&day, "/wellnessChronology/endTimestampLocal")))
}

/// Notes that the import has `range`, unless an export was restored meanwhile.
pub(crate) fn imported(conn: &Connection, kind: Kind, range: Range) -> rusqlite::Result<()> {
    let noted = conn.execute(
        "UPDATE garmin_kind SET reached = ?1 WHERE kind = ?2 AND reached = date(?3, '+1 day')",
        (range.from, kind.name(), range.to),
    )?;
    if noted == 0 {
        return Ok(());
    }
    let activities = (kind == Kind::Activities).then_some(&activity::COMPLETE);
    for key in kind.metrics().iter().chain(activities) {
        if let Some(days) = metric::complete(conn, key)? {
            metric::set_complete(conn, key, range.from..days.end)?;
        }
    }
    Ok(())
}

/// Notes that Garmin did not answer for `kind`, while it may for others.
pub(crate) fn stuck(conn: &Connection, kind: Kind) -> rusqlite::Result<()> {
    partly(conn)?;
    conn.execute(
        "UPDATE garmin_kind SET stuck = 1 WHERE kind = ?1",
        [kind.name()],
    )?;
    Ok(())
}

pub(crate) fn partly(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("UPDATE garmin_sync SET failure = 'partly'", ())?;
    Ok(())
}

/// What Garmin last said about this phone's key. An export holds it too, but not the key.
pub struct KeyState {
    failure: Option<String>,
    wait_until: Option<i64>,
    key_rejected: bool,
}

impl KeyState {
    pub fn read(store: &Store) -> Result<Self, GarminError> {
        Ok(store.conn().query_row(
            "SELECT failure, wait_until, key_rejected FROM garmin_sync",
            (),
            |row| {
                Ok(Self {
                    failure: row.get(0)?,
                    wait_until: row.get(1)?,
                    key_rejected: row.get(2)?,
                })
            },
        )?)
    }

    /// Puts it back after an import or its undo replaced the database.
    pub fn restore(self, store: &Store) -> Result<(), GarminError> {
        store.conn().execute(
            "UPDATE garmin_sync SET failure = ?1, wait_until = ?2, key_rejected = ?3",
            (self.failure, self.wait_until, self.key_rejected),
        )?;
        Ok(())
    }
}
