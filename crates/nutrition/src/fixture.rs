//! What the tests of the targets share.

use std::ops::Range;

use hugin_store::{Store, metric, setting};
use jiff::ToSpan;
use jiff::civil::{Date, date};
use uuid::Uuid;

use crate::days::Mark;
use crate::food::{Amount, Base, Draft, FoodId, Values};
use crate::log::{self, Meal, New};
use crate::plan::{self, TargetError};
use crate::target::{Choice, Goal};
use crate::{days, expenditure, food, weight};

/// Day 0 and every seventh day are Mondays.
pub fn day(n: i32) -> Date {
    date(2026, 3, 2).saturating_add(n.days())
}

/// One portion of a food.
pub fn portion() -> Amount {
    Amount {
        quantity: 1.0,
        portion: None,
    }
}

pub struct Fixture {
    pub store: Store,
}

impl Fixture {
    pub fn empty_store() -> Self {
        let modules = [metric::MIGRATIONS, setting::MIGRATIONS, crate::MIGRATIONS];
        Self {
            store: Store::open_in_memory(&modules).unwrap(),
        }
    }

    /// With an expenditure typed on day 0.
    pub fn new(expenditure: f64) -> Self {
        let f = Self::empty_store();
        plan::set_expenditure(&f.store, Uuid::now_v7, 1, day(0), expenditure).unwrap();
        f
    }

    /// Day 21 is the Monday of the check worked out in `expenditure`: it goes from 2400 to
    /// 2337.857 kcal and the trend from 80 to 79.9 kg. The target is 1960 kcal, and 1900 are
    /// proposed.
    pub fn checked() -> Self {
        let f = Self::new(2400.0);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Lose(0.5)));
        f.weigh_daily(1..20, 80.0);
        f.weigh(20, 79.0);
        f.eat_daily(6..12, 2100.0);
        f.eat_daily(14..20, 2300.0);
        f.catch_up(21);
        f
    }

    pub fn weigh(&self, n: i32, kg: f64) {
        weight::save(&self.store, Uuid::now_v7(), 1, day(n), day(n), kg).unwrap();
    }

    pub fn weigh_daily(&self, days: Range<i32>, kg: f64) {
        days.for_each(|n| self.weigh(n, kg));
    }

    /// With `kcal` in a portion and nothing else.
    pub fn food(&self, name: &str, kcal: f64) -> FoodId {
        let draft = Draft {
            name: name.to_owned(),
            base: Base::Portion,
            values: Values {
                kcal,
                protein: 0.0,
                carbs: 0.0,
                fat: 0.0,
                fibre: None,
                sugar: None,
                salt: None,
            },
        };
        food::create(&self.store, Uuid::now_v7(), 1, &draft).unwrap()
    }

    pub fn eat(&self, n: i32, kcal: f64) {
        let new = New {
            day: day(n),
            meal: Meal::Lunch,
            food: self.food("Food", kcal),
            amount: portion(),
        };
        log::add(&self.store, Uuid::now_v7(), 1, day(n), &new).unwrap();
    }

    pub fn eat_daily(&self, days: Range<i32>, kcal: f64) {
        days.for_each(|n| self.eat(n, kcal));
    }

    pub fn empty(&self, n: i32) {
        for entry in log::of_day(self.store.conn(), day(n)).unwrap() {
            log::delete(&self.store, 1, &entry.id).unwrap();
        }
    }

    pub fn mark(&self, n: i32, mark: Mark) {
        days::mark(&self.store, Uuid::now_v7(), 1, day(n), day(n), mark).unwrap();
    }

    pub fn try_choose(&self, today: i32, choice: Choice) -> Result<(), TargetError> {
        plan::choose(&self.store, Uuid::now_v7, 1, day(today), choice)
    }

    pub fn choose(&self, today: i32, choice: Choice) {
        self.try_choose(today, choice).unwrap();
    }

    pub fn catch_up(&self, today: i32) {
        expenditure::catch_up(&self.store, Uuid::now_v7, 1, day(today)).unwrap();
    }

    pub fn expenditure(&self, n: i32) -> f64 {
        let latest = expenditure::latest(self.store.conn(), day(n)).unwrap();
        latest.unwrap().kcal
    }
}
