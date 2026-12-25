//! The last different meals, to eat again.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::balance::Balance;
use crate::food::{FoodError, FoodId, key};
use crate::log::{self, Entry, Meal, MealLog, Place};
use crate::plan::TargetError;
use crate::plate::Plate;
use crate::recipe::Ingredient;
use crate::search::{self, Found, Query};
use crate::weight::days_between;

/// How far back meals are offered.
const DAYS: i32 = 60;

/// Foods with a smaller part of the kcal of a meal do not make it another one, such as a coffee.
const LEAST_SHARE: f64 = 0.1;

/// The most meals a search shows before the foods.
const FOUND: usize = 3;

/// The most foods a meal is named by.
const NAMED: usize = 3;

/// The names of the largest foods, by kcal and each once, and how many there are more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub names: Vec<String>,
    pub more: u32,
}

impl Names {
    /// Of the names and kcal of the foods.
    pub fn of<'a>(foods: impl IntoIterator<Item = (&'a str, f64)>) -> Self {
        let mut sums: Vec<(&str, f64)> = Vec::new();
        for (name, kcal) in foods {
            match sums.iter_mut().find(|(other, _)| *other == name) {
                Some((_, sum)) => *sum += kcal,
                None => sums.push((name, kcal)),
            }
        }
        // Equal ones stay in their order.
        sums.sort_by(|a, b| b.1.total_cmp(&a.1));
        let names = sums.iter().take(NAMED);
        Self {
            names: names.map(|(name, _)| (*name).to_owned()).collect(),
            more: sums.len().saturating_sub(NAMED) as u32,
        }
    }

    pub fn of_entries(entries: &[Entry]) -> Self {
        Self::of(entries.iter().map(|e| (&*e.food.name, e.values().kcal)))
    }
}

/// A meal, or a single food, as it was logged the last time.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub place: Place,
    /// Whether that is another meal than the one it is offered for.
    pub is_other_meal: bool,
    /// For [`crate::plate::Adding::Logged`].
    pub entries: Vec<String>,
    pub names: Names,
    /// None for a meal.
    pub single: Option<Ingredient>,
    pub kcal: f64,
    pub protein: f64,
}

impl Offer {
    fn new(entries: &[Entry], single: bool, asked: Meal) -> Option<Self> {
        let first = entries.first()?;
        let sum = |value: fn(&Entry) -> f64| entries.iter().map(value).fold(0.0, |a, b| a + b);
        Some(Self {
            place: Place {
                day: first.day,
                meal: first.meal,
            },
            is_other_meal: first.meal != asked,
            entries: entries.iter().map(|entry| entry.id.clone()).collect(),
            names: Names::of_entries(entries),
            single: single.then(|| Ingredient {
                food: first.food.clone(),
                amount: first.amount.clone(),
            }),
            kcal: sum(|entry| entry.values().kcal),
            protein: sum(|entry| entry.values().protein),
        })
    }

    pub fn when(&self, day: Date, today: Date) -> When {
        match days_between(self.place.day, day) {
            0 => When::SameDay,
            1 if day == today => When::Yesterday,
            1 => When::DayBefore,
            2..=6 => When::Weekday,
            _ => When::Date,
        }
    }

    /// Whether it is the meal of the day before, not another one or a single food.
    pub fn is_same(&self, when: When) -> bool {
        let is_day_before = matches!(when, When::Yesterday | When::DayBefore);
        is_day_before && !self.is_other_meal && self.single.is_none()
    }
}

/// How an offer names its day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Another meal of the day that is shown.
    SameDay,
    Yesterday,
    /// The day before the one that is shown, which is not today.
    DayBefore,
    /// In the last week.
    Weekday,
    Date,
}

/// The meals of a day on Food.
#[derive(Debug, PartialEq)]
pub struct Screen {
    /// The meal to log now, None on another day, once it is logged, and while the plate is a card.
    pub open: Option<Meal>,
    /// Whether the plate stands in the place of the open meal, else in a row above it.
    pub is_plate_card: bool,
    /// The others, in the order of the day. One that is only on the card is not among them.
    pub lines: Vec<Line>,
}

#[derive(Debug, PartialEq)]
pub struct Line {
    pub log: MealLog,
    pub names: Names,
    pub is_unfolded: bool,
}

/// `clock` is the meal of the time.
pub fn screen(meals: [MealLog; 4], day: Date, plate: &Plate, clock: Place) -> Screen {
    let is_empty = |meal| meals.iter().any(|m| m.meal == meal && m.entries.is_empty());
    let open = Some(clock.meal).filter(|meal| clock.day == day && is_empty(*meal));
    let waits = plate.place.unwrap_or(clock);
    let is_plate_card =
        !plate.is_empty() && waits.day == day && open.is_none_or(|open| open == waits.meal);
    let open = open.filter(|_| !is_plate_card);
    // The ids are UUIDv7: the highest is the latest.
    let latest = |log: &MealLog| log.entries.iter().map(|e| e.id.clone()).max();
    let last = meals.iter().filter_map(latest).max();
    let last = last.filter(|_| plate.is_empty());
    let mut lines: Vec<Line> = Vec::new();
    for log in meals {
        let is_on_card = is_plate_card && log.meal == waits.meal && log.entries.is_empty();
        if open != Some(log.meal) && !is_on_card {
            lines.push(Line {
                names: Names::of_entries(&log.entries),
                is_unfolded: last.is_some() && latest(&log) == last,
                log,
            });
        }
    }
    lines.sort_by_key(|line| Meal::OF_DAY.iter().position(|meal| *meal == line.log.meal));
    Screen {
        open,
        is_plate_card,
        lines,
    }
}

/// The last different meals for a meal, the latest first.
#[derive(Debug, PartialEq)]
pub struct Offers {
    pub offers: Vec<Offer>,
    /// Whether there are meals beyond these.
    pub has_more: bool,
}

/// What `place` had before, at most `most`. Snacks are single foods, and too few of either are filled
/// up with the last single foods of any meal.
pub fn last(store: &Store, place: Place, most: usize) -> Result<Offers, FoodError> {
    let past = Past::load(store, place)?;
    let mut offers = if place.meal == Meal::Snacks {
        let of_snacks = past.entries.iter().filter(|e| e.meal == Meal::Snacks);
        singles(of_snacks, &mut HashSet::new(), place.meal)
    } else {
        past.meals(place.meal)
    };
    let has_more = offers.len() > most;
    offers.truncate(most);
    if offers.len() < most {
        let ids: HashSet<&String> = offers.iter().flat_map(|offer| &offer.entries).collect();
        let offered = past.entries.iter().filter(|e| ids.contains(&e.id));
        let mut offered = offered.map(|entry| key(&entry.food)).collect();
        // What was eaten earlier that day is hardly eaten again at once.
        let before = past.entries.iter().filter(|e| e.day < place.day);
        let mut fill = singles(before, &mut offered, place.meal);
        fill.truncate(most - offers.len());
        offers.extend(fill);
    }
    Ok(Offers { offers, has_more })
}

/// What to eat at `clock`, the meal of the time, and the kcal it leaves of the day it is logged to.
/// None once that meal is logged or while something is on the plate.
pub fn next(
    store: &Store,
    clock: Place,
    plate: &Plate,
) -> Result<Option<(Offer, Option<i32>)>, TargetError> {
    if !plate.is_empty() || !log::is_empty(store, clock)? {
        return Ok(None);
    }
    let Some(offer) = last(store, clock, 1)?.offers.pop() else {
        return Ok(None);
    };
    let leaves = Balance::of(store, clock.day, plate, clock)?.leaves(offer.kcal);
    Ok(Some((offer, leaves)))
}

/// Only whole meals, none for snacks: the single foods are listed below them.
pub fn last_meals(store: &Store, place: Place, most: usize) -> Result<Offers, FoodError> {
    if place.meal == Meal::Snacks {
        return Ok(Offers {
            offers: Vec::new(),
            has_more: false,
        });
    }
    let mut offers = Past::load(store, place)?.meals(place.meal);
    let has_more = offers.len() > most;
    offers.truncate(most);
    Ok(Offers { offers, has_more })
}

/// The last meals, whatever meal they were, in which every word of `text` is in the name of a food.
pub(crate) fn search(store: &Store, place: Place, query: &Query) -> Result<Vec<Offer>, FoodError> {
    let past = Past::load(store, place)?;
    let meals = past.different(place.meal, |entries| {
        entries[0].meal != Meal::Snacks && {
            let names = entries.iter().map(|entry| entry.food.name.as_str());
            query.is_in_all(names)
        }
    });
    Ok(meals.into_iter().take(FOUND).collect())
}

/// Every food logged before that can be logged again, with its last amount: first those logged most
/// often at this meal, then the latest.
pub fn often(store: &Store, place: Place) -> Result<Vec<Found>, FoodError> {
    let past = Past::load(store, place)?;
    let mut counts: HashMap<String, u32> = HashMap::new();
    for entry in past.entries.iter().filter(|e| e.meal == place.meal) {
        *counts.entry(key(&entry.food)).or_default() += 1;
    }
    let mut foods = search::search(store, "")?;
    let count = |found: &Found| counts.get(&key(&found.food)).copied().unwrap_or(0);
    foods.sort_by_cached_key(|found| std::cmp::Reverse(count(found)));
    Ok(foods)
}

/// The log of the days before `place` and the other meals of its day.
struct Past {
    entries: Vec<Entry>,
    /// What was eaten with those that are dishes, by their ids.
    of_dishes: HashMap<String, Vec<Ingredient>>,
}

impl Past {
    fn load(store: &Store, place: Place) -> Result<Self, FoodError> {
        let start = place.day.saturating_sub(DAYS.days());
        let mut entries = log::between(store.conn(), start, place.day)?;
        entries.retain(|entry| (entry.day, entry.meal) != (place.day, place.meal));
        let dishes = entries.iter().filter(|entry| is_dish(entry));
        let of_dishes = dishes.map(|e| Ok((e.id.clone(), log::foods(store.conn(), e)?)));
        Ok(Self {
            of_dishes: of_dishes.collect::<Result<_, FoodError>>()?,
            entries,
        })
    }

    /// The different ones for a meal, the latest first. A dish is for lunch and for dinner.
    fn meals(&self, meal: Meal) -> Vec<Offer> {
        let is_main = |meal| matches!(meal, Meal::Lunch | Meal::Dinner);
        self.different(meal, |entries| {
            let of = entries[0].meal;
            of == meal || is_main(of) && is_main(meal) && entries.iter().any(is_dish)
        })
    }

    /// Those of the meals that fit, each once, the latest first.
    fn different(&self, asked: Meal, fits: impl Fn(&[Entry]) -> bool) -> Vec<Offer> {
        let mut meals: BTreeMap<_, Vec<Entry>> = BTreeMap::new();
        for entry in &self.entries {
            let of_day = Meal::OF_DAY.iter().position(|meal| *meal == entry.meal);
            let meal = meals.entry((entry.day, of_day)).or_default();
            meal.push(entry.clone());
        }
        let mut seen = HashSet::new();
        let latest = meals.into_values().rev().filter(|entries| fits(entries));
        let different = latest.filter(|entries| seen.insert(self.foods(entries)));
        different
            .filter_map(|e| Offer::new(&e, false, asked))
            .collect()
    }

    /// The foods that make a meal what it is, a dish as its ingredients.
    fn foods(&self, entries: &[Entry]) -> BTreeSet<String> {
        let mut kcal: BTreeMap<String, f64> = BTreeMap::new();
        for entry in entries {
            match self.of_dishes.get(&entry.id) {
                None => *kcal.entry(key(&entry.food)).or_default() += entry.values().kcal,
                Some(foods) => {
                    for Ingredient { food, amount } in foods {
                        *kcal.entry(key(food)).or_default() += food.values_of(amount).kcal;
                    }
                }
            }
        }
        let least = kcal.values().sum::<f64>() * LEAST_SHARE;
        let large = kcal.into_iter().filter(|(_, kcal)| *kcal >= least);
        large.map(|(food, _)| food).collect()
    }
}

fn is_dish(entry: &Entry) -> bool {
    matches!(entry.food.id, FoodId::Recipe(_))
}

/// Each food that is not `seen` yet with its last amount, the latest first.
fn singles<'a>(
    entries: impl DoubleEndedIterator<Item = &'a Entry>,
    seen: &mut HashSet<String>,
    asked: Meal,
) -> Vec<Offer> {
    let mut entries: Vec<&Entry> = entries.collect();
    entries.sort_by_key(|entry| entry.day);
    let latest = entries.into_iter().rev();
    let new = latest.filter(|entry| seen.insert(key(&entry.food)));
    new.filter_map(|entry| Offer::new(std::slice::from_ref(entry), true, asked))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day};
    use crate::food::{self, Amount, Base, Draft, Values};
    use crate::plate::{self, Adding, Answer, First};
    use crate::target::{Choice, Goal};
    use crate::{dish, plan, recipe};
    use uuid::Uuid;

    const TODAY: i32 = 100;

    /// Every food has 1 kcal a gram.
    struct Kitchen {
        f: Fixture,
        foods: HashMap<&'static str, FoodId>,
    }

    impl Kitchen {
        fn new() -> Self {
            let f = Fixture::empty_store();
            let foods = [
                "Oats", "Skyr", "Berries", "Bread", "Cheese", "Coffee", "Nuts",
            ];
            let foods = foods.map(|name| {
                let id = food::create(&f.store, Uuid::now_v7(), 1, &draft(name, 100.0)).unwrap();
                (name, id)
            });
            let foods = foods.into_iter().collect();
            Self { f, foods }
        }

        fn put(&self, to: Place, foods: &[(&str, f64)]) {
            for (name, grams) in foods {
                let (food, amount) = (&self.foods[name], amount(*grams));
                let adding = Adding::Food(food, &amount);
                let first = Some(First::Move);
                plate::put(&self.f.store, Uuid::now_v7, 1, day(200), to, &adding, first).unwrap();
            }
        }

        fn eat(&self, n: i32, meal: Meal, foods: &[(&str, f64)]) {
            let to = place(n, meal);
            self.put(to, foods);
            plate::log(&self.f.store, Uuid::now_v7, 1, day(200), to.day, meal).unwrap();
        }

        /// The days and names offered, as "99 Oats Skyr".
        fn last(&self, meal: Meal) -> Vec<String> {
            lines(&last(&self.f.store, place(TODAY, meal), 3).unwrap())
        }
    }

    fn lines(offers: &Offers) -> Vec<String> {
        let line = |offer: &Offer| {
            let n = days_between(day(0), offer.place.day);
            format!("{n} {}", offer.names.names.join(" "))
        };
        offers.offers.iter().map(line).collect()
    }

    fn place(n: i32, meal: Meal) -> Place {
        Place { day: day(n), meal }
    }

    fn amount(quantity: f64) -> Amount {
        let portion = None;
        Amount { quantity, portion }
    }

    fn draft(name: &str, kcal: f64) -> Draft {
        Draft {
            name: name.to_owned(),
            base: Base::Gram,
            values: Values {
                kcal,
                protein: 10.0,
                carbs: 0.0,
                fat: 0.0,
                fibre: None,
                sugar: None,
                salt: None,
            },
        }
    }

    #[test]
    fn the_same_meal_is_the_same_foods_but_for_the_small_ones() {
        let porridge = [("Oats", 200.0), ("Skyr", 100.0)];
        // Eaten the day after the porridge, and whether it is offered as another meal.
        let cases: [(&[(&str, f64)], bool); 7] = [
            (&[("Oats", 200.0), ("Skyr", 100.0)], false),
            (&[("Skyr", 300.0), ("Oats", 50.0)], false),
            // 20 of 320 kcal.
            (&[("Oats", 200.0), ("Skyr", 100.0), ("Coffee", 20.0)], false),
            // The same food twice counts as one.
            (&[("Oats", 180.0), ("Skyr", 15.0), ("Skyr", 15.0)], false),
            // Exactly a tenth.
            (&[("Oats", 180.0), ("Skyr", 90.0), ("Coffee", 30.0)], true),
            (&[("Oats", 200.0)], true),
            (&[("Oats", 200.0), ("Berries", 100.0)], true),
        ];
        for (foods, is_other) in cases {
            let k = Kitchen::new();
            k.eat(98, Meal::Breakfast, &porridge);
            k.eat(99, Meal::Breakfast, foods);
            let meals = last_meals(&k.f.store, place(TODAY, Meal::Breakfast), 3).unwrap();
            assert_eq!(meals.offers.len(), 1 + usize::from(is_other), "{foods:?}");
            // As it was the last time, with the small ones.
            assert_eq!(meals.offers[0].entries.len(), foods.len());
            assert_eq!(meals.offers[0].place, place(99, Meal::Breakfast));
        }
    }

    #[test]
    fn the_latest_of_sixty_days_come_first_each_once() {
        let k = Kitchen::new();
        let breakfast = Meal::Breakfast;
        k.eat(39, breakfast, &[("Nuts", 100.0)]);
        assert_eq!(k.last(breakfast), [""; 0]);
        k.eat(40, breakfast, &[("Cheese", 100.0), ("Bread", 200.0)]);
        k.eat(90, breakfast, &[("Berries", 100.0)]);
        k.eat(92, breakfast, &[("Oats", 100.0)]);
        // Logged later, for an earlier day.
        k.eat(91, breakfast, &[("Skyr", 100.0)]);
        k.eat(95, breakfast, &[("Berries", 200.0)]);
        k.eat(97, Meal::Lunch, &[("Coffee", 100.0)]);
        assert_eq!(k.last(breakfast), ["95 Berries", "92 Oats", "91 Skyr"]);
        // What this meal has already is not offered, nor is anything after it.
        k.eat(TODAY, breakfast, &[("Oats", 100.0)]);
        k.eat(TODAY + 1, breakfast, &[("Nuts", 100.0)]);
        assert_eq!(k.last(breakfast), ["95 Berries", "92 Oats", "91 Skyr"]);
        let of = |most| last_meals(&k.f.store, place(TODAY, breakfast), most).unwrap();
        assert_eq!((of(2).offers.len(), of(2).has_more), (2, true));
        assert_eq!(lines(&of(9))[3], "40 Bread Cheese");
        assert!(!of(4).has_more);
    }

    #[test]
    fn at_night_the_next_meal_is_measured_against_the_evening_before() {
        let k = Kitchen::new();
        plan::set_expenditure(&k.f.store, Uuid::now_v7, 1, day(0), 2000.0).unwrap();
        k.f.weigh(0, 80.0);
        k.f.choose(0, Choice::new(Goal::Hold));
        k.eat(98, Meal::Dinner, &[("Bread", 500.0)]);
        k.eat(99, Meal::Lunch, &[("Nuts", 600.0)]);
        k.eat(TODAY, Meal::Lunch, &[("Oats", 100.0)]);
        let next = |hour| {
            let clock = log::place_at(day(TODAY).at(hour, 0, 0, 0));
            let plate = plate::read(&k.f.store).unwrap();
            let next = next(&k.f.store, clock, &plate).unwrap();
            next.map(|(offer, leaves)| (offer.names.names.join(" "), leaves))
        };
        assert_eq!(next(1), Some(("Bread".into(), Some(900))));
        assert_eq!(next(20), Some(("Bread".into(), Some(1400))));
        assert_eq!(next(13), None);
        k.put(place(TODAY, Meal::Dinner), &[("Skyr", 100.0)]);
        assert_eq!(next(20), None);
    }

    #[test]
    fn too_few_meals_are_filled_up_and_snacks_are_single_foods() {
        let k = Kitchen::new();
        k.eat(98, Meal::Snacks, &[("Nuts", 30.0), ("Coffee", 5.0)]);
        k.eat(99, Meal::Lunch, &[("Bread", 200.0), ("Cheese", 50.0)]);
        k.eat(99, Meal::Snacks, &[("Coffee", 7.0)]);
        // Eaten today already: offered again tomorrow.
        k.eat(TODAY, Meal::Breakfast, &[("Oats", 100.0)]);
        assert_eq!(k.last(Meal::Snacks), ["99 Coffee", "98 Nuts", "99 Cheese"]);
        assert_eq!(
            k.last(Meal::Lunch),
            ["99 Bread Cheese", "99 Coffee", "98 Nuts"]
        );
        let snacks = last(&k.f.store, place(TODAY, Meal::Snacks), 1).unwrap();
        let single = snacks.offers[0].single.as_ref().unwrap();
        assert_eq!(
            (&*single.food.name, &single.amount),
            ("Coffee", &amount(7.0))
        );
        assert!(snacks.has_more && !snacks.offers[0].is_other_meal);
        assert_eq!(
            lines(&last_meals(&k.f.store, place(TODAY, Meal::Snacks), 9).unwrap()),
            [""; 0]
        );
        let often = often(&k.f.store, place(TODAY, Meal::Snacks)).unwrap();
        let often: Vec<&str> = often.iter().map(|found| &*found.food.name).collect();
        assert_eq!(often, ["Coffee", "Nuts", "Oats", "Cheese", "Bread"]);
    }

    #[test]
    fn a_dish_is_for_lunch_and_dinner_and_other_meals_are_not() {
        let k = Kitchen::new();
        let ingredient = |name, grams| recipe::Ingredient {
            food: food::sheet(&k.f.store, &k.foods[name])
                .unwrap()
                .unwrap()
                .food,
            amount: amount(grams),
        };
        let bowl = recipe::Draft {
            name: "Bowl".to_owned(),
            ingredients: vec![ingredient("Oats", 200.0), ingredient("Skyr", 400.0)],
            portions: 2.0,
            weight: None,
        };
        let bowl = recipe::create(&k.f.store, Uuid::now_v7(), 1, &bowl).unwrap();
        plate::add(&k.f.store, Uuid::now_v7(), 1, &bowl, &amount(1.0)).unwrap();
        plate::log(&k.f.store, Uuid::now_v7, 1, day(99), day(98), Meal::Dinner).unwrap();
        k.eat(99, Meal::Dinner, &[("Bread", 100.0)]);
        let of = |meal| last_meals(&k.f.store, place(TODAY, meal), 9).unwrap();
        assert_eq!(lines(&of(Meal::Lunch)), ["98 Bowl"]);
        assert!(of(Meal::Lunch).offers[0].is_other_meal);
        assert_eq!(lines(&of(Meal::Dinner)), ["99 Bread", "98 Bowl"]);
        assert_eq!(lines(&of(Meal::Breakfast)), [""; 0]);
    }

    #[test]
    fn a_dish_is_the_same_by_its_ingredients() {
        let k = Kitchen::new();
        let cook = |n, foods: &[(&str, f64)], name: &str| {
            k.put(place(n, Meal::Dinner), foods);
            let id = Uuid::now_v7();
            dish::cook(&k.f.store, id, 1, 2).unwrap();
            dish::rename(&k.f.store, 1, &id.to_string(), name).unwrap();
            plate::log(&k.f.store, Uuid::now_v7, 1, day(200), day(n), Meal::Dinner).unwrap();
        };
        cook(95, &[("Bread", 300.0), ("Cheese", 100.0)], "Toast");
        cook(
            96,
            &[("Bread", 200.0), ("Cheese", 200.0), ("Coffee", 20.0)],
            "Melt",
        );
        cook(97, &[("Bread", 200.0)], "Dry");
        assert_eq!(k.last(Meal::Dinner)[..2], ["97 Dry", "96 Melt"]);
        let all = last_meals(&k.f.store, place(TODAY, Meal::Lunch), 9).unwrap();
        assert_eq!(all.offers.len(), 2);
    }

    #[test]
    fn a_changed_or_deleted_food_comes_again_as_it_was() {
        let k = Kitchen::new();
        k.eat(99, Meal::Lunch, &[("Bread", 200.0), ("Cheese", 50.0)]);
        food::update(&k.f.store, 2, &k.foods["Bread"], &draft("Bun", 500.0)).unwrap();
        food::delete(&k.f.store, 2, &k.foods["Cheese"]).unwrap();
        let (to, today) = (place(TODAY, Meal::Lunch), day(TODAY));
        let offer = last(&k.f.store, to, 1).unwrap().offers.remove(0);
        assert_eq!(offer.names.names, ["Bread", "Cheese"]);
        assert_eq!((offer.kcal, offer.protein), (250.0, 25.0));
        let adding = Adding::Logged(&offer.entries);
        let put = plate::put(&k.f.store, Uuid::now_v7, 3, today, to, &adding, None).unwrap();
        assert!(matches!(put, Answer::Done(_)));
        let plate = plate::read(&k.f.store).unwrap();
        assert_eq!((plate.totals.kcal, plate.place), (250.0, Some(to)));
        assert_eq!(plate.names(), offer.names);
    }

    #[test]
    fn an_offer_names_its_day() {
        let offer = |n| Offer {
            place: place(n, Meal::Lunch),
            is_other_meal: false,
            entries: Vec::new(),
            names: Names::of([]),
            single: None,
            kcal: 0.0,
            protein: 0.0,
        };
        let of = |n, shown, today| offer(n).when(day(shown), day(today));
        assert_eq!(of(9, 10, 10), When::Yesterday);
        assert_eq!(of(9, 10, 11), When::DayBefore);
        assert_eq!(of(10, 10, 10), When::SameDay);
        assert_eq!([of(8, 10, 10), of(4, 10, 10)], [When::Weekday; 2]);
        assert_eq!(of(3, 10, 10), When::Date);
        let same = |when, is_other_meal| {
            let offer = Offer {
                is_other_meal,
                ..offer(9)
            };
            offer.is_same(when)
        };
        assert!(same(When::Yesterday, false) && same(When::DayBefore, false));
        assert!(!same(When::Yesterday, true) && !same(When::Weekday, false));
    }

    #[test]
    fn a_name_is_the_three_largest_foods() {
        let names = Names::of([
            ("Oats", 100.0),
            ("Milk", 60.0),
            ("Skyr", 90.0),
            ("Nuts", 80.0),
            ("Milk", 50.0),
        ]);
        assert_eq!(names.names, ["Milk", "Oats", "Skyr"]);
        assert_eq!(names.more, 1);
    }

    #[test]
    fn one_meal_is_open_and_the_last_one_stands_unfolded() {
        let k = Kitchen::new();
        let oats = [("Oats", 100.0)];
        // What is open, whether the plate is a card, the lines and the unfolded one.
        let screen = |shown: i32, clock| {
            let day = log::day(&k.f.store, day(shown)).unwrap();
            let plate = plate::read(&k.f.store).unwrap();
            let screen = screen(day.meals, super::super::fixture::day(shown), &plate, clock);
            let lines: Vec<Meal> = screen.lines.iter().map(|line| line.log.meal).collect();
            let unfolded = screen.lines.iter().find(|line| line.is_unfolded);
            let unfolded = unfolded.map(|line| line.log.meal);
            (screen.open, screen.is_plate_card, lines, unfolded)
        };
        let [breakfast, lunch, snacks, dinner] = Meal::OF_DAY;
        let clock = place(TODAY, lunch);
        assert_eq!(
            screen(TODAY, clock),
            (Some(lunch), false, vec![breakfast, snacks, dinner], None)
        );
        k.eat(TODAY, breakfast, &oats);
        assert_eq!(screen(TODAY, clock).3, Some(breakfast));
        // For the open meal the plate takes its place, for another one it waits above it.
        k.put(place(TODAY, lunch), &oats);
        assert_eq!(
            screen(TODAY, clock),
            (None, true, vec![breakfast, snacks, dinner], None)
        );
        k.put(place(TODAY, dinner), &oats);
        assert_eq!(
            screen(TODAY, clock),
            (Some(lunch), false, vec![breakfast, snacks, dinner], None)
        );
        assert_eq!(
            screen(TODAY - 1, clock),
            (None, false, Meal::OF_DAY.to_vec(), None)
        );
        plate::clear(&k.f.store, 1).unwrap();
        k.eat(TODAY, lunch, &oats);
        assert_eq!(
            screen(TODAY, clock),
            (None, false, Meal::OF_DAY.to_vec(), Some(lunch))
        );
        // A logged meal that gets more keeps its line beside the card.
        k.put(place(TODAY, lunch), &oats);
        assert_eq!(
            screen(TODAY, clock),
            (None, true, Meal::OF_DAY.to_vec(), None)
        );
    }
}
