//! What the tests of this crate share.

use hugin_store::{Store, metric};
use jiff::civil::{Date, date};
use uuid::Uuid;

use crate::{Pain, Part, set_pain, set_rating};

pub const TODAY: Date = date(2026, 12, 20);

/// The id of a tag to start with.
pub const ALCOHOL: &str = "01900000-0000-7000-8000-000000000001";

pub fn store() -> Store {
    Store::open_in_memory(&[metric::MIGRATIONS, crate::MIGRATIONS]).unwrap()
}

pub fn rated(store: &Store, day: Date, part: Part, rating: u8) {
    set_rating(store, Uuid::now_v7(), 1, TODAY, day, part, rating).unwrap();
}

pub fn hurting(store: &Store, day: Date, pain: Pain) {
    set_pain(store, Uuid::now_v7(), 1, TODAY, day, pain).unwrap();
}

pub fn publish(store: &Store, day: Date, key: &str, value: u32) {
    metric::publish(store.conn(), day, key, Some(f64::from(value))).unwrap();
}
