//! What the database knows about its exports and imports, and when to remind of an export.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::{BackupError, Files};

/// An export older than this many days brings the reminder.
const REMIND_AFTER_DAYS: i32 = 30;

const SNOOZE_DAYS: i32 = 7;

/// How long the data an import replaced is kept.
const UNDO_DAYS: i32 = 30;

#[derive(Debug, PartialEq)]
pub struct Status {
    pub exported: Option<Date>,
    /// The import that can be undone.
    pub undo: Option<Undo>,
}

#[derive(Debug, PartialEq)]
pub struct Undo {
    pub imported: Date,
    /// The last day to undo it.
    pub until: Date,
}

/// That an export is overdue.
#[derive(Debug, PartialEq)]
pub struct Reminder {
    pub exported: Option<Date>,
}

pub fn status(store: &Store, files: &Files, today: Date) -> Result<Status, BackupError> {
    let state = State::read(store)?;
    let undo = match (state.undo_id(today), state.imported) {
        (Some(id), Some(imported)) if files.replaced(id).try_exists()? => Some(Undo {
            imported,
            until: undo_until(imported),
        }),
        _ => None,
    };
    Ok(Status {
        exported: state.exported,
        undo,
    })
}

/// Due when the last export is over 30 days old, or without one the first entry. `first_entry` is
/// None without entries.
pub fn reminder(
    store: &Store,
    first_entry: Option<Date>,
    today: Date,
) -> Result<Option<Reminder>, BackupError> {
    let state = State::read(store)?;
    let Some(since) = state.exported.or(first_entry) else {
        return Ok(None);
    };
    let due = today > since.saturating_add(REMIND_AFTER_DAYS.days());
    let snoozed = state.snoozed_until.is_some_and(|until| today < until);
    Ok((due && !snoozed).then_some(Reminder {
        exported: state.exported,
    }))
}

/// Puts the reminder off for a week.
pub fn snooze(store: &Store, today: Date) -> Result<(), BackupError> {
    store.conn().execute(
        "UPDATE backup_state SET snoozed_until = ?1",
        [today.saturating_add(SNOOZE_DAYS.days())],
    )?;
    Ok(())
}

pub(crate) fn exported(store: &Store) -> Result<Option<Date>, BackupError> {
    Ok(State::read(store)?.exported)
}

/// Notes a finished export.
pub(crate) fn set_exported(store: &Store, day: Date) -> Result<(), BackupError> {
    store
        .conn()
        .execute("UPDATE backup_state SET exported_day = ?1", [day])?;
    Ok(())
}

/// Leaves only the day of the export in the copy that is exported.
pub(crate) fn stamp_export(copy: &Store, day: Date) -> Result<(), BackupError> {
    copy.conn().execute(
        "UPDATE backup_state SET
            exported_day = ?1, snoozed_until = NULL, imported_day = NULL, undo_id = NULL",
        [day],
    )?;
    Ok(())
}

/// Notes in the data that comes in what it is going to replace.
pub(crate) fn stamp_import(incoming: &Store, day: Date, undo_id: &str) -> Result<(), BackupError> {
    incoming.conn().execute(
        "UPDATE backup_state SET snoozed_until = NULL, imported_day = ?1, undo_id = ?2",
        (day, undo_id),
    )?;
    Ok(())
}

/// Names the replaced data that can still be brought back.
pub(crate) fn undo_id(store: &Store, today: Date) -> Result<Option<String>, BackupError> {
    Ok(State::read(store)?.undo_id(today).map(str::to_owned))
}

fn undo_until(imported: Date) -> Date {
    imported.saturating_add(UNDO_DAYS.days())
}

struct State {
    exported: Option<Date>,
    snoozed_until: Option<Date>,
    imported: Option<Date>,
    undo_id: Option<String>,
}

impl State {
    fn read(store: &Store) -> Result<Self, BackupError> {
        Ok(store.conn().query_row(
            "SELECT exported_day, snoozed_until, imported_day, undo_id FROM backup_state",
            (),
            |row| {
                Ok(Self {
                    exported: row.get(0)?,
                    snoozed_until: row.get(1)?,
                    imported: row.get(2)?,
                    undo_id: row.get(3)?,
                })
            },
        )?)
    }

    fn undo_id(&self, today: Date) -> Option<&str> {
        let kept = self.imported.is_some_and(|day| today <= undo_until(day));
        self.undo_id.as_deref().filter(|_| kept)
    }
}
