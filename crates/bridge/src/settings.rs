//! The settings an export carries.

use hugin_checkins as checkins;
use hugin_garmin as garmin;
use hugin_nutrition::claude::{self, Model};
use hugin_store::{Store, StoreError, setting};
use jiff::civil::Time;

use crate::claude::ClaudeModel;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct Settings {
    pub reminders: ReminderSettings,
    /// One of [`sync_intervals`].
    pub sync_interval: u32,
    pub claude_model: ClaudeModel,
}

#[derive(uniffi::Record)]
pub struct ReminderSettings {
    pub is_morning_on: bool,
    /// After the alarm clock.
    pub minutes: u32,
    /// Without an alarm.
    pub morning_time: Time,
    pub is_evening_on: bool,
    pub evening_time: Time,
}

/// One of the [`ReminderSettings`].
#[derive(uniffi::Enum)]
pub enum ReminderSetting {
    MorningOn { on: bool },
    Minutes { minutes: u32 },
    MorningTime { time: Time },
    EveningOn { on: bool },
    EveningTime { time: Time },
}

/// What holds until something else is chosen.
#[uniffi::export]
pub fn default_settings() -> Settings {
    Settings {
        reminders: checkins::ReminderSettings::default().into(),
        sync_interval: garmin::DEFAULT_INTERVAL,
        claude_model: Model::default().into(),
    }
}

/// The hours between two syncs in the background to choose from, 0 for never.
#[uniffi::export]
pub fn sync_intervals() -> Vec<u32> {
    garmin::INTERVALS.to_vec()
}

#[uniffi::export]
impl Hugin {
    pub fn reminder_settings(&self) -> Result<ReminderSettings, BridgeError> {
        Ok(checkins::reminder_settings(&self.store())?.into())
    }

    /// Leaves the others as they are.
    pub fn set_reminder(&self, setting: ReminderSetting) -> Result<(), BridgeError> {
        Ok(checkins::set_reminder(&self.store(), setting.into())?)
    }

    pub fn sync_interval(&self) -> Result<u32, BridgeError> {
        Ok(garmin::interval(&self.store())?)
    }

    pub fn set_sync_interval(&self, hours: u32) -> Result<(), BridgeError> {
        Ok(garmin::set_interval(&self.store(), hours)?)
    }

    pub fn claude_model(&self) -> Result<ClaudeModel, BridgeError> {
        Ok(claude::model(&self.store())?.into())
    }

    pub fn set_claude_model(&self, model: ClaudeModel) -> Result<(), BridgeError> {
        Ok(claude::set_model(&self.store(), model.into())?)
    }
}

/// Stores `settings` in a database that has none.
pub(crate) fn take_over(store: &Store, settings: Settings) -> Result<(), BridgeError> {
    if !setting::is_missing(store.conn())? {
        return Ok(());
    }
    // All or none, for with some of them the rest would not be taken over any more.
    let tx = store
        .conn()
        .unchecked_transaction()
        .map_err(StoreError::from)?;
    garmin::set_interval(store, settings.sync_interval)?;
    claude::set_model(store, settings.claude_model.into())?;
    checkins::set_reminder_settings(store, &settings.reminders.into())?;
    Ok(tx.commit().map_err(StoreError::from)?)
}

impl From<checkins::ReminderSettings> for ReminderSettings {
    fn from(settings: checkins::ReminderSettings) -> Self {
        Self {
            is_morning_on: settings.morning,
            minutes: settings.minutes,
            morning_time: settings.morning_at,
            is_evening_on: settings.evening,
            evening_time: settings.evening_at,
        }
    }
}

impl From<ReminderSettings> for checkins::ReminderSettings {
    fn from(settings: ReminderSettings) -> Self {
        Self {
            morning: settings.is_morning_on,
            minutes: settings.minutes,
            morning_at: settings.morning_time,
            evening: settings.is_evening_on,
            evening_at: settings.evening_time,
        }
    }
}

impl From<ReminderSetting> for checkins::ReminderSetting {
    fn from(setting: ReminderSetting) -> Self {
        match setting {
            ReminderSetting::MorningOn { on } => Self::Morning(on),
            ReminderSetting::Minutes { minutes } => Self::Minutes(minutes),
            ReminderSetting::MorningTime { time } => Self::MorningAt(time),
            ReminderSetting::EveningOn { on } => Self::Evening(on),
            ReminderSetting::EveningTime { time } => Self::EveningAt(time),
        }
    }
}
