//! What the tests of this crate share.

use hugin_store::Store;
use jiff::civil::Date;
use uuid::Uuid;

use crate::{DateDraft, DateKind, Kind, WeekDraft, WorkoutDraft, save_date, save_week};

pub fn store() -> Store {
    Store::open_in_memory(&[crate::MIGRATIONS]).unwrap()
}

pub fn add_weeks(store: &Store, mondays: &[Date]) {
    for monday in mondays {
        save_week(store, Uuid::now_v7(), 1, *monday, WeekDraft::default()).unwrap();
    }
}

pub fn workout(day: Date, kind: Kind) -> WorkoutDraft {
    WorkoutDraft {
        day,
        kind,
        is_hard: false,
        minutes: None,
        distance: None,
        climb: None,
        note: None,
    }
}

pub fn add_workout(store: &Store, draft: WorkoutDraft) -> String {
    let id = Uuid::now_v7().to_string();
    crate::save_workout(store, &id, 1, draft).unwrap();
    id
}

pub fn add_date(store: &Store, name: &str, kind: DateKind, first_day: Date, last_day: Date) {
    let draft = DateDraft {
        name: name.to_owned(),
        first_day,
        last_day,
        kind,
        note: None,
    };
    save_date(store, &Uuid::now_v7().to_string(), 1, draft).unwrap();
}
