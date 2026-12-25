//! A dish on the plate: foods cooked together for several portions, of which some are eaten. It
//! becomes a recipe once the plate is logged.

use hugin_store::Store;
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::food::{self, Amount, Base, Food, FoodError, GRAM, Values};
use crate::kept::{LOG, PLATE};
use crate::log::{self, Place, Totals};
use crate::plate::{self, Entry};
use crate::recipe;

/// The most portions a dish is cooked for.
pub const MOST_PORTIONS: u32 = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Dish {
    pub id: String,
    /// The one it was given, else after its two largest foods.
    pub name: String,
    pub portions: u32,
    /// Of all of it, in g.
    pub weight: Option<f64>,
    /// In portions, or in the grams of [`Self::recipe`].
    pub eaten: Amount,
    /// All that is in the pot, in the order it was put on the plate.
    pub entries: Vec<Entry>,
    /// What it is once it is logged.
    pub recipe: recipe::Draft,
}

impl Dish {
    /// What is eaten of it, ingredient by ingredient.
    pub(crate) fn foods(&self) -> Vec<recipe::Ingredient> {
        recipe::for_amount(&self.recipe.portion(), &self.eaten)
    }

    /// The values of any amount of it, for the sheet to show while typing.
    pub fn values_of(&self, amount: &Amount) -> Values {
        let portion = self.recipe.portion();
        Totals::of(&recipe::for_amount(&portion, amount)).values()
    }

    pub fn kcal(&self) -> f64 {
        Totals::of(&self.foods()).kcal
    }

    pub fn kcal_of_all(&self) -> f64 {
        Totals::of(&self.recipe.ingredients).kcal
    }

    /// How much of all of it is eaten, up to 1.
    pub fn share(&self) -> f64 {
        self.eaten.total() / f64::from(self.portions)
    }
}

/// The two largest foods by kcal, each up to its first comma or bracket.
fn name(entries: &[Entry]) -> String {
    let mut entries: Vec<&Entry> = entries.iter().collect();
    entries.sort_by(|a, b| b.values().kcal.total_cmp(&a.values().kcal));
    let mut names: Vec<&str> = Vec::new();
    for entry in entries {
        let full = entry.food.name.trim();
        let short = full.split([',', '(', '[']).next().unwrap_or(full).trim();
        let name = if short.is_empty() { full } else { short };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.truncate(2);
    names.join(" mit ")
}

/// How a dish is stored.
struct Row {
    name: Option<String>,
    portions: u32,
    weight: Option<f64>,
    /// In portions, or in g if it `is_weighed`.
    eaten: f64,
    is_weighed: bool,
}

impl Row {
    fn all(&self) -> f64 {
        let weight = self.weight.filter(|_| self.is_weighed);
        weight.unwrap_or(f64::from(self.portions))
    }
}

/// The dishes among the entries of the plate, and the entries that are in none.
pub(crate) fn split(
    conn: &Connection,
    entries: Vec<(Option<String>, Entry)>,
) -> Result<(Vec<Dish>, Vec<Entry>), FoodError> {
    let mut of_dishes: Vec<(String, Vec<Entry>)> = Vec::new();
    let mut single = Vec::new();
    for (dish, entry) in entries {
        let Some(dish) = dish else {
            single.push(entry);
            continue;
        };
        match of_dishes.iter_mut().find(|(id, _)| *id == dish) {
            Some((_, entries)) => entries.push(entry),
            None => of_dishes.push((dish, vec![entry])),
        }
    }
    let dishes = of_dishes.into_iter().map(|(id, entries)| {
        let row = row(conn, &id)?.ok_or(FoodError::UnknownFood)?;
        let mut ingredients = Vec::new();
        for Entry { id, food, amount } in &entries {
            ingredients.extend(PLATE.foods(conn, id, food, amount)?);
        }
        let recipe = recipe::Draft {
            name: row.name.unwrap_or_else(|| name(&entries)),
            ingredients,
            portions: f64::from(row.portions),
            weight: row.weight,
        };
        Ok(Dish {
            id,
            name: recipe.name.clone(),
            portions: row.portions,
            weight: row.weight,
            eaten: Amount {
                quantity: row.eaten,
                portion: recipe.gram().filter(|_| row.is_weighed),
            },
            entries,
            recipe,
        })
    });
    Ok((dishes.collect::<Result<_, FoodError>>()?, single))
}

fn row(conn: &Connection, id: &str) -> Result<Option<Row>, FoodError> {
    let sql = "SELECT * FROM plate_dish WHERE id = ?1 AND deleted_at IS NULL";
    let row = conn.query_row(sql, [id], |row| {
        Ok(Row {
            name: row.get("name")?,
            portions: row.get("portions")?,
            weight: row.get("weight")?,
            eaten: row.get("eaten")?,
            is_weighed: row.get("is_weighed")?,
        })
    });
    Ok(row.optional()?)
}

fn check_portions(portions: u32) -> Result<(), FoodError> {
    let fits = (1..=MOST_PORTIONS).contains(&portions);
    fits.then_some(()).ok_or(FoodError::AmountOutOfRange)
}

/// Makes the foods on the plate that are in no dish yet one, of which one portion is eaten. Without
/// such foods, as after a double tap, it does nothing.
pub fn cook(store: &Store, id: Uuid, now: i64, portions: u32) -> Result<(), FoodError> {
    check_portions(portions)?;
    let id = id.to_string();
    let tx = store.transaction()?;
    tx.execute(
        "INSERT INTO plate_dish (id, portions, eaten, is_weighed, updated_at)
         VALUES (?1, ?2, 1, 0, ?3)",
        (&id, portions, now),
    )?;
    let changed = tx.execute(
        "UPDATE plate_entry SET dish = ?1, updated_at = ?2
         WHERE dish IS NULL AND deleted_at IS NULL",
        (&id, now),
    )?;
    if changed > 0 {
        tx.commit()?;
    }
    Ok(())
}

/// Changes a dish. No more of it is eaten than there is. One that is gone stays gone.
fn change(
    store: &Store,
    now: i64,
    id: &str,
    change: impl FnOnce(&mut Row) -> Result<(), FoodError>,
) -> Result<(), FoodError> {
    let Some(mut row) = row(store.conn(), id)? else {
        return Ok(());
    };
    change(&mut row)?;
    store.conn().execute(
        "UPDATE plate_dish SET name = ?1, portions = ?2, weight = ?3, eaten = ?4, is_weighed = ?5,
            updated_at = ?6
         WHERE id = ?7",
        (
            &row.name,
            row.portions,
            row.weight,
            row.eaten.min(row.all()),
            row.is_weighed,
            now,
            id,
        ),
    )?;
    Ok(())
}

pub fn set_portions(store: &Store, now: i64, id: &str, portions: u32) -> Result<(), FoodError> {
    check_portions(portions)?;
    change(store, now, id, |row| {
        row.portions = portions;
        Ok(())
    })
}

/// An empty name brings back the one after its foods.
pub fn rename(store: &Store, now: i64, id: &str, name: &str) -> Result<(), FoodError> {
    change(store, now, id, |row| {
        row.name = food::name(name).ok().map(str::to_owned);
        Ok(())
    })
}

/// Gives the pot a weight in g, with which grams can be eaten, or takes it away.
pub fn weigh(store: &Store, now: i64, id: &str, weight: Option<f64>) -> Result<(), FoodError> {
    weight.map_or(Ok(()), food::check_size)?;
    change(store, now, id, |row| {
        if weight.is_none() && row.is_weighed {
            row.eaten *= f64::from(row.portions) / row.all();
            row.is_weighed = false;
        }
        row.weight = weight;
        Ok(())
    })
}

/// How much of it is eaten, in portions or in grams.
pub fn eat(store: &Store, now: i64, id: &str, amount: &Amount) -> Result<(), FoodError> {
    amount.check()?;
    change(store, now, id, |row| {
        row.is_weighed = amount.portion.as_ref().is_some_and(|p| p.name == GRAM);
        if row.is_weighed && row.weight.is_none() || amount.quantity > row.all() {
            return Err(FoodError::AmountOutOfRange);
        }
        row.eaten = amount.quantity;
        Ok(())
    })
}

/// Makes a dish its single foods again, with all that is in the pot.
pub fn uncook(store: &Store, now: i64, id: &str) -> Result<(), FoodError> {
    let tx = store.transaction()?;
    tx.execute(
        "UPDATE plate_entry SET dish = NULL, updated_at = ?1 WHERE dish = ?2",
        (now, id),
    )?;
    tx.execute(
        "UPDATE plate_dish SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2",
        (now, id),
    )?;
    Ok(tx.commit()?)
}

/// Saves a dish as a recipe and puts what is eaten of it on the plate in place of its foods, with
/// the values they had there. Returns that entry, which is logged like any other.
pub(crate) fn save(conn: &Connection, id: Uuid, now: i64, dish: &Dish) -> Result<Entry, FoodError> {
    let food = Food {
        id: recipe::cook(conn, now, &dish.id, &dish.recipe)?,
        name: dish.name.clone(),
        base: Base::Portion,
        values: dish.recipe.totals().values(),
    };
    let entry = Entry {
        id: id.to_string(),
        food,
        amount: dish.eaten.clone(),
    };
    plate::insert(conn, &entry, now, Some(&dish.recipe))?;
    // A food taken out of the pot before cannot come back to it.
    conn.execute(
        "UPDATE plate_entry SET dish = NULL WHERE dish = ?1 AND deleted_at IS NOT NULL",
        [&dish.id],
    )?;
    Ok(entry)
}

/// The dish that became an entry of the log, if it was one.
pub(crate) fn of_logged(conn: &Connection, logged: &str) -> Result<Option<String>, FoodError> {
    let sql = "SELECT dish FROM plate_entry WHERE logged = ?1 AND dish IS NOT NULL LIMIT 1";
    let dish = conn.query_row(sql, [logged], |row| row.get(0));
    Ok(dish.optional()?)
}

/// Puts the foods of `dish` back on the plate for `place` in place of the entry of the log it became.
pub(crate) fn unsave(
    conn: &Connection,
    now: i64,
    dish: &str,
    logged: &log::Entry,
    place: Place,
) -> Result<(), FoodError> {
    conn.execute(
        "UPDATE plate_entry SET day = ?1, meal = ?2, updated_at = ?3, deleted_at = NULL,
            logged = NULL
         WHERE logged = ?4 AND dish = ?5",
        (place.day, place.meal, now, &logged.id, dish),
    )?;
    let is_weighed = food::is_gram(
        &logged.food.id,
        logged.amount.portion.as_ref().map_or("", |p| &p.name),
    );
    let eaten = if is_weighed {
        logged.amount.quantity
    } else {
        logged.amount.total()
    };
    conn.execute(
        "UPDATE plate_dish SET is_weighed = ?2, updated_at = ?3,
            eaten = min(?1, CASE WHEN ?2 THEN weight ELSE portions END)
         WHERE id = ?4",
        (eaten, is_weighed, now, dish),
    )?;
    LOG.delete(conn, now, &logged.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day, portion};
    use crate::food::{Draft, Portion};
    use crate::log::Meal;
    use crate::plate::{Adding, First, Plate};
    use crate::search;

    const LUNCH: Meal = Meal::Lunch;

    fn plate(f: &Fixture) -> Plate {
        plate::read(&f.store).unwrap()
    }

    /// The only one on the plate.
    fn dish(f: &Fixture) -> Dish {
        let dishes = plate(f).dishes;
        assert_eq!(dishes.len(), 1);
        dishes.into_iter().next().unwrap()
    }

    /// Puts a portion of a food with these kcal on the plate.
    fn put(f: &Fixture, name: &str, kcal: f64) -> String {
        let id = Uuid::now_v7();
        plate::add(&f.store, id, 1, &f.food(name, kcal), &portion()).unwrap();
        id.to_string()
    }

    fn cook(f: &Fixture, portions: u32) -> String {
        let id = Uuid::now_v7();
        super::cook(&f.store, id, 1, portions).unwrap();
        id.to_string()
    }

    fn log(f: &Fixture) -> Vec<String> {
        plate::log(&f.store, Uuid::now_v7, 2, day(0), day(0), LUNCH).unwrap()
    }

    fn eaten(f: &Fixture) -> f64 {
        log::summary(&f.store, day(0))
            .unwrap()
            .map_or(0.0, |t| t.kcal)
    }

    fn portions(quantity: f64) -> Amount {
        let portion = None;
        Amount { quantity, portion }
    }

    fn grams(quantity: f64) -> Amount {
        let portion = Portion {
            name: GRAM.to_owned(),
            size: 1.0,
        };
        Amount {
            quantity,
            portion: Some(portion),
        }
    }

    #[test]
    fn it_is_named_after_its_two_largest_foods() {
        let cases: [(&[(&str, f64)], &str); 6] = [
            (
                &[
                    ("Zwiebel, roh", 32.0),
                    ("Bohnen (Dose)", 420.0),
                    ("Rind, Hack", 1085.0),
                ],
                "Rind mit Bohnen",
            ),
            (&[("Reis", 100.0), ("Curry", 100.0)], "Reis mit Curry"),
            // The same twice, and the next one.
            (
                &[
                    ("Lachs, roh", 300.0),
                    ("Lachs, geräuchert", 200.0),
                    ("Dill", 1.0),
                ],
                "Lachs mit Dill",
            ),
            (&[("Ei, roh", 80.0), ("Ei, gekocht", 80.0)], "Ei"),
            (&[("Suppe [klar]", 80.0)], "Suppe"),
            (&[("(Bio) Milch", 80.0)], "(Bio) Milch"),
        ];
        for (foods, name) in cases {
            let f = Fixture::empty_store();
            for (food, kcal) in foods {
                put(&f, food, *kcal);
            }
            let id = cook(&f, 2);
            assert_eq!(dish(&f).name, name);
            rename(&f.store, 2, &id, " Eintopf ").unwrap();
            assert_eq!(dish(&f).name, "Eintopf");
            rename(&f.store, 2, &id, " ").unwrap();
            assert_eq!(dish(&f).name, name);
        }
    }

    #[test]
    fn only_what_is_eaten_of_it_counts() {
        let f = Fixture::empty_store();
        let beans = Draft {
            name: "Beans".to_owned(),
            base: Base::Gram,
            values: Values {
                kcal: 100.0,
                protein: 8.0,
                carbs: 12.0,
                fat: 1.0,
                fibre: Some(6.0),
                sugar: None,
                salt: Some(0.5),
            },
        };
        let beans = food::create(&f.store, Uuid::now_v7(), 1, &beans).unwrap();
        plate::add(&f.store, Uuid::now_v7(), 1, &beans, &portions(800.0)).unwrap();
        put(&f, "Meat", 400.0);
        assert!(plate(&f).can_cook());
        let id = cook(&f, 4);
        put(&f, "Bread", 110.0);

        let kcal = || plate(&f).totals.kcal;
        let on = plate(&f);
        assert_eq!((on.count(), on.can_cook(), on.foods().len()), (2, false, 3));
        assert_eq!(plate::count(&f.store).unwrap(), 2);
        assert_eq!((dish(&f).kcal(), dish(&f).kcal_of_all()), (300.0, 1200.0));
        assert_eq!((on.totals.kcal, on.totals.protein), (410.0, 16.0));
        // 1 g in a quarter of the beans. The meat and the bread do not say.
        assert_eq!(on.totals.salt.grams, Some(1.0));
        assert!(!on.totals.salt.is_complete && on.totals.sugar.grams.is_none());

        let eat = |amount: &Amount| eat(&f.store, 2, &id, amount);
        eat(&portions(1.5)).unwrap();
        assert_eq!(kcal(), 560.0);
        let refused = |amount: &Amount| matches!(eat(amount), Err(FoodError::AmountOutOfRange));
        assert!(refused(&portions(4.5)) && refused(&portions(0.0)) && refused(&grams(100.0)));
        // Fewer portions are larger, and no more are eaten than there are.
        set_portions(&f.store, 2, &id, 1).unwrap();
        assert_eq!((dish(&f).eaten, kcal()), (portions(1.0), 1310.0));
        assert!(set_portions(&f.store, 2, &id, 7).is_err());
        set_portions(&f.store, 2, &id, 4).unwrap();

        weigh(&f.store, 2, &id, Some(1000.0)).unwrap();
        assert_eq!(kcal(), 410.0);
        eat(&grams(500.0)).unwrap();
        assert_eq!((dish(&f).eaten.quantity, kcal()), (500.0, 710.0));
        assert!(refused(&grams(1001.0)));
        // Water boils away: the same grams are more of it.
        weigh(&f.store, 2, &id, Some(800.0)).unwrap();
        assert_eq!(kcal(), 860.0);
        weigh(&f.store, 2, &id, Some(400.0)).unwrap();
        assert_eq!((dish(&f).eaten.quantity, kcal()), (400.0, 1310.0));
        weigh(&f.store, 2, &id, Some(800.0)).unwrap();
        weigh(&f.store, 2, &id, None).unwrap();
        assert_eq!((dish(&f).eaten, kcal()), (portions(2.0), 710.0));

        uncook(&f.store, 3, &id).unwrap();
        let on = plate(&f);
        assert_eq!(
            (on.count(), on.totals.kcal, on.dishes.len()),
            (3, 1310.0, 0)
        );
        // A tap that comes too late changes nothing.
        set_portions(&f.store, 4, &id, 2).unwrap();
        assert_eq!(plate(&f), on);
    }

    #[test]
    fn a_second_tap_cooks_nothing() {
        let f = Fixture::empty_store();
        put(&f, "Beans", 400.0);
        let id = cook(&f, 4);
        cook(&f, 2);
        assert_eq!((dish(&f).id, dish(&f).portions), (id, 4));
    }

    #[test]
    fn it_ends_with_its_last_food() {
        let f = Fixture::empty_store();
        let foods = [put(&f, "Beans", 400.0), put(&f, "Meat", 400.0)];
        cook(&f, 4);
        let remove = |ids: &[String]| plate::remove(&f.store, 2, ids).unwrap();
        remove(&foods[..1]);
        assert_eq!(
            (dish(&f).name.as_str(), plate(&f).totals.kcal),
            ("Meat", 100.0)
        );
        remove(&foods[1..]);
        assert!(plate(&f).is_empty());
        for id in &foods {
            plate::put_back(&f.store, 3, id).unwrap();
        }
        assert_eq!((dish(&f).entries.len(), plate(&f).totals.kcal), (2, 200.0));
    }

    #[test]
    fn it_is_a_recipe_from_the_log_until_that_is_undone() {
        let f = Fixture::empty_store();
        let gone = put(&f, "Rice", 50.0);
        let beans = put(&f, "Beans", 800.0);
        let meat = f.food("Meat", 400.0);
        plate::add(&f.store, Uuid::now_v7(), 1, &meat, &portion()).unwrap();
        let id = cook(&f, 4);
        plate::remove(&f.store, 1, std::slice::from_ref(&gone)).unwrap();
        weigh(&f.store, 1, &id, Some(1000.0)).unwrap();
        eat(&f.store, 1, &id, &grams(250.0)).unwrap();
        put(&f, "Bread", 100.0);
        let recipes = || {
            let found = search::search_mine(&f.store, "").unwrap().into_iter();
            let recipes = found.filter(|found| matches!(found.food.id, food::FoodId::Recipe(_)));
            recipes.map(|r| (r.food, r.last)).collect::<Vec<_>>()
        };
        assert!(recipes().is_empty());

        for _ in 0..2 {
            let logged = log(&f);
            assert_eq!((logged.len(), eaten(&f)), (2, 400.0));
            assert!(plate(&f).is_empty());
            let saved = recipes();
            let (food, last) = &saved[0];
            assert_eq!((saved.len(), food.name.as_str()), (1, "Beans mit Meat"));
            assert_eq!(food.values.kcal, 300.0);
            assert_eq!(last.as_ref().unwrap().quantity, 250.0);
            let sheet = log::sheet(&f.store, &logged[0]).unwrap().unwrap();
            assert_eq!((sheet.ingredients.len(), sheet.portions.len()), (2, 1));
            // Taken out before, it is no part of what was cooked.
            plate::put_back(&f.store, 2, &gone).unwrap();
            assert_eq!(plate(&f).dishes.len(), 0);
            plate::remove(&f.store, 2, std::slice::from_ref(&gone)).unwrap();

            // Another amount in the log comes back, the foods do as they were.
            let amount = Amount {
                quantity: 500.0,
                ..sheet.entry.amount
            };
            log::update(&f.store, 2, &logged[0], LUNCH, &amount).unwrap();
            plate::undo_log(&f.store, Uuid::now_v7, 3, &logged).unwrap();
            assert_eq!((recipes().len(), eaten(&f)), (0, 0.0));
            let on = plate(&f);
            assert_eq!((on.count(), on.totals.kcal), (2, 700.0));
            assert_eq!(dish(&f).entries[0].id, beans);
            assert_eq!(dish(&f).kcal_of_all(), 1200.0);
            eat(&f.store, 3, &id, &grams(250.0)).unwrap();
        }
    }

    /// The names and kcal of one portion of My foods, the recipes only.
    fn recipes(f: &Fixture) -> Vec<(String, f64)> {
        let found = search::search_mine(&f.store, "").unwrap().into_iter();
        let recipes = found.filter(|found| matches!(found.food.id, food::FoodId::Recipe(_)));
        recipes.map(|r| (r.food.name, r.food.values.kcal)).collect()
    }

    fn undo(f: &Fixture, logged: &[String]) {
        plate::undo_log(&f.store, Uuid::now_v7, 3, logged).unwrap();
    }

    fn recipe_of(f: &Fixture, logged: &str) -> food::FoodId {
        let sheet = log::sheet(&f.store, logged).unwrap().unwrap();
        sheet.entry.food.id
    }

    #[test]
    fn its_recipe_stays_while_it_is_used_or_when_it_was_edited() {
        let cook_and_log = || {
            let f = Fixture::empty_store();
            put(&f, "Beans", 300.0);
            put(&f, "Meat", 100.0);
            cook(&f, 2);
            let logged = log(&f);
            let recipe = recipe_of(&f, &logged[0]);
            (f, logged, recipe)
        };
        let one = |kcal| vec![("Beans mit Meat".to_owned(), kcal)];

        // On the plate, then in the log.
        let (f, logged, recipe) = cook_and_log();
        plate::add(&f.store, Uuid::now_v7(), 2, &recipe, &portions(1.0)).unwrap();
        undo(&f, &logged);
        assert_eq!(recipes(&f), one(200.0));
        let again = log(&f);
        assert_eq!((again.len(), recipes(&f)), (2, one(200.0)));
        assert!(again.iter().all(|id| recipe_of(&f, id) == recipe));
        // Undone too, a portion of it is on the plate.
        undo(&f, &again);
        assert_eq!((plate(&f).count(), recipes(&f)), (2, one(200.0)));

        // Edited, and not logged elsewhere.
        let (f, logged, recipe) = cook_and_log();
        let mut draft = recipe::draft(&f.store, &recipe).unwrap().unwrap();
        draft.portions = 4.0;
        recipe::update(&f.store, 3, &recipe, &draft).unwrap();
        undo(&f, &logged);
        assert_eq!(recipes(&f), one(100.0));
        let again = log(&f);
        assert_eq!(recipe_of(&f, &again[0]), recipe);
        assert_eq!((recipes(&f), eaten(&f)), (one(100.0), 200.0));

        // Its entry was deleted before.
        let (f, logged, _) = cook_and_log();
        log::delete(&f.store, 3, &logged[0]).unwrap();
        undo(&f, &logged);
        assert_eq!((recipes(&f).len(), plate(&f).is_empty()), (0, true));
    }

    #[test]
    fn the_same_dish_again_changes_its_recipe() {
        let f = Fixture::empty_store();
        let [beans, meat] = ["Beans", "Meat"].map(|name| f.food(name, 100.0));
        let cook_and_log = |of_beans: f64, name: &str| {
            for (food, quantity) in [(&meat, 1.0), (&beans, of_beans)] {
                plate::add(&f.store, Uuid::now_v7(), 1, food, &portions(quantity)).unwrap();
            }
            rename(&f.store, 1, &cook(&f, 1), name).unwrap();
            log(&f)
        };
        let is = |expected: &[(&str, f64)]| {
            let mut found = recipes(&f);
            found.sort_by(|a, b| a.1.total_cmp(&b.1));
            let found = found.iter().map(|(name, kcal)| (name.as_str(), *kcal));
            assert_eq!(found.collect::<Vec<_>>(), expected);
        };
        let first = cook_and_log(2.0, "Chili");
        let second = cook_and_log(4.0, "Chili");
        is(&[("Chili", 500.0)]);
        // The old day keeps what was eaten.
        assert_eq!(eaten(&f), 800.0);
        // It was there before the second one.
        undo(&f, &second);
        is(&[("Chili", 500.0)]);
        plate::clear(&f.store, 4).unwrap();
        cook_and_log(5.0, "Stew");
        is(&[("Chili", 500.0), ("Stew", 600.0)]);

        let recipe = recipe_of(&f, &first[0]);
        let draft = recipe::draft(&f.store, &recipe).unwrap().unwrap();
        recipe::update(&f.store, 3, &recipe, &draft).unwrap();
        cook_and_log(6.0, "Chili");
        is(&[("Chili", 500.0), ("Stew", 600.0), ("Chili", 700.0)]);
        cook_and_log(7.0, "Chili");
        is(&[("Chili", 500.0), ("Stew", 600.0), ("Chili", 800.0)]);
    }

    #[test]
    fn it_can_be_logged_to_make_room_and_comes_back() {
        let f = Fixture::empty_store();
        let bun = f.food("Bun", 200.0);
        let amount = portion();
        let put = |meal, first| {
            let to = Place { day: day(0), meal };
            let adding = Adding::Food(&bun, &amount);
            plate::put(&f.store, Uuid::now_v7, 1, day(0), to, &adding, first).unwrap()
        };
        put(LUNCH, None);
        put(LUNCH, None);
        cook(&f, 2);
        let plate::Answer::Done(done) = put(Meal::Dinner, Some(First::Log)) else {
            panic!("it asks again");
        };
        assert_eq!((eaten(&f), plate(&f).totals.kcal), (200.0, 200.0));
        plate::take_back(&f.store, Uuid::now_v7, 2, &done).unwrap();
        let on = plate(&f);
        assert_eq!((eaten(&f), on.totals.kcal, on.count()), (0.0, 200.0, 1));
        assert_eq!(on.place.map(|place| place.meal), Some(LUNCH));
    }
}
