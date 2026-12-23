//! The bridge between the app and the Rust core: one [`Hugin`] object with records shaped for
//! the screens. The only crate Kotlin sees, and the only one that knows every module.

// The UniFFI scaffolding is generated unsafe code.
#![allow(unsafe_code)]

mod habits;
mod weight;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hugin_store::{Migrations, Store, StoreError};
use jiff::Timestamp;
use jiff::civil::{Date, Weekday};

uniffi::setup_scaffolding!();

// A day is a `java.time.LocalDate` in Kotlin (uniffi.toml).
uniffi::custom_type!(Date, String, {
    remote,
    lower: |day| day.to_string(),
    try_lift: |day| Ok(day.parse()?),
});

// A weekday is a `java.time.DayOfWeek` in Kotlin, numbered the same way.
uniffi::custom_type!(Weekday, i8, {
    remote,
    lower: |day| day.to_monday_one_offset(),
    try_lift: |day| Ok(Weekday::from_monday_one_offset(day)?),
});

const MODULES: [Migrations; 3] = [
    hugin_garmin::MIGRATIONS,
    hugin_nutrition::MIGRATIONS,
    hugin_habits::MIGRATIONS,
];

/// What went wrong, for the screen to say in its own words.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BridgeError {
    #[error("{0}")]
    Store(String),
    #[error("the weight is out of range")]
    WeightOutOfRange,
    #[error("the day is in the future")]
    FutureDay,
    #[error("the habit has no name")]
    HabitNameMissing,
    #[error("the habit has no unit")]
    HabitUnitMissing,
    #[error("the habit has no weekday")]
    HabitNoWeekday,
    #[error("the number is not between {low} and {high}")]
    HabitNumberOutOfRange { low: u32, high: u32 },
}

impl From<StoreError> for BridgeError {
    fn from(e: StoreError) -> Self {
        Self::Store(e.to_string())
    }
}

/// The core. Its methods are in one file per feature.
#[derive(uniffi::Object)]
pub struct Hugin {
    store: Mutex<Store>,
}

#[uniffi::export]
impl Hugin {
    /// Opens the database at `db_path`, creating and migrating it as needed.
    #[uniffi::constructor]
    pub fn open(db_path: String) -> Result<Arc<Self>, BridgeError> {
        let store = Store::open(Path::new(&db_path), &MODULES)?;
        Ok(Arc::new(Self {
            store: Mutex::new(store),
        }))
    }
}

impl Hugin {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// UTC milliseconds.
fn now() -> i64 {
    Timestamp::now().as_millisecond()
}
