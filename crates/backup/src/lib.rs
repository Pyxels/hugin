//! Export of the whole database to one file, import of it, and the reminder to export.
//! An export is a copy of the database, encrypted in the `age` format when it has a password.

use std::io;

use hugin_store::{Migrations, StoreError};

mod crypt;
mod export;
mod files;
mod import;
mod state;
#[cfg(test)]
mod tests;

pub use export::{record, seal, snapshot, verify};
pub use files::Files;
pub use import::{Checked, check, recognise, replace, undo};
pub use state::{Reminder, Status, Undo, reminder, snooze, status};

/// One row about this database. An export carries its own day and nothing about earlier imports.
/// `undo_id` names the copy of the data an import replaced.
pub const MIGRATIONS: Migrations = Migrations {
    module: "backup",
    steps: &["CREATE TABLE backup_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            exported_day TEXT,
            snoozed_until TEXT,
            imported_day TEXT,
            undo_id TEXT
        ) STRICT;
        INSERT INTO backup_state (id) VALUES (1)"],
};

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("the phone has no space left")]
    NoSpace,
    #[error("the data of the app is damaged")]
    DataDamaged,
    #[error("the exported file does not hold what was written to it")]
    NotWritten,
    #[error("the file has a password")]
    PasswordNeeded,
    #[error("the password is wrong")]
    WrongPassword,
    #[error("the file is damaged")]
    Damaged,
    #[error("the file is not a Hugin export")]
    Foreign,
    #[error("the file is from a newer version")]
    Newer,
    #[error("there is no import to undo")]
    NothingToUndo,
    #[error(transparent)]
    Sqlite(rusqlite::Error),
    #[error(transparent)]
    Io(io::Error),
}

impl From<rusqlite::Error> for BackupError {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DiskFull) => Self::NoSpace,
            _ => Self::Sqlite(e),
        }
    }
}

impl From<io::Error> for BackupError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::StorageFull => Self::NoSpace,
            _ => Self::Io(e),
        }
    }
}

impl From<StoreError> for BackupError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Sqlite(e) => e.into(),
            StoreError::Newer { .. } => Self::Newer,
        }
    }
}
