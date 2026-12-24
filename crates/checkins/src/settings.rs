//! The settings of the reminders.

use hugin_store::{Store, StoreError, setting};
use jiff::civil::{Time, time};

const MORNING_ON: &str = "check_in_morning";
const MINUTES: &str = "check_in_morning_minutes";
const MORNING_AT: &str = "check_in_morning_at";
const EVENING_ON: &str = "check_in_evening";
const EVENING_AT: &str = "check_in_evening_at";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReminderSettings {
    pub morning: bool,
    /// How long after the alarm clock.
    pub minutes: u32,
    /// Without an alarm.
    pub morning_at: Time,
    pub evening: bool,
    pub evening_at: Time,
}

impl Default for ReminderSettings {
    fn default() -> Self {
        Self {
            morning: false,
            minutes: 30,
            morning_at: time(9, 30, 0, 0),
            evening: false,
            evening_at: time(21, 30, 0, 0),
        }
    }
}

pub fn reminder_settings(store: &Store) -> Result<ReminderSettings, StoreError> {
    let conn = store.conn();
    let is_on = |key| setting::read(conn, key, |on| on.parse().ok());
    let at = |key| setting::read(conn, key, |at| at.parse().ok());
    let default = ReminderSettings::default();
    Ok(ReminderSettings {
        morning: is_on(MORNING_ON)?.unwrap_or(default.morning),
        minutes: setting::read(conn, MINUTES, |minutes| minutes.parse().ok())?
            .unwrap_or(default.minutes),
        morning_at: at(MORNING_AT)?.unwrap_or(default.morning_at),
        evening: is_on(EVENING_ON)?.unwrap_or(default.evening),
        evening_at: at(EVENING_AT)?.unwrap_or(default.evening_at),
    })
}

/// One of the [`ReminderSettings`].
#[derive(Debug, Clone, Copy)]
pub enum ReminderSetting {
    Morning(bool),
    Minutes(u32),
    MorningAt(Time),
    Evening(bool),
    EveningAt(Time),
}

/// Leaves the others as they are.
pub fn set_reminder(store: &Store, setting: ReminderSetting) -> Result<(), StoreError> {
    let (key, value) = match setting {
        ReminderSetting::Morning(on) => (MORNING_ON, on.to_string()),
        ReminderSetting::Minutes(minutes) => (MINUTES, minutes.to_string()),
        ReminderSetting::MorningAt(at) => (MORNING_AT, at.to_string()),
        ReminderSetting::Evening(on) => (EVENING_ON, on.to_string()),
        ReminderSetting::EveningAt(at) => (EVENING_AT, at.to_string()),
    };
    setting::write(store.conn(), key, &value)
}

pub fn set_reminder_settings(store: &Store, settings: &ReminderSettings) -> Result<(), StoreError> {
    for setting in [
        ReminderSetting::Morning(settings.morning),
        ReminderSetting::Minutes(settings.minutes),
        ReminderSetting::MorningAt(settings.morning_at),
        ReminderSetting::Evening(settings.evening),
        ReminderSetting::EveningAt(settings.evening_at),
    ] {
        set_reminder(store, setting)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_and_damaged_ones_are_the_default() {
        let store = Store::open_in_memory(&[setting::MIGRATIONS]).unwrap();
        let default = ReminderSettings::default();
        assert_eq!(reminder_settings(&store).unwrap(), default);
        let chosen = ReminderSettings {
            morning: true,
            minutes: 15,
            morning_at: time(7, 5, 0, 0),
            evening: true,
            evening_at: time(0, 30, 0, 0),
        };
        set_reminder_settings(&store, &chosen).unwrap();
        assert_eq!(reminder_settings(&store).unwrap(), chosen);

        for key in [MORNING_ON, MINUTES, MORNING_AT, EVENING_ON, EVENING_AT] {
            setting::write(store.conn(), key, "x").unwrap();
        }
        assert_eq!(reminder_settings(&store).unwrap(), default);
    }
}
