//! Reading an export: what it is, whether it is whole, and putting it in place of the data.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use hugin_store::{Migrations, Store, StoreError, setting};
use jiff::civil::Date;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use uuid::Uuid;

use crate::{BackupError, Files, crypt, state};

const SQLITE_START: &[u8] = b"SQLite format 3\0";
const AGE_START: &[u8] = b"age-encryption.org/";

/// A file that can be imported.
pub struct Checked {
    pub exported: Date,
    /// Its data, upgraded to this version.
    pub store: Store,
}

/// Refuses a file by its first bytes, before all of it is copied.
pub fn recognise(start: &[u8]) -> Result<(), BackupError> {
    if start.starts_with(AGE_START) || start.starts_with(SQLITE_START) {
        Ok(())
    } else {
        Err(BackupError::Foreign)
    }
}

/// Checks the received file and upgrades it, without touching the data of the app. A file with a
/// password can be checked again with another one.
pub fn check(
    files: &Files,
    modules: &[Migrations],
    password: Option<&str>,
) -> Result<Checked, BackupError> {
    let (received, plain) = (files.received(), files.plain());
    let start = start(&received)?;
    recognise(&start)?;
    if start.starts_with(AGE_START) {
        let password = password.ok_or(BackupError::PasswordNeeded)?;
        crypt::decrypt(&received, &plain, password)?;
        if !self::start(&plain)?.starts_with(SQLITE_START) {
            return Err(BackupError::Foreign);
        }
    } else {
        fs::rename(received, &plain)?;
    }
    let (is_export, length) = look(&plain).map_err(damage)?;
    if !is_export {
        return Err(BackupError::Foreign);
    }
    if length != fs::metadata(&plain)?.len() as i64 {
        return Err(BackupError::Damaged);
    }
    let store = open_checked(&plain, modules)?;
    let exported = state::exported(&store)?.ok_or(BackupError::Foreign)?;
    Ok(Checked { exported, store })
}

/// Puts the checked file in place of the data, which stays on the phone for an undo. The settings
/// stay if the file is from a version that did not export them.
pub fn replace(
    store: &mut Store,
    files: &Files,
    modules: &[Migrations],
    new_id: Uuid,
    today: Date,
) -> Result<(), BackupError> {
    let incoming = Store::open(&files.plain(), modules)?;
    // Opening creates a missing file, and an empty database must never replace the data.
    state::exported(&incoming)?.ok_or(BackupError::Foreign)?;
    let undo_id = new_id.to_string();
    state::stamp_import(&incoming, today, &undo_id)?;
    setting::hand_on(store.conn(), incoming.conn())?;
    files.create_replaced()?;
    let done = store
        .copy_to(&files.replaced(&undo_id))
        .and_then(|()| store.replace_with(&incoming));
    drop(incoming);
    // Also frees the space of a copy that failed. What cannot be deleted now goes with the next
    // start.
    let _ = files.tidy(store, today);
    Ok(done?)
}

/// Brings back the data from before the last import, with its settings.
pub fn undo(
    store: &mut Store,
    files: &Files,
    modules: &[Migrations],
    today: Date,
) -> Result<(), BackupError> {
    let undo_id = state::undo_id(store, today)?.ok_or(BackupError::NothingToUndo)?;
    let path = files.replaced(&undo_id);
    if !path.try_exists()? {
        return Err(BackupError::NothingToUndo);
    }
    let replaced = open_checked(&path, modules)?;
    setting::hand_on(store.conn(), replaced.conn())?;
    store.replace_with(&replaced)?;
    drop(replaced);
    let _ = files.tidy(store, today);
    Ok(())
}

fn start(path: &Path) -> Result<Vec<u8>, BackupError> {
    let mut start = Vec::new();
    let length = AGE_START.len() as u64;
    File::open(path)?.take(length).read_to_end(&mut start)?;
    Ok(start)
}

/// Whether a database has the tables every export has, and how long its file must be: SQLite
/// itself does not mind when the end of the last page is missing.
fn look(path: &Path) -> rusqlite::Result<(bool, i64)> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?.query_row(
        "SELECT
            (SELECT count(*) = 2 FROM sqlite_schema
             WHERE type = 'table' AND name IN ('schema_step', 'backup_state')),
            page_count * page_size FROM pragma_page_count, pragma_page_size",
        (),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// Opens and upgrades a database that comes from a file, which is Damaged unless it is whole and
/// has the tables this version creates.
fn open_checked(path: &Path, modules: &[Migrations]) -> Result<Store, BackupError> {
    let store = Store::open(path, modules).map_err(|e| match e {
        StoreError::Sqlite(e) => damage(e),
        e => e.into(),
    })?;
    // A tool on a computer may have switched it to a write-ahead log, which the app does not use.
    store
        .conn()
        .pragma_update(None, "journal_mode", "DELETE")
        .map_err(damage)?;
    let fresh = Store::open_in_memory(modules)?;
    if is_whole(&store).map_err(damage)? && schema(&store).map_err(damage)? == schema(&fresh)? {
        Ok(store)
    } else {
        Err(BackupError::Damaged)
    }
}

pub(crate) fn is_whole(store: &Store) -> rusqlite::Result<bool> {
    let conn = store.conn();
    let result: String = conn.query_row("PRAGMA integrity_check(1)", (), |row| row.get(0))?;
    Ok(result == "ok" && !conn.prepare("PRAGMA foreign_key_check")?.exists(())?)
}

/// Every table, index, view and trigger, and the columns of the tables.
fn schema(store: &Store) -> rusqlite::Result<Vec<(String, String, Option<String>)>> {
    store
        .conn()
        .prepare(
            "SELECT s.type, s.name, c.name
             FROM sqlite_schema s LEFT JOIN pragma_table_xinfo(s.name) c
             WHERE s.name NOT GLOB 'sqlite_*' ORDER BY 1, 2, 3",
        )?
        .query_map((), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect()
}

/// What an error of SQLite says about a file that is only read: that it is damaged, unless the
/// phone is to blame.
pub(crate) fn damage(e: rusqlite::Error) -> BackupError {
    match e.sqlite_error_code() {
        Some(
            ErrorCode::DiskFull
            | ErrorCode::SystemIoFailure
            | ErrorCode::CannotOpen
            | ErrorCode::OutOfMemory,
        ) => e.into(),
        _ => BackupError::Damaged,
    }
}
