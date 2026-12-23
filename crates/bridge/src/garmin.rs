//! The Garmin key and sync in the settings and in the background, and the hint on Today.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;

use hugin_garmin::{self as garmin, Client, Failure, GarminError, Import, KeyHint};
use jiff::civil::{Date, Time};
use jiff::tz::Offset;

use crate::{BridgeError, Hugin, now};

/// The app keeps it encrypted, like the key.
#[derive(uniffi::Record)]
pub struct GarminToken {
    pub jwt: String,
    /// UTC milliseconds.
    pub expires_at: i64,
}

/// A key that Garmin accepts.
#[derive(uniffi::Record)]
pub struct AcceptedKey {
    pub expires_on: Date,
    pub token: GarminToken,
}

#[derive(uniffi::Enum)]
pub enum KeyValidity {
    Days30,
    Days90,
    Days180,
    Year,
}

#[derive(uniffi::Enum)]
pub enum SyncTrigger {
    Button,
    AppOpened,
    Background,
}

#[derive(uniffi::Record)]
pub struct GarminStatus {
    /// UTC milliseconds.
    pub synced_at: Option<i64>,
    /// Why the last sync or import failed.
    pub problem: Option<GarminProblem>,
    pub import: GarminImport,
}

/// The wall clock when the watch last sent data.
#[derive(uniffi::Record)]
pub struct WatchData {
    pub day: Date,
    pub time: Time,
}

#[derive(uniffi::Enum)]
pub enum GarminProblem {
    Offline,
    KeyRejected,
    NotAnswering,
    /// Garmin does not answer for some kinds of data; the others are up to date.
    SomeMissing,
    /// Nothing is asked before `until`, in UTC milliseconds.
    TooManyRequests {
        until: i64,
    },
}

#[derive(uniffi::Enum)]
pub enum GarminImport {
    NotBegun,
    Reached { day: Date },
    Done,
}

#[derive(uniffi::Enum)]
pub enum GarminKeyHint {
    Rejected,
    Expired,
    /// 0 on the last day.
    Expires {
        days: u32,
    },
}

/// One key's access to Garmin, for one [`Hugin::sync_garmin`] or [`Hugin::import_garmin`].
#[derive(uniffi::Object)]
pub struct GarminClient {
    client: Mutex<Client>,
}

#[uniffi::export]
impl GarminClient {
    #[uniffi::constructor]
    pub fn new(key: String, token: Option<GarminToken>) -> Arc<Self> {
        let token = token.map(|t| garmin::Token {
            jwt: t.jwt,
            expires_at: t.expires_at,
        });
        let client = Client::new(&key, token, now(), pause);
        Arc::new(Self {
            client: Mutex::new(client),
        })
    }

    /// The token to store in place of the one before, also after a failure; none deletes it.
    pub fn token(&self) -> Option<GarminToken> {
        self.client().token().cloned().map(Into::into)
    }
}

impl GarminClient {
    fn client(&self) -> MutexGuard<'_, Client> {
        self.client.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A sync is `sync_garmin`, then `import_garmin` while it returns true. These and
/// `check_garmin_key` take as long as Garmin does, but leave the database free meanwhile.
#[uniffi::export]
impl Hugin {
    pub fn garmin_status(&self, today: Date) -> Result<GarminStatus, BridgeError> {
        let status = self.read_garmin_status(today)?;
        Ok(GarminStatus {
            synced_at: status.synced_at,
            problem: status.failure.map(|failure| match failure {
                Failure::Offline => GarminProblem::Offline,
                Failure::KeyRejected => GarminProblem::KeyRejected,
                Failure::NotAnswering if status.partly => GarminProblem::SomeMissing,
                Failure::NotAnswering => GarminProblem::NotAnswering,
                Failure::TooManyRequests { until } => GarminProblem::TooManyRequests { until },
            }),
            import: match status.import {
                Import::NotBegun => GarminImport::NotBegun,
                Import::Reached(day) => GarminImport::Reached { day },
                Import::Done => GarminImport::Done,
            },
        })
    }

    /// Until when there is data of the watch, if that is long before the last sync.
    /// `utc_offset` is that of the phone at the last sync, in seconds.
    pub fn old_watch_data(&self, utc_offset: i32) -> Result<Option<WatchData>, BridgeError> {
        let offset = Offset::from_seconds(utc_offset).unwrap_or(Offset::UTC);
        let until =
            garmin::old_watch_data(self.store().conn(), offset).map_err(GarminError::from)?;
        Ok(until.map(|until| WatchData {
            day: until.date(),
            time: until.time(),
        }))
    }

    /// Why the stored key needs attention, if it does.
    pub fn garmin_key_hint(
        &self,
        expires_on: Date,
        today: Date,
    ) -> Result<Option<GarminKeyHint>, BridgeError> {
        let rejected = self.read_garmin_status(today)?.key_rejected;
        let hint = garmin::key_hint(expires_on, rejected, today);
        Ok(hint.map(|hint| match hint {
            KeyHint::Rejected => GarminKeyHint::Rejected,
            KeyHint::Expired => GarminKeyHint::Expired,
            KeyHint::Expires(days) => GarminKeyHint::Expires { days },
        }))
    }

    /// Asks Garmin whether it accepts a new key. Once it is stored, call `garmin_key_stored`.
    pub fn check_garmin_key(
        &self,
        key: String,
        validity: KeyValidity,
        today: Date,
    ) -> Result<AcceptedKey, BridgeError> {
        let _alone = self.ask_garmin()?;
        let token = garmin::check_key(&self.store, &key, today, now(), pause)?;
        Ok(AcceptedKey {
            expires_on: garmin::Validity::from(validity).expires_on(today),
            token: token.into(),
        })
    }

    pub fn garmin_key_stored(&self) -> Result<(), BridgeError> {
        Ok(garmin::key_stored(&self.store())?)
    }

    pub fn sync_garmin(
        &self,
        client: Arc<GarminClient>,
        trigger: SyncTrigger,
        today: Date,
    ) -> Result<(), BridgeError> {
        let _alone = self.ask_garmin()?;
        garmin::sync(
            &self.store,
            &mut client.client(),
            trigger.into(),
            today,
            now(),
        )?;
        Ok(())
    }

    /// Fetches the next older part of the history. Returns whether there is more.
    pub fn import_garmin(
        &self,
        client: Arc<GarminClient>,
        today: Date,
    ) -> Result<bool, BridgeError> {
        let _alone = self.ask_garmin()?;
        let import = garmin::import_step(&self.store, &mut client.client(), today, now())?;
        Ok(matches!(import, Import::Reached(_)))
    }
}

impl Hugin {
    fn read_garmin_status(&self, today: Date) -> Result<garmin::Status, GarminError> {
        Ok(garmin::status(self.store().conn(), today)?)
    }

    fn ask_garmin(&self) -> Result<MutexGuard<'_, ()>, BridgeError> {
        match self.garmin.try_lock() {
            Ok(alone) => Ok(alone),
            Err(TryLockError::Poisoned(e)) => Ok(e.into_inner()),
            Err(TryLockError::WouldBlock) => Err(BridgeError::GarminBusy),
        }
    }
}

fn pause() {
    thread::sleep(garmin::PAUSE);
}

impl From<garmin::Token> for GarminToken {
    fn from(token: garmin::Token) -> Self {
        Self {
            jwt: token.jwt,
            expires_at: token.expires_at,
        }
    }
}

impl From<KeyValidity> for garmin::Validity {
    fn from(validity: KeyValidity) -> Self {
        match validity {
            KeyValidity::Days30 => Self::Days30,
            KeyValidity::Days90 => Self::Days90,
            KeyValidity::Days180 => Self::Days180,
            KeyValidity::Year => Self::Year,
        }
    }
}

impl From<SyncTrigger> for garmin::Trigger {
    fn from(trigger: SyncTrigger) -> Self {
        match trigger {
            SyncTrigger::Button => Self::Button,
            SyncTrigger::AppOpened => Self::AppOpened,
            SyncTrigger::Background => Self::Background,
        }
    }
}

impl From<GarminError> for BridgeError {
    fn from(e: GarminError) -> Self {
        match e {
            GarminError::Sqlite(e) => Self::Store(e.to_string()),
            GarminError::Failed(failure) => match failure {
                Failure::Offline => Self::GarminOffline,
                Failure::KeyRejected => Self::GarminKeyRejected,
                Failure::NotAnswering => Self::GarminNotAnswering,
                Failure::TooManyRequests { until } => Self::GarminTooManyRequests { until },
            },
        }
    }
}
