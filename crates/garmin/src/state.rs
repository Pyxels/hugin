//! How far the sync and the import are.

use jiff::civil::Date;
use rusqlite::Connection;

use crate::Failure;
use crate::plan::{Kind, Range, next_import};
use crate::tables::oldest_data;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Status {
    /// When the last sync that got data began, in UTC milliseconds.
    pub synced_at: Option<i64>,
    /// When Garmin last answered for no kind of data at all.
    pub(crate) unanswered_at: Option<i64>,
    /// Why the last sync or import failed, also when only for one kind of data.
    pub failure: Option<Failure>,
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
    let (synced_at, unanswered_at, failure, key_rejected) = conn.query_row(
        "SELECT synced_at, unanswered_at, failure, wait_until, key_rejected FROM garmin_sync",
        (),
        |row| {
            let failure: Option<String> = row.get(2)?;
            let until: Option<i64> = row.get(3)?;
            let failure = failure.map(|name| match name.as_str() {
                "offline" => Failure::Offline,
                "key_rejected" => Failure::KeyRejected,
                "too_many_requests" => Failure::TooManyRequests {
                    until: until.unwrap_or(0),
                },
                _ => Failure::NotAnswering,
            });
            Ok((row.get(0)?, row.get(1)?, failure, row.get(4)?))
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
        unanswered_at,
        failure,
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
        "UPDATE garmin_sync SET failure = iif(failure = 'not_answering', failure, NULL),
             wait_until = NULL, key_rejected = 0",
        (),
    )?;
    Ok(())
}

/// Notes that a sync got no kind of data.
pub(crate) fn unanswered(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE garmin_sync SET unanswered_at = ?1", [now])?;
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
    match before {
        None => conn.execute(
            "INSERT OR IGNORE INTO garmin_kind (kind, synced_day, reached) VALUES (?1, ?2, ?3)",
            (kind.name(), range.to, range.from),
        )?,
        Some(before) => conn.execute(
            "UPDATE garmin_kind SET synced_day = ?1, stuck = 0 WHERE kind = ?2 AND synced_day = ?3",
            (range.to, kind.name(), before),
        )?,
    };
    Ok(())
}

/// Notes that the import has `range`, unless an export was restored meanwhile.
pub(crate) fn imported(conn: &Connection, kind: Kind, range: Range) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE garmin_kind SET reached = ?1 WHERE kind = ?2 AND reached = date(?3, '+1 day')",
        (range.from, kind.name(), range.to),
    )?;
    Ok(())
}

pub(crate) fn stuck(conn: &Connection, kind: Kind) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE garmin_kind SET stuck = 1 WHERE kind = ?1",
        [kind.name()],
    )?;
    Ok(())
}
