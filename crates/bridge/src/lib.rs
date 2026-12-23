//! The bridge between the app and the Rust core: one [`Hugin`] object with records shaped for
//! the screens. The only crate Kotlin sees, and the only one that knows every module.

// The UniFFI scaffolding is generated unsafe code.
#![allow(unsafe_code)]

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hugin_store::{Migrations, Store, StoreError};

uniffi::setup_scaffolding!();

const MODULES: [Migrations; 3] = [
    hugin_garmin::MIGRATIONS,
    hugin_nutrition::MIGRATIONS,
    hugin_habits::MIGRATIONS,
];

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BridgeError {
    #[error("{0}")]
    Store(String),
}

impl From<StoreError> for BridgeError {
    fn from(e: StoreError) -> Self {
        Self::Store(e.to_string())
    }
}

#[derive(uniffi::Record)]
pub struct ModuleStatus {
    pub name: String,
    pub schema_step: u32,
}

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

    /// The modules of the core with their schema step. The walking skeleton's one screen.
    pub fn status(&self) -> Result<Vec<ModuleStatus>, BridgeError> {
        let store = self.store();
        MODULES
            .iter()
            .map(|m| {
                Ok(ModuleStatus {
                    name: m.module.to_owned(),
                    schema_step: store.step(m.module)?,
                })
            })
            .collect()
    }
}

impl Hugin {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
