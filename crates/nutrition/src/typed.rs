//! Finding meals and foods by a text that can name an amount too, such as "150 lachs" or
//! "Ei, 2 Stück".

use std::collections::HashSet;

use hugin_store::Store;

use crate::describe;
use crate::food::{Amount, Base, Food, FoodError, GRAM, Portion, Portions, Values};
use crate::log::Place;
use crate::meals::{self, Offer};
use crate::recipe::Ingredient;
use crate::search::{self, Found, Query, Word, fold, words};

/// Up to this number the portions of a food are meant, not g or ml.
const MOST_PORTIONS: f64 = 12.0;

/// What counts a portion of a food that has no other unit.
const PORTION: [&str; 2] = ["portion", "portionen"];

/// The units of weight and volume, in g or ml.
const UNITS: [(&str, f64); 4] = [("g", 1.0), ("kg", 1000.0), ("ml", 1.0), ("l", 1000.0)];

/// A food with the amount in the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub found: Found,
    /// What Plus adds in place of the last amount. None if the text has none for this food.
    pub typed: Option<Amount>,
}

impl Hit {
    pub fn typed_values(&self) -> Option<Values> {
        Some(self.found.food.values_of(self.typed.as_ref()?))
    }
}

#[derive(Debug, PartialEq)]
pub struct Hits {
    /// With their own amounts, whatever the text says.
    pub meals: Vec<Offer>,
    pub foods: Vec<Hit>,
}

/// The meals and then the foods that match `text`, to add to `place`. Without a food in it they are
/// those logged last.
pub fn search(store: &Store, place: Place, text: &str) -> Result<Hits, FoodError> {
    let (foods, name) = find(store, text)?;
    Ok(Hits {
        meals: meals::search(store, place, &Query::new(&name))?,
        foods,
    })
}

/// The foods that can take the place of `old`, with its amount unless the text has one.
pub fn search_for(store: &Store, old: &Ingredient, text: &str) -> Result<Vec<Hit>, FoodError> {
    let (mut foods, _) = find(store, text)?;
    let portions = Portions::all(store.conn())?;
    for Hit { found, typed } in &mut foods {
        if typed.is_none() {
            *typed = describe::same_amount(old, &found.food, portions.of(&found.food));
        }
    }
    Ok(foods)
}

/// The foods, and what of the text names them.
fn find(store: &Store, text: &str) -> Result<(Vec<Hit>, String), FoodError> {
    let portions = Portions::all(store.conn())?;
    for reading in readings(text, &portions) {
        let mut hits = Vec::new();
        // "Milch 3,5 %" and "7 Korn" are names.
        let named = search::search(store, text)?.into_iter();
        let named = named.filter(|found| has_text(&found.food.name, text));
        hits.extend(named.map(|found| Hit { found, typed: None }));
        let ids: HashSet<_> = hits.iter().map(|hit| hit.found.food.id.clone()).collect();
        let mut others = Vec::new();
        for found in search::search(store, &reading.name)? {
            if !ids.contains(&found.food.id) {
                let of_food = portions.of(&found.food);
                let typed = reading.amount(&found.food, of_food, found.last.as_ref());
                others.push(Hit { found, typed });
            }
        }
        if matches!(reading.unit, Unit::Portion(_)) {
            others.sort_by_key(|hit| hit.typed.is_none());
        }
        hits.extend(others);
        if !hits.is_empty() {
            return Ok((hits, reading.name));
        }
    }
    let found = search::search(store, text)?.into_iter();
    let hits = found.map(|found| Hit { found, typed: None });
    Ok((hits.collect(), text.to_owned()))
}

/// Whether the text is in the name, from the start of a word on.
fn has_text(name: &str, text: &str) -> bool {
    let (name, text) = (fold(name), fold(text));
    let text = text.trim();
    let mut starts = name.match_indices(text).map(|(at, _)| &name[..at]);
    !text.is_empty() && starts.any(|before| !before.ends_with(char::is_alphanumeric))
}

/// One way to take an amount out of a text.
#[derive(Debug, PartialEq)]
struct Reading {
    quantity: f64,
    unit: Unit,
    /// The rest of the text.
    name: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Unit {
    /// How many g or ml.
    Weight(f64),
    /// Its words, folded.
    Portion(Vec<String>),
    None,
}

impl Reading {
    /// None if it means nothing for the food.
    fn amount(&self, food: &Food, portions: &[Portion], last: Option<&Amount>) -> Option<Amount> {
        let of = |quantity, portion: Option<&Portion>| Amount {
            quantity,
            portion: portion.cloned(),
        };
        let gram = portions.iter().find(|portion| portion.name == GRAM);
        let weight = |quantity| match food.base {
            Base::Gram | Base::Millilitre => Some(of(quantity, None)),
            Base::Portion => gram.map(|gram| of(quantity, Some(gram))),
        };
        let mut named = portions.iter().filter(|portion| portion.name != GRAM);
        let amount = match &self.unit {
            Unit::Weight(size) => weight(self.quantity * size),
            Unit::Portion(unit) => match named.find(|portion| is_unit(unit, &portion.name)) {
                Some(portion) => Some(of(self.quantity, Some(portion))),
                None if food.base == Base::Portion && is_portion(unit) => {
                    Some(of(self.quantity, None))
                }
                None => None,
            },
            Unit::None if self.quantity > MOST_PORTIONS => weight(self.quantity),
            Unit::None => {
                let last = last.and_then(|last| last.portion.as_ref());
                let portion = last.filter(|last| last.name != GRAM).or(named.next());
                let is_counted = portion.is_some() || food.base == Base::Portion;
                is_counted.then(|| of(self.quantity, portion))
            }
        };
        amount.filter(|amount| amount.check().is_ok())
    }
}

fn is_portion(unit: &[String]) -> bool {
    matches!(unit, [word] if PORTION.contains(&word.as_str()))
}

/// Whether the typed words are the name of a portion, also in the plural.
fn is_unit(typed: &[String], portion: &str) -> bool {
    let portion = words(portion);
    let is = |typed: &str, word: &str| {
        Word::new(typed.to_owned()).is(word) || Word::new(word.to_owned()).is(typed)
    };
    let mut pairs = typed.iter().zip(&portion);
    typed.len() == portion.len() && pairs.all(|(typed, word)| is(typed, word))
}

/// The ways to read one number at the start or the end of a text, the likely one first: with a
/// unit before without one, at the start before at the end.
fn readings(text: &str, portions: &Portions) -> Vec<Reading> {
    let text = text.trim();
    let mut readings: Vec<Reading> = [at_start(text, portions), at_end(text, portions)]
        .into_iter()
        .flatten()
        .collect();
    readings.sort_by_key(|reading| reading.unit == Unit::None);
    readings
}

fn at_start(text: &str, portions: &Portions) -> Option<Reading> {
    let end = text.find(|c: char| !is_in_number(c)).unwrap_or(text.len());
    let (number, rest) = text.split_at(end);
    let number = number.trim_end_matches([',', '.']);
    parse(number)?;
    let rest = rest.trim_start();
    if rest.starts_with(['%', '-', '/']) {
        return None;
    }
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let first = tokens
        .first()
        .map_or("", |token| token.trim_end_matches(','));
    let (unit, used) = match weight(first) {
        Some(unit) => (unit, 1),
        None => longest(tokens.len(), |n| portion(&tokens[..n], portions)),
    };
    Some(Reading {
        quantity: quantity(number, &unit)?,
        unit,
        name: tokens[used..].join(" "),
    })
}

fn at_end(text: &str, portions: &Portions) -> Option<Reading> {
    // The last number, with only a unit after it.
    let last = text.rfind(|c: char| c.is_ascii_digit())? + 1;
    let start = text[..last].rfind(|c: char| !is_in_number(c));
    let start = start.map_or(0, |at| {
        at + text[at..].chars().next().map_or(1, char::len_utf8)
    });
    let number = text[start..last].trim_start_matches([',', '.']);
    let name = text[..start].trim_end();
    if start == 0 || name.ends_with(['-', '/']) {
        return None;
    }
    let after: Vec<&str> = text[last..].split_whitespace().collect();
    let unit = match after[..] {
        [] => Unit::None,
        [unit] if weight(unit).is_some() => weight(unit)?,
        _ => portion(&after, portions)?,
    };
    Some(Reading {
        quantity: quantity(number, &unit)?,
        unit,
        name: name.trim_end_matches([',', ' ']).to_owned(),
    })
}

fn is_in_number(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, ',' | '.')
}

fn parse(number: &str) -> Option<f64> {
    number.replace(',', ".").parse().ok()
}

/// "1.000 g" and "1.000" are thousands, "0.250 kg" and "1.500 l" are not.
fn quantity(number: &str, unit: &Unit) -> Option<f64> {
    let mut groups = number.split('.');
    let first = groups.next().unwrap_or_default();
    let is_first = (1..=3).contains(&first.len()) && !first.starts_with('0');
    let are_thousands = is_first && number.contains('.') && groups.all(|group| group.len() == 3);
    if are_thousands && matches!(unit, Unit::Weight(1.0) | Unit::None) {
        return parse(&number.replace('.', ""));
    }
    parse(number)
}

fn weight(unit: &str) -> Option<Unit> {
    let unit = unit.to_lowercase();
    let size = UNITS.iter().find(|(name, _)| *name == unit);
    size.map(|(_, size)| Unit::Weight(*size))
}

/// The unit if any food has a portion of this name.
fn portion(tokens: &[&str], portions: &Portions) -> Option<Unit> {
    let unit = words(&tokens.join(" "));
    let is_known = is_portion(&unit) || portions.names().any(|name| is_unit(&unit, name));
    (!unit.is_empty() && is_known).then_some(Unit::Portion(unit))
}

/// The unit of as many tokens as possible, and how many they are.
fn longest(most: usize, unit: impl Fn(usize) -> Option<Unit>) -> (Unit, usize) {
    let mut found = (1..=most).rev().filter_map(|n| Some((unit(n)?, n)));
    found.next().unwrap_or((Unit::None, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day};
    use crate::food::{self, Draft, FoodId};
    use crate::log::Meal;
    use crate::{plate, recipe};
    use uuid::Uuid;

    fn own(f: &Fixture, name: &str, base: Base) -> FoodId {
        let draft = Draft {
            name: name.to_owned(),
            base,
            values: Values {
                kcal: 100.0,
                protein: 0.0,
                carbs: 0.0,
                fat: 0.0,
                fibre: None,
                sugar: None,
                salt: None,
            },
        };
        food::create(&f.store, Uuid::now_v7(), 1, &draft).unwrap()
    }

    fn add_portion(f: &Fixture, food: &FoodId, name: &str, size: f64) {
        let name = name.to_owned();
        let portion = Portion { name, size };
        food::save_portion(&f.store, Uuid::now_v7(), 1, food, &portion).unwrap();
    }

    fn log(f: &Fixture, n: i32, foods: &[(&FoodId, f64)]) {
        for (food, quantity) in foods {
            let amount = plain(*quantity);
            plate::add(&f.store, Uuid::now_v7(), 1, food, &amount).unwrap();
        }
        plate::log(&f.store, Uuid::now_v7, 1, day(n), day(n), Meal::Dinner).unwrap();
    }

    fn plain(quantity: f64) -> Amount {
        let portion = None;
        Amount { quantity, portion }
    }

    fn lunch() -> Place {
        Place {
            day: day(9),
            meal: Meal::Lunch,
        }
    }

    /// Foods that no other food is named like.
    fn kitchen() -> Fixture {
        let f = Fixture::empty_store();
        let egg = own(&f, "Zzei", Base::Gram);
        add_portion(&f, &egg, "Stück", 60.0);
        add_portion(&f, &egg, "große Scheibe", 10.0);
        own(&f, "Zzlachs", Base::Gram);
        own(&f, "Zzsaft", Base::Millilitre);
        own(&f, "Zzriegel", Base::Portion);
        for name in ["Zzquark 20 % Fett", "Zzmilch 3,5 % Fett", "7 Zzkorn Brot"] {
            own(&f, name, Base::Gram);
        }
        let pot = recipe::Draft {
            name: "Zztopf".to_owned(),
            ingredients: vec![recipe::Ingredient {
                food: food::sheet(&f.store, &egg).unwrap().unwrap().food,
                amount: plain(400.0),
            }],
            portions: 4.0,
            weight: Some(1000.0),
        };
        recipe::create(&f.store, Uuid::now_v7(), 1, &pot).unwrap();
        f
    }

    #[test]
    fn a_text_says_the_amount_and_the_food() {
        let f = kitchen();
        // The food found first and its amount in the text, in words.
        let cases = [
            ("150 zzlachs", "Zzlachs: 150"),
            ("150zzlachs", "Zzlachs: 150"),
            ("zzlachs 150", "Zzlachs: 150"),
            ("zzlachs, 150 g", "Zzlachs: 150"),
            ("zzlachs 0,2 kg", "Zzlachs: 200"),
            ("0.2kg zzlachs", "Zzlachs: 200"),
            ("0,2 KG zzlachs", "Zzlachs: 200"),
            ("1.000 g zzlachs", "Zzlachs: 1000"),
            ("zzlachs 1.500", "Zzlachs: 1500"),
            ("zzsaft 1.000ml", "Zzsaft: 1000"),
            ("1.250 l zzsaft", "Zzsaft: 1250"),
            ("0.250 kg zzlachs", "Zzlachs: 250"),
            ("0.250 g zzlachs", "Zzlachs: 0.25"),
            ("1,000 kg zzlachs", "Zzlachs: 1000"),
            ("150.5 g zzlachs", "Zzlachs: 150.5"),
            // Up to 12 are portions, which it does not have.
            ("5 zzlachs", "Zzlachs: -"),
            ("zzsaft 12", "Zzsaft: -"),
            ("13 zzlachs", "Zzlachs: 13"),
            ("0,33 l zzsaft", "Zzsaft: 330"),
            ("zzsaft 250ml", "Zzsaft: 250"),
            ("200 g zzsaft", "Zzsaft: 200"),
            // Up to 12 with a portion.
            ("2 zzei", "Zzei: 2 Stück"),
            ("zzei 1,5", "Zzei: 1.5 Stück"),
            ("12 zzei", "Zzei: 12 Stück"),
            ("13 zzei", "Zzei: 13"),
            ("2 g zzei", "Zzei: 2"),
            ("2 Stück zzei", "Zzei: 2 Stück"),
            ("2 stücke zzei", "Zzei: 2 Stück"),
            ("zzei 2 stück", "Zzei: 2 Stück"),
            ("3 große scheiben zzei", "Zzei: 3 große Scheibe"),
            ("20 stück zzei", "Zzei: 20 Stück"),
            ("2 stück zzlachs", "Zzlachs: -"),
            // Counted in portions, by weight only with a weight.
            ("2 zzriegel", "Zzriegel: 2"),
            ("2 portionen zzriegel", "Zzriegel: 2"),
            ("50 zzriegel", "Zzriegel: -"),
            ("50 g zzriegel", "Zzriegel: -"),
            ("1 zztopf", "Zztopf: 1"),
            ("250 zztopf", "Zztopf: 250 g"),
            ("zztopf 0,25 kg", "Zztopf: 250 g"),
            // No amounts.
            ("zzquark 20 %", "Zzquark 20 % Fett: -"),
            ("20% zzquark", "Zzquark 20 % Fett: -"),
            ("20 % zzquark 150 g", "Zzquark 20 % Fett: 150"),
            ("150 zzquark 20 %", "Zzquark 20 % Fett: 150"),
            ("zzquark 20", "Zzquark 20 % Fett: -"),
            ("zzmilch 3,5", "Zzmilch 3,5 % Fett: -"),
            ("zzmilch 3,5 200", "Zzmilch 3,5 % Fett: 200"),
            ("7 zzkorn", "7 Zzkorn Brot: -"),
            ("100 7 zzkorn", "7 Zzkorn Brot: 100"),
            // Not yet, or too much.
            ("0 zzlachs", "Zzlachs: -"),
            ("20000 zzlachs", "Zzlachs: -"),
            ("zzlachs", "Zzlachs: -"),
            ("zzlachs 1/2", "-"),
            ("150 zzgibtsnicht", "-"),
        ];
        for (text, expected) in cases {
            let hits = search(&f.store, lunch(), text).unwrap().foods;
            let found = hits.first().map_or("-".to_owned(), |hit| {
                let typed = hit.typed.as_ref().map_or("-".to_owned(), |amount| {
                    let unit = amount.portion.as_ref().map_or("", |p| p.name.as_str());
                    format!("{} {unit}", amount.quantity)
                });
                format!("{}: {}", hit.found.food.name, typed.trim_end())
            });
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn only_an_amount_is_for_what_was_logged_last() {
        let f = kitchen();
        let lachs = search(&f.store, lunch(), "zzlachs")
            .unwrap()
            .foods
            .remove(0);
        log(&f, 1, &[(&lachs.found.food.id, 80.0)]);
        let hits = search(&f.store, lunch(), "150 g").unwrap();
        assert_eq!((hits.foods.len(), hits.meals.len()), (1, 0));
        assert_eq!(hits.foods[0].found.last, Some(plain(80.0)));
        assert_eq!(hits.foods[0].typed, Some(plain(150.0)));
        assert_eq!(hits.foods[0].typed_values().unwrap().kcal, 150.0);
    }

    #[test]
    fn meals_with_all_the_foods_come_too() {
        let f = Fixture::empty_store();
        let [salmon, potato, rice] =
            ["Lachs, gebraten", "Kartoffel, gekocht", "Reis"].map(|name| own(&f, name, Base::Gram));
        log(&f, 1, &[(&salmon, 200.0), (&potato, 300.0)]);
        log(&f, 2, &[(&salmon, 200.0), (&rice, 200.0)]);
        log(&f, 3, &[(&salmon, 100.0), (&potato, 200.0)]);
        let days = |text: &str| {
            let meals = search(&f.store, lunch(), text).unwrap().meals.into_iter();
            meals.map(|meal| meal.place.day).collect::<Vec<_>>()
        };
        assert_eq!(days("150 lac"), [day(3), day(2)]);
        assert_eq!(days("lachs kartoffeln"), [day(3)]);
        // Not inside a word, and not all of them.
        assert_eq!(days("achs"), []);
        assert_eq!(days("lachs nudeln"), []);
        assert_eq!(days(""), []);
        let meals = search(&f.store, lunch(), "150 lachs").unwrap().meals;
        assert_eq!(meals[0].kcal, 300.0);
    }

    #[test]
    fn another_food_keeps_the_amount() {
        let f = kitchen();
        let bun = own(&f, "Bun", Base::Portion);
        let food = |id: &FoodId| food::sheet(&f.store, id).unwrap().unwrap().food;
        let old = Ingredient {
            food: food(&own(&f, "Old", Base::Gram)),
            amount: plain(170.0),
        };
        let first = |old: &Ingredient, text: &str| {
            let hit = search_for(&f.store, old, text).unwrap().remove(0);
            hit.typed.map(|amount| amount.quantity)
        };
        assert_eq!(first(&old, "zzlachs"), Some(170.0));
        assert_eq!(first(&old, "zztopf"), Some(170.0));
        assert_eq!(first(&old, "150 zzlachs"), Some(150.0));
        assert_eq!(first(&old, "zzriegel"), None);
        let counted = Ingredient {
            food: food(&bun),
            amount: plain(1.0),
        };
        assert_eq!(first(&counted, "zzlachs"), None);
    }
}
