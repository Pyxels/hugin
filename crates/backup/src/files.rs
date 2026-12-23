//! The files of an export or import, next to the database.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use hugin_store::Store;
use jiff::civil::Date;

use crate::{BackupError, state};

/// `transfer` holds the files of the export or import that runs, `replaced` the data from before
/// the last import.
pub struct Files {
    transfer: PathBuf,
    replaced: PathBuf,
}

impl Files {
    /// For the database at `path`.
    pub fn beside(path: &Path) -> Self {
        Self {
            transfer: path.with_file_name("transfer"),
            replaced: path.with_file_name("replaced"),
        }
    }

    /// Where the app puts a file it read: the one to import, or an export read back.
    pub fn received(&self) -> PathBuf {
        self.transfer.join("received")
    }

    /// The finished export, for the app to write to the chosen place.
    pub(crate) fn sent(&self) -> PathBuf {
        self.transfer.join("sent")
    }

    /// The database being exported or imported, not encrypted.
    pub(crate) fn plain(&self) -> PathBuf {
        self.transfer.join("plain")
    }

    pub(crate) fn replaced(&self, undo_id: &str) -> PathBuf {
        self.replaced.join(undo_id)
    }

    pub(crate) fn create_replaced(&self) -> io::Result<()> {
        fs::create_dir_all(&self.replaced)
    }

    /// Starts an export or import without anything left from the last one.
    pub fn begin(&self) -> Result<(), BackupError> {
        self.end()?;
        Ok(fs::create_dir_all(&self.transfer)?)
    }

    /// Deletes the files of an export or import that is over.
    pub fn end(&self) -> Result<(), BackupError> {
        match fs::remove_dir_all(&self.transfer) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Deletes what an interrupted export or import left behind, and replaced data that can no
    /// longer be brought back.
    pub fn tidy(&self, store: &Store, today: Date) -> Result<(), BackupError> {
        self.end()?;
        let undo = state::undo_id(store, today)?;
        let entries = match fs::read_dir(&self.replaced) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            entries => entries?,
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            // SQLite's journal, which starts with the same name, belongs to the copy.
            let keep = undo
                .as_ref()
                .is_some_and(|id| name.to_string_lossy().starts_with(id));
            if !keep {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
}
