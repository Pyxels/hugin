//! The plate: foods that are collected first and then logged together. There is one, without a day
//! or a meal, and nothing on it counts anywhere until it is logged.

use hugin_store::{Holding, Store};
use jiff::civil::Date;
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::food::{self, Amount, Food, FoodError, FoodId, Portion, Values};
use crate::kept::{LOG, PLATE, VALUES};
use crate::log::{self, Adjusted, Adjustment, Meal, Totals};
use crate::recipe::{self, Ingredient, RecipeError};

/// A food on the plate, as it was when it was put there.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub food: Food,
    pub amount: Amount,
}

impl Entry {
    pub fn values(&self) -> Values {
        self.food.values_of(&self.amount)
    }
}

#[derive(Debug, PartialEq)]
pub struct Plate {
    /// In the order they were put there.
    pub entries: Vec<Entry>,
    pub totals: Totals,
}

impl Plate {
    /// Each food once, with how many entries it has.
    pub fn foods(&self) -> Vec<(FoodId, u32)> {
        let mut foods: Vec<(FoodId, u32)> = Vec::new();
        for Entry { food, .. } in &self.entries {
            match foods.iter_mut().find(|(id, _)| *id == food.id) {
                Some((_, count)) => *count += 1,
                None => foods.push((food.id.clone(), 1)),
            }
        }
        foods
    }
}

pub fn read(store: &Store) -> Result<Plate, FoodError> {
    let entries = entries(store.conn())?;
    let mut foods = Vec::new();
    for Entry { id, food, amount } in &entries {
        foods.extend(PLATE.foods(store.conn(), id, food, amount)?);
    }
    Ok(Plate {
        entries,
        totals: Totals::of(&foods),
    })
}

/// How many entries are on the plate.
pub fn count(store: &Store) -> Result<u32, FoodError> {
    let sql = "SELECT count(*) FROM plate_entry WHERE deleted_at IS NULL";
    Ok(store.conn().query_row(sql, (), |row| row.get(0))?)
}

/// The foods on the plate, for the summary of an export. They alone are no reason to make one.
pub fn holding(store: &Store) -> Result<Holding, FoodError> {
    Ok(Holding {
        count: count(store)?,
        since: None,
    })
}

fn entries(conn: &Connection) -> Result<Vec<Entry>, FoodError> {
    let sql = "SELECT * FROM plate_entry WHERE deleted_at IS NULL ORDER BY id";
    let mut stmt = conn.prepare_cached(sql)?;
    let entries = stmt.query_map((), |row| {
        let Ingredient { food, amount } = Ingredient::read(row)?;
        let id = row.get("id")?;
        Ok(Entry { id, food, amount })
    })?;
    Ok(entries.collect::<Result<_, _>>()?)
}

/// What the sheet of an entry shows.
#[derive(Debug, PartialEq)]
pub struct Sheet {
    pub entry: Entry,
    /// The one it has, then the others its food has now.
    pub portions: Vec<Portion>,
}

/// None once the entry is gone.
pub fn sheet(store: &Store, id: &str) -> Result<Option<Sheet>, FoodError> {
    let entry = entries(store.conn())?.into_iter().find(|e| e.id == id);
    let Some(entry) = entry else {
        return Ok(None);
    };
    let portions = PLATE.portions(store, id, &entry.food, entry.amount.portion.as_ref())?;
    Ok(Some(Sheet { entry, portions }))
}

/// The meals of a day that something on the plate was repeated for or logged to before.
pub(crate) fn meals_for(conn: &Connection, day: Date) -> Result<Vec<Meal>, FoodError> {
    let sql = "SELECT DISTINCT meal FROM plate_entry WHERE deleted_at IS NULL AND day = ?1";
    let mut stmt = conn.prepare_cached(sql)?;
    let meals = stmt.query_map([day], |row| row.get(0))?;
    Ok(meals.collect::<Result<_, _>>()?)
}

/// Puts a food on the plate with the values it has now.
pub fn add(
    store: &Store,
    id: Uuid,
    now: i64,
    food: &FoodId,
    amount: &Amount,
) -> Result<(), FoodError> {
    let tx = store.conn().unchecked_transaction()?;
    find_and_insert(&tx, id, now, food, amount)?;
    tx.commit()?;
    Ok(())
}

/// Puts several foods on the plate, all or none, and returns their entries. Like [`add`], but one
/// that Claude estimated has the values it comes with.
pub fn add_all(
    store: &Store,
    mut new_id: impl FnMut() -> Uuid,
    now: i64,
    foods: &[Ingredient],
) -> Result<Vec<String>, FoodError> {
    let tx = store.conn().unchecked_transaction()?;
    let mut entries = Vec::new();
    for Ingredient { food, amount } in foods {
        let id = new_id();
        if matches!(food.id, FoodId::Estimate(_)) {
            food::name(&food.name)?;
            food.values.check(food.base)?;
            insert(&tx, id, now, food, amount)?;
        } else {
            find_and_insert(&tx, id, now, &food.id, amount)?;
        }
        entries.push(id.to_string());
    }
    tx.commit()?;
    Ok(entries)
}

/// Puts a recipe with other ingredients on the plate. Their foods and portions count as they are
/// now, so that one that changed since they were read is not taken for an adjustment.
pub fn add_adjusted(
    store: &Store,
    id: Uuid,
    now: i64,
    recipe: &FoodId,
    amount: &Amount,
    adjustment: &Adjustment,
) -> Result<Adjusted, RecipeError> {
    let tx = store.conn().unchecked_transaction()?;
    find_and_insert(&tx, id, now, recipe, amount)?;
    let given = adjustment.ingredients.iter().cloned();
    let adjustment = Adjustment {
        ingredients: given.map(|i| i.current(&tx)).collect::<Result<_, _>>()?,
        ..*adjustment
    };
    let adjusted = PLATE.adjust(&tx, now, &id.to_string(), &adjustment)?;
    tx.commit()?;
    Ok(adjusted)
}

fn find_and_insert(
    conn: &Connection,
    id: Uuid,
    now: i64,
    food: &FoodId,
    amount: &Amount,
) -> Result<(), FoodError> {
    let food = food::find(conn, food)?.ok_or(FoodError::UnknownFood)?;
    insert(conn, id, now, &food, amount)
}

fn insert(
    conn: &Connection,
    id: Uuid,
    now: i64,
    food: &Food,
    amount: &Amount,
) -> Result<(), FoodError> {
    amount.check()?;
    let recipe = recipe::find(conn, &food.id)?;
    let values = &food.values;
    let portion = amount.portion.as_ref();
    conn.execute(
        &format!(
            "INSERT INTO plate_entry (id, updated_at, {VALUES})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)"
        ),
        params![
            id.to_string(),
            now,
            food.id,
            food.name,
            food.base,
            values.kcal,
            values.protein,
            values.carbs,
            values.fat,
            values.fibre,
            values.sugar,
            values.salt,
            amount.quantity,
            portion.map(|p| &p.name),
            portion.map(|p| p.size),
            recipe.as_ref().and_then(|r| r.gram()).map(|gram| gram.size),
        ],
    )?;
    if let Some(recipe) = recipe {
        recipe::replace_ingredients(conn, PLATE.ingredient, &id.to_string(), &recipe.portion())?;
    }
    Ok(())
}

/// Gives an entry another amount. The food in it stays as it was put there.
pub fn update(store: &Store, now: i64, id: &str, amount: &Amount) -> Result<(), FoodError> {
    amount.check()?;
    let portion = amount.portion.as_ref();
    let changed = store.conn().execute(
        "UPDATE plate_entry SET quantity = ?1, portion_name = ?2, portion_size = ?3,
            updated_at = ?4
         WHERE id = ?5 AND deleted_at IS NULL",
        (
            amount.quantity,
            portion.map(|p| &p.name),
            portion.map(|p| p.size),
            now,
            id,
        ),
    )?;
    if changed == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows.into());
    }
    Ok(())
}

/// Takes entries off the plate, all or none.
pub fn remove(store: &Store, now: i64, ids: &[String]) -> Result<(), FoodError> {
    let tx = store.conn().unchecked_transaction()?;
    for id in ids {
        PLATE.delete(&tx, now, id)?;
    }
    tx.commit()?;
    Ok(())
}

/// Undoes [`remove`] for one entry.
pub fn put_back(store: &Store, now: i64, id: &str) -> Result<(), FoodError> {
    store.conn().execute(
        "UPDATE plate_entry SET updated_at = ?1, deleted_at = NULL WHERE id = ?2",
        (now, id),
    )?;
    Ok(())
}

pub fn clear(store: &Store, now: i64) -> Result<(), FoodError> {
    store.conn().execute(
        "UPDATE plate_entry SET updated_at = ?1, deleted_at = ?1 WHERE deleted_at IS NULL",
        [now],
    )?;
    Ok(())
}

/// Moves everything on the plate to a meal of the log, all or nothing, and returns the entries
/// there, for [`undo_log`]. They are none for an empty plate, as after a double tap.
pub fn log(
    store: &Store,
    mut new_id: impl FnMut() -> Uuid,
    now: i64,
    today: Date,
    day: Date,
    meal: Meal,
) -> Result<Vec<String>, FoodError> {
    if day > today {
        return Err(FoodError::FutureDay);
    }
    let tx = store.conn().unchecked_transaction()?;
    let mut logged = Vec::new();
    for Entry { id, .. } in entries(&tx)? {
        // The latest id is the last amount of its food, so it is one of now.
        let new = new_id().to_string();
        tx.execute(
            &format!(
                "INSERT INTO food_entry (id, day, meal, updated_at, {VALUES})
                 SELECT ?1, ?2, ?3, ?4, {VALUES} FROM plate_entry WHERE id = ?5"
            ),
            (&new, day, meal, now, &id),
        )?;
        PLATE.copy_ingredients(&tx, &id, &LOG, &new)?;
        PLATE.delete(&tx, now, &id)?;
        logged.push(new);
    }
    tx.commit()?;
    Ok(logged)
}

/// Moves what [`log`] logged back onto the plate, all or nothing, as it is by now. What was deleted
/// from the log since stays gone.
pub fn undo_log(
    store: &Store,
    mut new_id: impl FnMut() -> Uuid,
    now: i64,
    logged: &[String],
) -> Result<(), FoodError> {
    let tx = store.conn().unchecked_transaction()?;
    for id in logged {
        if let Some(place) = log::place(&tx, id)? {
            copy_logged(&tx, new_id(), now, id, place)?;
            LOG.delete(&tx, now, id)?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Puts what `meal` was on the day before `day` on the plate too, as it was logged, all or nothing.
/// Returns the entries on the plate.
pub fn repeat(
    store: &Store,
    mut new_id: impl FnMut() -> Uuid,
    now: i64,
    day: Date,
    meal: Meal,
) -> Result<Vec<String>, FoodError> {
    let tx = store.conn().unchecked_transaction()?;
    let mut entries = Vec::new();
    for entry in log::of_day_before(&tx, day)? {
        if entry.meal == meal {
            let id = new_id();
            copy_logged(&tx, id, now, &entry.id, (day, meal))?;
            entries.push(id.to_string());
        }
    }
    tx.commit()?;
    Ok(entries)
}

/// Puts an entry of the log on the plate as it is there, for a meal.
fn copy_logged(
    conn: &Connection,
    new: Uuid,
    now: i64,
    logged: &str,
    (day, meal): (Date, Meal),
) -> Result<(), FoodError> {
    let new = new.to_string();
    conn.execute(
        &format!(
            "INSERT INTO plate_entry (id, updated_at, day, meal, {VALUES})
             SELECT ?1, ?2, ?3, ?4, {VALUES} FROM food_entry WHERE id = ?5"
        ),
        (&new, now, day, meal, logged),
    )?;
    LOG.copy_ingredients(conn, logged, &PLATE, &new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day as nth};
    use crate::food::{Base, Draft};
    use crate::log::Sum;
    use crate::target::{Choice, Goal};
    use crate::{days, plan, search};
    use jiff::civil::date;

    const TODAY: Date = date(2026, 3, 1);

    fn store() -> Store {
        Store::open_in_memory(&[hugin_store::setting::MIGRATIONS, crate::MIGRATIONS]).unwrap()
    }

    fn draft(name: &str, base: Base, kcal: f64, sugar: Option<f64>) -> Draft {
        Draft {
            name: name.to_owned(),
            base,
            values: Values {
                kcal,
                protein: 10.0,
                carbs: 4.0,
                fat: 0.5,
                fibre: None,
                sugar,
                salt: Some(0.0),
            },
        }
    }

    fn own(store: &Store, name: &str, base: Base, kcal: f64, sugar: Option<f64>) -> FoodId {
        food::create(store, Uuid::now_v7(), 1, &draft(name, base, kcal, sugar)).unwrap()
    }

    fn plain(quantity: f64) -> Amount {
        let portion = None;
        Amount { quantity, portion }
    }

    fn put(store: &Store, food: &FoodId, amount: Amount) -> String {
        let id = Uuid::now_v7();
        add(store, id, 1, food, &amount).unwrap();
        id.to_string()
    }

    fn log_to(store: &Store, meal: Meal) -> Vec<String> {
        super::log(store, Uuid::now_v7, 2, TODAY, TODAY, meal).unwrap()
    }

    fn undo(store: &Store, logged: &[String]) {
        undo_log(store, Uuid::now_v7, 3, logged).unwrap();
    }

    /// Names, amounts and kcal.
    fn on_plate(store: &Store) -> Vec<(String, f64, f64)> {
        let entries = read(store).unwrap().entries.into_iter();
        let row = |e: Entry| (e.food.name.clone(), e.amount.quantity, e.values().kcal);
        entries.map(row).collect()
    }

    fn eaten(store: &Store) -> Option<f64> {
        log::summary(store, TODAY)
            .unwrap()
            .map(|totals| totals.kcal)
    }

    #[test]
    fn it_adds_up_and_says_which_totals_lack_a_value() {
        let store = store();
        let empty = read(&store).unwrap();
        assert_eq!((empty.entries.len(), empty.totals.kcal), (0, 0.0));
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, Some(4.0));
        let juice = own(&store, "Juice", Base::Millilitre, 40.0, Some(9.0));
        let bun = own(&store, "Bun", Base::Portion, 200.0, None);
        put(&store, &skyr, plain(150.0));
        let cup = Portion {
            name: "cup".to_owned(),
            size: 250.0,
        };
        let cup = Amount {
            quantity: 2.0,
            portion: Some(cup),
        };
        put(&store, &juice, cup);
        let sum = |grams, is_complete| Sum { grams, is_complete };
        assert_eq!(read(&store).unwrap().totals.sugar, sum(Some(51.0), true));
        put(&store, &bun, plain(0.5));
        put(&store, &skyr, plain(50.0));

        let plate = read(&store).unwrap();
        // 90, 200, 100 and 30 kcal.
        assert_eq!(plate.totals.kcal, 420.0);
        assert_eq!(plate.totals.sugar, sum(Some(53.0), false));
        assert_eq!(plate.totals.fibre, sum(None, false));
        assert_eq!(plate.totals.salt, sum(Some(0.0), true));
        assert_eq!(plate.foods(), [(skyr, 2), (juice, 1), (bun, 1)]);
        assert_eq!(count(&store).unwrap(), 4);
    }

    #[test]
    fn it_counts_nowhere_until_it_is_logged_as_a_whole() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        let bun = own(&store, "Bun", Base::Portion, 200.0, None);
        let first = put(&store, &skyr, plain(100.0));
        put(&store, &bun, plain(2.0));
        put(&store, &skyr, plain(150.0));
        let recent = || search::search(&store, "").unwrap();
        let open = || days::open_meals(&store, TODAY).unwrap();
        assert_eq!((eaten(&store), recent().len()), (None, 0));
        assert_eq!(open(), [Meal::Breakfast, Meal::Lunch, Meal::Dinner]);
        assert_eq!(log::holding(&store).unwrap().count, 0);

        let logged = log_to(&store, Meal::Lunch);
        assert_eq!(eaten(&store), Some(550.0));
        let day = log::day(&store, TODAY).unwrap();
        let in_order = [&day.meals[1].entries[0].food.id, &recent()[0].food.id];
        assert_eq!(in_order, [&skyr, &skyr]);
        assert_eq!(recent()[0].last, Some(plain(150.0)));
        assert_eq!(count(&store).unwrap(), 0);
        // The second tap of a double tap.
        assert!(log_to(&store, Meal::Lunch).is_empty());
        assert_eq!(eaten(&store), Some(550.0));

        undo(&store, &logged);
        assert_eq!((eaten(&store), recent().len()), (None, 0));
        let quantities: Vec<_> = on_plate(&store).into_iter().map(|e| e.1).collect();
        assert_eq!(quantities, [100.0, 2.0, 150.0]);
        undo(&store, &logged);
        assert_eq!(count(&store).unwrap(), 3);
        // The old entry is gone, the one that came back is another.
        assert_eq!(sheet(&store, &first).unwrap(), None);
    }

    #[test]
    fn nothing_is_logged_if_not_everything_is() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        put(&store, &skyr, plain(100.0));
        let tomorrow = date(2026, 3, 2);
        let refused = super::log(&store, Uuid::now_v7, 2, TODAY, tomorrow, Meal::Lunch);
        assert!(matches!(refused, Err(FoodError::FutureDay)));
        put(&store, &skyr, plain(50.0));
        // The second entry cannot get the id of the first.
        let id = Uuid::now_v7();
        assert!(super::log(&store, || id, 2, TODAY, TODAY, Meal::Lunch).is_err());
        assert_eq!((eaten(&store), count(&store).unwrap()), (None, 2));
    }

    #[test]
    fn undoing_brings_back_what_the_log_holds_by_then() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        put(&store, &skyr, plain(100.0));
        put(&store, &skyr, plain(200.0));
        let logged = log_to(&store, Meal::Lunch);
        log::delete(&store, 3, &logged[0]).unwrap();
        log::update(&store, 3, &logged[1], Meal::Dinner, &plain(50.0)).unwrap();
        undo(&store, &logged);
        assert_eq!(on_plate(&store), [("Skyr".to_owned(), 50.0, 30.0)]);
        assert_eq!(eaten(&store), None);
    }

    #[test]
    fn a_food_keeps_its_values_when_it_changes_or_goes_meanwhile() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        let bun = own(&store, "Bun", Base::Portion, 200.0, None);
        let first = put(&store, &skyr, plain(100.0));
        put(&store, &bun, plain(1.0));
        food::update(&store, 2, &skyr, &draft("New", Base::Portion, 500.0, None)).unwrap();
        food::delete(&store, 2, &bun).unwrap();
        update(&store, 2, &first, &plain(200.0)).unwrap();
        let before = [
            ("Skyr".to_owned(), 200.0, 120.0),
            ("Bun".to_owned(), 1.0, 200.0),
        ];
        assert_eq!(on_plate(&store), before);
        let logged = log_to(&store, Meal::Lunch);
        assert_eq!(eaten(&store), Some(320.0));
        undo(&store, &logged);
        assert_eq!(on_plate(&store), before);
    }

    #[test]
    fn a_meal_comes_again_as_it_was_logged_the_day_before() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        let bun = own(&store, "Bun", Base::Portion, 200.0, None);
        let part = |id: &FoodId, quantity| Ingredient {
            food: food::sheet(&store, id).unwrap().unwrap().food,
            amount: plain(quantity),
        };
        let recipe = recipe::Draft {
            name: "Bowl".to_owned(),
            ingredients: vec![part(&skyr, 100.0)],
            portions: 1.0,
            weight: None,
        };
        let bowl = recipe::create(&store, Uuid::now_v7(), 1, &recipe).unwrap();
        let more = Adjustment {
            ingredients: vec![part(&skyr, 200.0), part(&bun, 1.0)],
            updates_recipe: false,
        };
        put(&store, &skyr, plain(150.0));
        add_adjusted(&store, Uuid::now_v7(), 1, &bowl, &plain(1.0), &more).unwrap();
        let yesterday = date(2026, 2, 28);
        super::log(&store, Uuid::now_v7, 2, TODAY, yesterday, Meal::Lunch).unwrap();
        put(&store, &bun, plain(1.0));
        super::log(&store, Uuid::now_v7, 2, TODAY, yesterday, Meal::Dinner).unwrap();
        food::update(&store, 3, &skyr, &draft("New", Base::Gram, 500.0, None)).unwrap();
        recipe::delete(&store, 3, &bowl).unwrap();

        let offered = |day| {
            let meals = log::day(&store, day).unwrap().meals;
            meals.map(|meal| meal.can_repeat)
        };
        assert_eq!(offered(TODAY), [false, true, true, false]);
        // That day has the meal itself, and none before it.
        assert_eq!(offered(yesterday), [false; 4]);
        let again = |meal| repeat(&store, Uuid::now_v7, 4, TODAY, meal).unwrap();
        assert!(again(Meal::Breakfast).is_empty());

        // Added to what is there, in the order and with the values of the day before.
        put(&store, &bun, plain(2.0));
        let added = again(Meal::Lunch);
        let bowl = ("Bowl".to_owned(), 1.0, 320.0);
        // Not twice, also when some were taken off.
        assert_eq!(offered(TODAY), [false, false, true, false]);
        let on = [
            ("Bun".to_owned(), 2.0, 400.0),
            ("Skyr".to_owned(), 150.0, 90.0),
            bowl.clone(),
        ];
        assert_eq!(on_plate(&store), on);
        assert_eq!(read(&store).unwrap().totals.kcal, 810.0);
        remove(&store, 5, &added[..1]).unwrap();
        assert!(!offered(TODAY)[1]);
        let logged = log_to(&store, Meal::Lunch);
        let there = log::sheet(&store, &logged[1]).unwrap().unwrap();
        assert_eq!(
            (there.entry.food.name, there.ingredients.len()),
            (bowl.0, 2)
        );
        // Nothing left the day before, and the meal is no longer empty.
        let before = log::day(&store, yesterday).unwrap().totals.kcal;
        assert_eq!((before, offered(TODAY)[1]), (610.0, false));
        // Undone it is empty again, but its foods are on the plate until they are taken off.
        undo(&store, &logged);
        assert_eq!(offered(TODAY), [false, false, true, false]);
        clear(&store, 6).unwrap();
        assert_eq!(offered(TODAY), [false, true, true, false]);
    }

    #[test]
    fn a_food_taken_off_can_be_put_back_in_its_place() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        let ids = [100.0, 200.0, 300.0].map(|g| put(&store, &skyr, plain(g)));
        remove(&store, 2, &ids[1..2]).unwrap();
        assert_eq!(read(&store).unwrap().totals.kcal, 240.0);
        assert!(update(&store, 2, &ids[1], &plain(1.0)).is_err());
        assert!(update(&store, 2, &ids[0], &plain(0.0)).is_err());
        put_back(&store, 3, &ids[1]).unwrap();
        let quantities: Vec<_> = on_plate(&store).into_iter().map(|e| e.1).collect();
        assert_eq!(quantities, [100.0, 200.0, 300.0]);
        clear(&store, 4).unwrap();
        assert!(log_to(&store, Meal::Lunch).is_empty());
    }

    #[test]
    fn a_recipe_goes_through_the_plate_with_its_ingredients_and_grams() {
        let store = store();
        let rice = own(&store, "Rice", Base::Gram, 100.0, None);
        let beans = own(&store, "Beans", Base::Gram, 200.0, None);
        let part = |id: &FoodId, grams| Ingredient {
            food: food::sheet(&store, id).unwrap().unwrap().food,
            amount: plain(grams),
        };
        // 2 portions of 250 g with 400 kcal.
        let recipe = recipe::Draft {
            name: "Bowl".to_owned(),
            ingredients: vec![part(&rice, 400.0), part(&beans, 200.0)],
            portions: 2.0,
            weight: Some(500.0),
        };
        let bowl = recipe::create(&store, Uuid::now_v7(), 1, &recipe).unwrap();
        // One portion with half the beans, only this time.
        let less = Adjustment {
            ingredients: vec![part(&rice, 200.0), part(&beans, 50.0)],
            updates_recipe: false,
        };
        let id = Uuid::now_v7();
        add_adjusted(&store, id, 1, &bowl, &plain(1.0), &less).unwrap();
        recipe::delete(&store, 2, &bowl).unwrap();
        assert_eq!(read(&store).unwrap().totals.kcal, 300.0);

        // Its grams are still those of the dish it was.
        let portions = |id: &str| sheet(&store, id).unwrap().unwrap().portions;
        let gram = portions(&id.to_string()).remove(0);
        assert_eq!((gram.name.as_str(), gram.size), (food::GRAM, 0.004));
        let logged = log_to(&store, Meal::Lunch);
        let there = log::sheet(&store, &logged[0]).unwrap().unwrap();
        assert_eq!((there.portions.len(), there.ingredients.len()), (1, 2));
        assert_eq!(eaten(&store), Some(300.0));
        // What it had before is still known, for updating the recipe later.
        let original = |kept: &crate::kept::Kept, id: &str| {
            let original = recipe::original(store.conn(), kept.original, id).unwrap();
            original.map_or(0, |totals| totals.len())
        };
        assert_eq!(original(&LOG, &logged[0]), 2);
        undo(&store, &logged);
        let back = read(&store).unwrap();
        assert_eq!(back.totals.kcal, 300.0);
        assert_eq!(portions(&back.entries[0].id), [gram]);
        assert_eq!(original(&PLATE, &back.entries[0].id), 2);
    }

    #[test]
    fn the_target_shows_what_is_left_after_the_plate_and_ignores_it_otherwise() {
        let f = Fixture::empty_store();
        let after = |f: &Fixture| {
            let totals = read(&f.store).unwrap().totals;
            let day = plan::day_after(&f.store, nth(0), &totals).unwrap();
            day.map(|day| day.left)
        };
        let bun = own(&f.store, "Bun", Base::Portion, 300.4, None);
        put(&f.store, &bun, plain(1.0));
        assert_eq!(after(&f), None);

        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Hold));
        f.eat(0, 2000.4);
        let bun = own(&f.store, "Bun", Base::Portion, 300.4, None);
        put(&f.store, &bun, plain(1.0));
        let day = plan::day(&f.store, nth(0)).unwrap().unwrap();
        // 2300.8 of 2400 kcal: rounded once, not each part.
        assert_eq!((day.left, after(&f)), (400, Some(99)));
        put(&f.store, &bun, plain(1.0));
        assert_eq!(after(&f), Some(-201));
    }
}
