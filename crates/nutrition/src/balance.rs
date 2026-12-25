//! What a day has of its target: eaten, with the plate, and left.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

use crate::days::Counted;
use crate::expenditure::monday;
use crate::food::FoodError;
use crate::log::{self, Place, Totals};
use crate::plan::{self, TargetError};
use crate::plate::{self, Plate};
use crate::target::Target;
use crate::training;

/// From this share of the target on, a day is clearly over it.
const CLEARLY_OVER: f64 = 1.1;

/// A day with what is on the plate for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Balance {
    pub eaten: Totals,
    /// None if nothing on the plate is for this day.
    pub plate: Option<Totals>,
    /// None before the first goal.
    pub target: Option<Target>,
}

/// The kcal or one macro of a day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub target: u32,
    pub eaten: f64,
    /// Below 0 when more was eaten.
    pub left: i32,
    /// The same with the plate, None without one for this day.
    pub left_after: Option<i32>,
    pub bar: Bar,
}

/// The kcal of a day while an amount is typed, which is in the tone of the plate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typing {
    /// After all of it. Below 0 when it is more.
    pub left: i32,
    pub bar: Bar,
}

/// The parts of a bar from its start on, of its whole length 1. What is over the target makes the
/// scale longer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub eaten: f64,
    pub plate: f64,
    /// Eaten beyond the target.
    pub over: f64,
    /// On the plate beyond the target.
    pub plate_over: f64,
    /// Where the target is, 1 while nothing is over it.
    pub target: f64,
}

impl Bar {
    fn new(target: f64, eaten: f64, plate: f64) -> Self {
        let full = target.max(eaten + plate);
        let part = |amount: f64| {
            if full > 0.0 {
                amount.max(0.0) / full
            } else {
                0.0
            }
        };
        let left = (target - eaten).max(0.0);
        Self {
            eaten: part(eaten.min(target)),
            plate: part(plate.min(left)),
            over: part(eaten - target),
            plate_over: part(plate - left),
            target: if full > 0.0 { target / full } else { 1.0 },
        }
    }
}

impl Balance {
    /// `open` is where a plate belongs that has no meal of its own yet.
    pub fn of(store: &Store, day: Date, plate: &Plate, open: Place) -> Result<Self, TargetError> {
        let nothing = Totals::of(&[]);
        let is_for_day = !plate.is_empty() && plate.place.unwrap_or(open).day == day;
        Ok(Self {
            eaten: log::summary(store, day)?.unwrap_or(nothing),
            plate: is_for_day.then_some(plate.totals),
            target: target(store, day)?,
        })
    }

    pub fn kcal(&self) -> Option<Part> {
        self.part(|t| t.kcal, |t| t.kcal)
    }

    /// Protein, carbs and fat.
    pub fn macros(&self) -> Option<[Part; 3]> {
        Some([
            self.part(|t| t.protein, |t| t.protein)?,
            self.part(|t| t.carbs, |t| t.carbs)?,
            self.part(|t| t.fat, |t| t.fat)?,
        ])
    }

    fn part(&self, target: fn(&Target) -> u32, value: fn(&Totals) -> f64) -> Option<Part> {
        let target = target(self.target.as_ref()?);
        let (eaten, plate) = (value(&self.eaten), self.plate.as_ref().map(value));
        Some(Part {
            target,
            eaten,
            left: left(target, eaten),
            left_after: plate.map(|plate| left(target, eaten + plate)),
            bar: Bar::new(f64::from(target), eaten, plate.unwrap_or(0.0)),
        })
    }

    /// The kcal left after eating `kcal` more, with the plate taken off.
    pub fn leaves(&self, kcal: f64) -> Option<i32> {
        Some(self.with(kcal, 0.0)?.left)
    }

    /// The kcal left and the bar of the day with `kcal` more on the plate and `eaten` more logged.
    pub fn with(&self, kcal: f64, eaten: f64) -> Option<Typing> {
        let target = self.target?.kcal;
        let eaten = self.eaten.kcal + eaten;
        let plate = self.plate.map_or(0.0, |plate| plate.kcal) + kcal;
        Some(Typing {
            left: left(target, eaten + plate),
            bar: Bar::new(f64::from(target), eaten, plate),
        })
    }
}

/// The kcal of the day of `balance` with `kcal` of a food, which can take the place of an entry on
/// the plate, also in a dish, or in the log.
pub fn typing(
    store: &Store,
    balance: &Balance,
    plate: &Plate,
    kcal: f64,
    replaces: Option<&str>,
) -> Result<Option<Typing>, FoodError> {
    let Some(id) = replaces else {
        return Ok(balance.with(kcal, 0.0));
    };
    let is_it = |entry: &&plate::Entry| entry.id == id;
    let of_dish = plate.dishes.iter().find_map(|dish| {
        let entry = dish.entries.iter().find(is_it)?;
        Some((entry.values().kcal, dish.share()))
    });
    if let Some((before, share)) = of_dish {
        return Ok(balance.with((kcal - before) * share, 0.0));
    }
    if let Some(entry) = plate.entries.iter().find(is_it) {
        return Ok(balance.with(kcal - entry.values().kcal, 0.0));
    }
    let logged = log::one(store.conn(), id)?;
    let before = logged.map_or(0.0, |entry| entry.values().kcal);
    Ok(balance.with(kcal, -before))
}

/// Rounded once, not each part.
fn left(target: u32, eaten: f64) -> i32 {
    target as i32 - eaten.round() as i32
}

/// None before the first goal.
pub fn target(store: &Store, day: Date) -> Result<Option<Target>, TargetError> {
    let Some(basis) = plan::basis(store.conn(), day)? else {
        return Ok(None);
    };
    let training = training::kcal(store.conn(), day)?;
    Ok(Some(basis.with_training(day.weekday(), training)))
}

/// What to say on a day clearly over its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeekSoFar {
    /// The mean of the finished days that count and today against their targets, in kcal a day.
    /// Below 0 when less was eaten.
    pub over: i32,
    /// The target of tomorrow. None on a Sunday when calories follow training: those of the next
    /// week are worked out on its Monday.
    pub tomorrow: Option<u32>,
}

/// None unless `today` is clearly over its target.
pub fn week_so_far(store: &Store, today: Date) -> Result<Option<WeekSoFar>, TargetError> {
    let Some(target) = target(store, today)? else {
        return Ok(None);
    };
    let eaten = log::summary(store, today)?.map_or(0.0, |totals| totals.kcal);
    if eaten < f64::from(target.kcal) * CLEARLY_OVER {
        return Ok(None);
    }
    let mut over = vec![eaten - f64::from(target.kcal)];
    for day in Counted::load(store)?.between(monday(today), today) {
        if let Some(target) = self::target(store, day)? {
            let eaten = crate::days::kcal(store, day)?;
            over.push(eaten - f64::from(target.kcal));
        }
    }
    let is_unknown = today.weekday() == Weekday::Sunday && training::follows(store)? == Some(true);
    let tomorrow = self::target(store, today.saturating_add(1.day()))?;
    Ok(Some(WeekSoFar {
        over: (over.iter().sum::<f64>() / over.len() as f64).round() as i32,
        tomorrow: tomorrow.filter(|_| !is_unknown).map(|target| target.kcal),
    }))
}

/// A day that moving entries changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovedDay {
    pub day: Date,
    pub target: Option<u32>,
    pub kcal_now: f64,
    pub kcal_then: f64,
}

/// What moving a meal does to the days, the earlier one first. One day if it stays the same.
pub fn moving(store: &Store, from: Place, to: Place) -> Result<Vec<MovedDay>, TargetError> {
    let entries = log::of_meal(store.conn(), from)?;
    let moved = entries.iter().map(|entry| entry.values().kcal);
    let moved = moved.fold(0.0, |sum, kcal| sum + kcal);
    let mut days = vec![(from.day, -moved), (to.day, moved)];
    if from.day == to.day {
        days = vec![(from.day, 0.0)];
    }
    days.sort_by_key(|(day, _)| *day);
    let days = days.into_iter().map(|(day, change)| {
        let kcal = log::summary(store, day)?.map_or(0.0, |totals| totals.kcal);
        Ok::<_, FoodError>((day, kcal, (kcal + change).max(0.0)))
    });
    days.map(|day| {
        let (day, kcal_now, kcal_then) = day?;
        Ok(MovedDay {
            day,
            target: target(store, day)?.map(|target| target.kcal),
            kcal_now,
            kcal_then,
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days::Mark;
    use crate::fixture::{Fixture, day};
    use crate::log::Meal;
    use crate::plate;
    use crate::target::{Choice, Goal};

    fn place(n: i32, meal: Meal) -> Place {
        Place { day: day(n), meal }
    }

    #[test]
    fn a_bar_shows_the_plate_and_what_is_over() {
        let bar = |eaten, plate| {
            let bar = Bar::new(100.0, eaten, plate);
            [bar.eaten, bar.plate, bar.over, bar.plate_over, bar.target]
        };
        assert_eq!(bar(40.0, 10.0), [0.4, 0.1, 0.0, 0.0, 1.0]);
        assert_eq!(bar(80.0, 45.0), [0.64, 0.16, 0.0, 0.2, 0.8]);
        assert_eq!(bar(160.0, 40.0), [0.5, 0.0, 0.3, 0.2, 0.5]);
        assert_eq!(bar(0.0, 0.0), [0.0, 0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_plate_counts_for_its_own_day() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Hold));
        f.eat(0, 2000.4);
        let bun = f.food("Bun", 300.4);
        plate::add(
            &f.store,
            uuid::Uuid::now_v7(),
            1,
            &bun,
            &crate::fixture::portion(),
        )
        .unwrap();
        let plate = plate::read(&f.store).unwrap();
        let of = |n, open| Balance::of(&f.store, day(n), &plate, open).unwrap();
        let today = of(0, place(0, Meal::Dinner));
        let kcal = today.kcal().unwrap();
        assert_eq!((kcal.target, kcal.left), (2400, 400));
        assert_eq!((kcal.left_after, today.leaves(100.0)), (Some(99), Some(-1)));
        let other = of(0, place(1, Meal::Breakfast));
        assert_eq!(other.kcal().unwrap().left_after, None);
        assert_eq!(other.leaves(100.0), Some(300));
        let id = plate.entries[0].id.as_str();
        // Two buns in place of one.
        let typed = |kcal, id| {
            let typed = typing(&f.store, &today, &plate, kcal, Some(id));
            typed.unwrap().unwrap()
        };
        assert_eq!(typed(600.8, id).left, -201);
        // Half of what was eaten, which is the plate then.
        let logged = log::day(&f.store, day(0)).unwrap().meals;
        let logged = logged.iter().find_map(|meal| meal.entries.first()).unwrap();
        let typed = typed(1000.0, &logged.id);
        assert_eq!((typed.left, typed.bar.eaten), (1100, 0.0));
    }

    #[test]
    fn a_day_clearly_over_names_the_mean_of_the_week() {
        let f = Fixture::new(2000.0);
        f.weigh(0, 80.0);
        f.choose(
            0,
            Choice {
                higher_days: vec![Weekday::Friday],
                higher_percent: 10,
                ..Choice::new(Goal::Hold)
            },
        );
        let target = |n| target(&f.store, day(n)).unwrap().unwrap().kcal;
        f.eat(0, f64::from(target(0)) + 100.0);
        // Tuesday is empty and Wednesday has gaps: neither counts.
        f.eat(2, 200.0);
        f.mark(2, Mark::Incomplete);
        let said = || week_so_far(&f.store, day(3)).unwrap();
        f.eat(3, f64::from(target(3)) * 1.09);
        assert_eq!(said(), None);
        f.eat(3, 400.0);
        let today = f64::from(target(3)) * 0.09 + 400.0;
        let week = WeekSoFar {
            over: ((100.0 + today) / 2.0).round() as i32,
            tomorrow: Some(target(4)),
        };
        assert_eq!(said(), Some(week));
        assert!(target(4) > target(3));
        // A new week starts over.
        f.eat(7, 4000.0);
        let monday = week_so_far(&f.store, day(7)).unwrap().unwrap();
        assert_eq!(monday.over, 4000 - target(7) as i32);
    }

    #[test]
    fn moving_a_meal_shows_both_days() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Hold));
        f.eat(0, 1000.0);
        f.eat(1, 500.0);
        let days = |to| {
            let days = moving(&f.store, place(1, Meal::Lunch), to)
                .unwrap()
                .into_iter();
            days.map(|d| (d.day, d.kcal_now, d.kcal_then))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            days(place(0, Meal::Dinner)),
            [(day(0), 1000.0, 1500.0), (day(1), 500.0, 0.0)]
        );
        assert_eq!(days(place(1, Meal::Dinner)), [(day(1), 500.0, 500.0)]);
    }
}
