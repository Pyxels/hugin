//! What the tests of this crate share.

use hugin_store::{Store, metric};
use jiff::civil::Date;
use uuid::Uuid;

use crate::view::Row;
use crate::{
    Draft, HabitError, Icon, Kind, Schedule, clear, complete, create, day, set_amount, update,
};

pub fn pages(target: u32) -> Kind {
    Kind::Count {
        target,
        unit: "pages".to_owned(),
    }
}

pub fn draft(kind: Kind, schedule: Schedule) -> Draft {
    Draft {
        name: "Read".to_owned(),
        icon: Icon::Book,
        kind,
        schedule,
        source: None,
    }
}

/// One habit in its own database. Its days are numbers, which `date` turns into dates; they are
/// changed on day 99.
pub struct Fixture {
    pub store: Store,
    pub id: String,
    pub date: fn(i32) -> Date,
}

impl Fixture {
    pub fn new(date: fn(i32) -> Date, created: i32, kind: Kind, schedule: Schedule) -> Self {
        Self::with(date, created, draft(kind, schedule), false)
    }

    pub fn with(date: fn(i32) -> Date, created: i32, draft: Draft, count_earlier: bool) -> Self {
        let store = Store::open_in_memory(&[metric::MIGRATIONS, crate::MIGRATIONS]).unwrap();
        let today = date(created);
        create(&store, Uuid::now_v7, 1, today, draft, count_earlier).unwrap();
        let id = crate::history::all(store.conn()).unwrap().remove(0).id;
        Self { store, id, date }
    }

    pub fn tick(&self, days: &[i32]) {
        let today = (self.date)(99);
        for n in days {
            let day = (self.date)(*n);
            complete(&self.store, Uuid::now_v7, 1, today, &self.id, day).unwrap();
        }
    }

    pub fn clear(&self, n: i32) {
        let (today, day) = ((self.date)(99), (self.date)(n));
        clear(&self.store, Uuid::now_v7, 1, today, &self.id, day).unwrap();
    }

    pub fn amount(&self, n: i32, amount: u32) -> Result<(), HabitError> {
        let (today, day) = ((self.date)(99), (self.date)(n));
        set_amount(&self.store, Uuid::now_v7, 1, today, &self.id, day, amount)
    }

    pub fn change(&self, today: i32, kind: Kind, schedule: Schedule) {
        let (today, draft) = ((self.date)(today), draft(kind, schedule));
        update(&self.store, Uuid::now_v7, 1, today, &self.id, draft).unwrap();
    }

    pub fn row(&self, n: i32, today: i32) -> Row {
        let mut day = day(&self.store, (self.date)(n), (self.date)(today)).unwrap();
        day.due.append(&mut day.not_due);
        day.due.remove(0)
    }
}
