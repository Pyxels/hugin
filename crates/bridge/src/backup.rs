//! Export, import and undo in the settings, and the reminder on Today.

use hugin_backup::{self as backup, BackupError};
use hugin_nutrition::{log, plate, weight};
use hugin_store::{Holding, Store};
use jiff::civil::Date;
use uuid::Uuid;

use crate::{BridgeError, Hugin, MODULES, target};

#[derive(uniffi::Record)]
pub struct BackupStatus {
    pub exported: Option<Date>,
    pub undo: Option<ImportUndo>,
}

#[derive(uniffi::Record)]
pub struct ImportUndo {
    pub imported: Date,
    /// The last day to undo it.
    pub until: Date,
}

#[derive(uniffi::Record)]
pub struct ExportReminder {
    /// None if there never was one.
    pub exported: Option<Date>,
}

/// A checked file beside the data it would replace.
#[derive(uniffi::Record)]
pub struct ImportPreview {
    pub exported: Date,
    pub rows: Vec<ImportRow>,
}

#[derive(uniffi::Record)]
pub struct ImportRow {
    pub content: Content,
    pub in_file: u32,
    pub in_app: u32,
}

/// The kinds of entries an import preview counts, one line for each.
#[derive(uniffi::Enum)]
pub enum Content {
    WeightDays,
    FoodEntries,
    PlateFoods,
    Habits,
    CheckInDays,
    GarminDays,
    PlanWeeks,
    CoachConversations,
}

/// What the database holds, in the order of the preview. A module adds its line here.
fn holdings(store: &Store) -> Result<Vec<(Content, Holding)>, BridgeError> {
    Ok(vec![
        (Content::WeightDays, weight::holding(store)?),
        (Content::FoodEntries, log::holding(store)?),
        (Content::PlateFoods, plate::holding(store)?),
        (Content::Habits, hugin_habits::holding(store)?),
        (Content::CheckInDays, hugin_checkins::holding(store)?),
        (Content::GarminDays, hugin_garmin::holding(store)?),
        (Content::PlanWeeks, hugin_training::holding(store)?),
        (Content::CoachConversations, hugin_coach::holding(store)?),
    ])
}

/// Refuses a picked file by its first 64 bytes, before all of it is copied. Reads no data, so it
/// is called directly.
#[uniffi::export]
pub fn recognise_import(start: Vec<u8>) -> Result<(), BridgeError> {
    Ok(backup::recognise(&start)?)
}

/// An export is `start_export`, writing the file it names to the chosen place, reading that place
/// back into `received_file`, then `finish_export`. An import is `begin_transfer`, writing the
/// picked file into `received_file`, `check_import`, then `import_checked`. Only one runs at a time.
#[uniffi::export]
impl Hugin {
    pub fn backup_status(&self, today: Date) -> Result<BackupStatus, BridgeError> {
        let status = backup::status(&self.store(), &self.files, today)?;
        Ok(BackupStatus {
            exported: status.exported,
            undo: status.undo.map(|undo| ImportUndo {
                imported: undo.imported,
                until: undo.until,
            }),
        })
    }

    /// None while no export is due.
    pub fn export_reminder(&self, today: Date) -> Result<Option<ExportReminder>, BridgeError> {
        let store = self.store();
        let since = holdings(&store)?.iter().filter_map(|(_, h)| h.since).min();
        let reminder = backup::reminder(&store, since, today)?;
        Ok(reminder.map(|r| ExportReminder {
            exported: r.exported,
        }))
    }

    pub fn snooze_export_reminder(&self, today: Date) -> Result<(), BridgeError> {
        Ok(backup::snooze(&self.store(), today)?)
    }

    /// The path of the file to save, encrypted unless `password` is empty.
    pub fn start_export(&self, password: String, today: Date) -> Result<String, BridgeError> {
        backup::snapshot(&self.store(), &self.files)?;
        let sent = backup::seal(&self.files, &MODULES, today, &password)?;
        Ok(sent.to_string_lossy().into_owned())
    }

    pub fn received_file(&self) -> String {
        self.files.received().to_string_lossy().into_owned()
    }

    /// Checks what was read back and notes the export as done.
    pub fn finish_export(&self, today: Date) -> Result<(), BridgeError> {
        backup::verify(&self.files)?;
        Ok(backup::record(&self.store(), &self.files, today)?)
    }

    pub fn begin_transfer(&self) -> Result<(), BridgeError> {
        Ok(self.files.begin()?)
    }

    /// Deletes the files of an export or import that failed or was given up.
    pub fn end_transfer(&self) -> Result<(), BridgeError> {
        Ok(self.files.end()?)
    }

    pub fn check_import(&self, password: Option<String>) -> Result<ImportPreview, BridgeError> {
        let checked = backup::check(&self.files, &MODULES, password.as_deref())?;
        let rows = holdings(&checked.store)?
            .into_iter()
            .zip(holdings(&self.store())?)
            .map(|((content, in_file), (_, in_app))| ImportRow {
                content,
                in_file: in_file.count,
                in_app: in_app.count,
            })
            .collect();
        Ok(ImportPreview {
            exported: checked.exported,
            rows,
        })
    }

    pub fn import_checked(&self, today: Date) -> Result<(), BridgeError> {
        let id = Uuid::now_v7();
        keeping_this_phones_state(&mut self.store(), today, |store| {
            backup::replace(store, &self.files, &MODULES, id, today)
        })
    }

    pub fn undo_import(&self, today: Date) -> Result<(), BridgeError> {
        keeping_this_phones_state(&mut self.store(), today, |store| {
            backup::undo(store, &self.files, &MODULES, today)
        })
    }
}

/// Runs `replace`, which replaces the database, without taking over what only holds on the phone
/// and at the time the other data comes from. The Mondays since then are checked like at a start.
fn keeping_this_phones_state(
    store: &mut Store,
    today: Date,
    replace: impl FnOnce(&mut Store) -> Result<(), BackupError>,
) -> Result<(), BridgeError> {
    let key = hugin_garmin::KeyState::read(store)?;
    replace(store)?;
    key.restore(store)?;
    hugin_habits::forget(store)?;
    target::begin_day(store, today)
}

impl From<BackupError> for BridgeError {
    fn from(e: BackupError) -> Self {
        match e {
            BackupError::NoSpace => Self::NoSpace,
            BackupError::DataDamaged => Self::DataDamaged,
            BackupError::NotWritten => Self::ExportNotWritten,
            BackupError::PasswordNeeded => Self::ImportPasswordNeeded,
            BackupError::WrongPassword => Self::ImportWrongPassword,
            BackupError::Damaged => Self::ImportDamaged,
            BackupError::Foreign => Self::ImportForeign,
            BackupError::Newer => Self::ImportNewer,
            BackupError::NothingToUndo => Self::NothingToUndo,
            BackupError::Sqlite(e) => Self::Store(e.to_string()),
            BackupError::Io(e) => Self::Store(e.to_string()),
        }
    }
}
