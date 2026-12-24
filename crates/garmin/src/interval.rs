//! How often Garmin is synced in the background.

use hugin_store::{Store, StoreError, setting};

/// In hours, 0 for never.
pub const INTERVALS: [u32; 5] = [0, 1, 3, 6, 12];

pub const DEFAULT_INTERVAL: u32 = 3;

const KEY: &str = "garmin_interval";

/// One of [`INTERVALS`].
pub fn interval(store: &Store) -> Result<u32, StoreError> {
    let hours = setting::read(store.conn(), KEY, |hours| {
        hours.parse().ok().filter(|hours| INTERVALS.contains(hours))
    })?;
    Ok(hours.unwrap_or(DEFAULT_INTERVAL))
}

pub fn set_interval(store: &Store, hours: u32) -> Result<(), StoreError> {
    setting::write(store.conn(), KEY, &hours.to_string())
}
