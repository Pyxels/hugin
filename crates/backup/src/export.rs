//! Writing an export: a copy of the database, then the file to save, then a look at what arrived.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use hugin_store::{Migrations, Store};
use jiff::civil::Date;

use crate::{BackupError, Files, crypt, import, state};

/// Copies the database as it is now. The rest of an export no longer needs `store`.
pub fn snapshot(store: &Store, files: &Files) -> Result<(), BackupError> {
    files.begin()?;
    Ok(store.copy_to(&files.plain())?)
}

/// Checks the copy and makes the file to save from it, encrypted unless `password` is empty.
pub fn seal(
    files: &Files,
    modules: &[Migrations],
    today: Date,
    password: &str,
) -> Result<PathBuf, BackupError> {
    let plain = files.plain();
    let copy = Store::open(&plain, modules)?;
    state::stamp_export(&copy, today)?;
    if !import::is_whole(&copy).map_err(import::damage)? {
        return Err(BackupError::DataDamaged);
    }
    drop(copy);
    let sent = files.sent();
    if password.is_empty() {
        fs::rename(plain, &sent)?;
    } else {
        crypt::encrypt(&plain, &sent, password)?;
        fs::remove_file(plain)?;
    }
    Ok(sent)
}

/// Checks that the export the app read back is what it wrote.
pub fn verify(files: &Files) -> Result<(), BackupError> {
    if same(&files.sent(), &files.received())? {
        Ok(())
    } else {
        Err(BackupError::NotWritten)
    }
}

/// Notes the export of `today` as done.
pub fn record(store: &Store, files: &Files, today: Date) -> Result<(), BackupError> {
    state::set_exported(store, today)?;
    // What cannot be deleted now goes with the next start.
    let _ = files.end();
    Ok(())
}

fn same(a: &Path, b: &Path) -> io::Result<bool> {
    let mut a = BufReader::new(File::open(a)?);
    let mut b = BufReader::new(File::open(b)?);
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let n = left.len().min(right.len());
        if n == 0 {
            return Ok(left.len() == right.len());
        }
        if left[..n] != right[..n] {
            return Ok(false);
        }
        a.consume(n);
        b.consume(n);
    }
}
