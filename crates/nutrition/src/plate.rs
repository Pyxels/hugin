//! The plate: foods that are collected first and then logged together. There is one, for one day and
//! meal, and nothing on it counts anywhere until it is logged.

use hugin_store::{Holding, Store};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Params, params};
use uuid::Uuid;

use crate::dish::{self, Dish};
use crate::food::{self, Amount, Food, FoodError, FoodId, Portion, Values};
use crate::kept::{LOG, PLATE, VALUES};
use crate::log::{self, Adjusted, Adjustment, Meal, Place, Totals};
use crate::meals::Names;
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
    /// The day and meal of its first food. None while nothing on it was put there for a meal.
    pub place: Option<Place>,
    pub dishes: Vec<Dish>,
    /// Those in no dish, in the order they were put there.
    pub entries: Vec<Entry>,
    /// Of what is eaten.
    pub totals: Totals,
}

impl Plate {
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    pub fn names(&self) -> Names {
        let dishes = self.dishes.iter().map(|dish| (&*dish.name, dish.kcal()));
        let entries = self.entries.iter();
        let entries = entries.map(|e| (&*e.food.name, e.values().kcal));
        Names::of(dishes.chain(entries))
    }

    /// How many foods it has, a dish as one.
    pub fn count(&self) -> u32 {
        (self.dishes.len() + self.entries.len()) as u32
    }

    /// Whether to offer [`dish::cook`].
    pub fn can_cook(&self) -> bool {
        self.dishes.is_empty() && self.entries.len() > 1
    }

    /// Each food once, also those in a dish, with how many entries it has.
    pub fn foods(&self) -> Vec<(FoodId, u32)> {
        let mut foods: Vec<(FoodId, u32)> = Vec::new();
        let in_dishes = self.dishes.iter().flat_map(|dish| &dish.entries);
        for Entry { food, .. } in in_dishes.chain(&self.entries) {
            match foods.iter_mut().find(|(id, _)| *id == food.id) {
                Some((_, count)) => *count += 1,
                None => foods.push((food.id.clone(), 1)),
            }
        }
        foods
    }
}

pub fn read(store: &Store) -> Result<Plate, FoodError> {
    let (dishes, entries) = dish::split(store.conn(), entries(store.conn())?)?;
    let mut foods: Vec<_> = dishes.iter().flat_map(Dish::foods).collect();
    for Entry { id, food, amount } in &entries {
        foods.extend(PLATE.foods(store.conn(), id, food, amount)?);
    }
    Ok(Plate {
        place: place(store.conn())?,
        dishes,
        entries,
        totals: Totals::of(&foods),
    })
}

/// Where the plate will be logged to.
fn place(conn: &Connection) -> Result<Option<Place>, FoodError> {
    place_where(conn, "deleted_at IS NULL", ())
}

fn place_where(
    conn: &Connection,
    filter: &str,
    params: impl Params,
) -> Result<Option<Place>, FoodError> {
    let sql = format!(
        "SELECT day, meal FROM plate_entry
         WHERE {filter} AND day IS NOT NULL AND meal IS NOT NULL ORDER BY id LIMIT 1"
    );
    let place = conn.query_row(&sql, params, |row| {
        Ok(Place {
            day: row.get(0)?,
            meal: row.get(1)?,
        })
    });
    Ok(place.optional()?)
}

/// Gives the plate another day and meal.
pub fn move_to(store: &Store, now: i64, today: Date, to: Place) -> Result<(), FoodError> {
    if to.day > today {
        return Err(FoodError::FutureDay);
    }
    Ok(set_place(store.conn(), now, to)?)
}

fn set_place(conn: &Connection, now: i64, to: Place) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE plate_entry SET day = ?1, meal = ?2, updated_at = ?3
         WHERE deleted_at IS NULL AND (day IS NOT ?1 OR meal IS NOT ?2)",
        (to.day, to.meal, now),
    )?;
    Ok(())
}

/// How many foods are on the plate, a dish as one.
pub fn count(store: &Store) -> Result<u32, FoodError> {
    let sql = "SELECT count(DISTINCT coalesce(dish, id)) FROM plate_entry WHERE deleted_at IS NULL";
    Ok(store.conn().query_row(sql, (), |row| row.get(0))?)
}

/// The foods on the plate, for the summary of an export. They alone are no reason to make one.
pub fn holding(store: &Store) -> Result<Holding, FoodError> {
    Ok(Holding {
        count: count(store)?,
        since: None,
    })
}

/// Each with its dish.
fn entries(conn: &Connection) -> Result<Vec<(Option<String>, Entry)>, FoodError> {
    let sql = "SELECT * FROM plate_entry WHERE deleted_at IS NULL ORDER BY id";
    let mut stmt = conn.prepare_cached(sql)?;
    let entries = stmt.query_map((), |row| {
        let Ingredient { food, amount } = Ingredient::read(row)?;
        let id = row.get("id")?;
        Ok((row.get("dish")?, Entry { id, food, amount }))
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
    let mut entries = entries(store.conn())?.into_iter();
    let Some((_, entry)) = entries.find(|(_, entry)| entry.id == id) else {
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

/// What [`put`] puts on the plate.
pub enum Adding<'a> {
    /// With the values it has now.
    Food(&'a FoodId, &'a Amount),
    /// As in [`add_all`].
    Foods(&'a [Ingredient]),
    /// As in [`add_adjusted`].
    Adjusted(&'a FoodId, &'a Amount, &'a Adjustment),
    /// Entries of the log, with the amounts and values they have there, also if their foods were
    /// changed or deleted since.
    Logged(&'a [String]),
}

/// What happens to a plate that waits for another meal before something is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum First {
    /// It is logged to its own meal.
    Log,
    /// It goes to the new meal, and the new food beside it.
    Move,
}

/// What [`put`] did, for [`take_back`].
#[derive(Debug, Clone, PartialEq)]
pub struct Put {
    /// The new entries on the plate.
    pub entries: Vec<String>,
    /// The entries in the log of what waited before.
    pub logged: Vec<String>,
    /// Where the plate was before it was moved.
    pub moved_from: Option<Place>,
    pub adjusted: Adjusted,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Done(Put),
    /// Nothing happened yet: the plate waits for this other meal.
    Waits(Place),
}

/// Puts something on the plate for a meal, all or nothing. While the plate waits for another one it
/// asks what to do `first`.
pub fn put(
    store: &Store,
    mut new_id: impl FnMut() -> Uuid,
    now: i64,
    today: Date,
    to: Place,
    adding: &Adding<'_>,
    first: Option<First>,
) -> Result<Answer, RecipeError> {
    if to.day > today {
        return Err(FoodError::FutureDay.into());
    }
    let tx = store.transaction()?;
    let (mut logged, mut moved_from) = (Vec::new(), None);
    if let Some(waits) = place(&tx)?.filter(|waits| *waits != to) {
        match first {
            None => return Ok(Answer::Waits(waits)),
            Some(First::Log) => {
                logged = log(store, &mut new_id, now, today, waits.day, waits.meal)?;
            }
            Some(First::Move) => moved_from = Some(waits),
        }
    }
    let mut adjusted = Adjusted::Done;
    let entries = match adding {
        Adding::Food(food, amount) => {
            let id = new_id();
            find_and_insert(&tx, id, now, food, amount)?;
            vec![id.to_string()]
        }
        Adding::Foods(foods) => add_all(store, &mut new_id, now, foods)?,
        Adding::Adjusted(recipe, amount, adjustment) => {
            let id = new_id();
            adjusted = add_adjusted(store, id, now, recipe, amount, adjustment)?;
            vec![id.to_string()]
        }
        Adding::Logged(ids) => {
            let mut entries = Vec::new();
            for logged in *ids {
                let id = new_id();
                copy_logged(&tx, id, now, logged, to)?;
                entries.push(id.to_string());
            }
            entries
        }
    };
    set_place(&tx, now, to)?;
    tx.commit()?;
    Ok(Answer::Done(Put {
        entries,
        logged,
        moved_from,
        adjusted,
    }))
}

/// Undoes [`put`]: the new entries go, and what waited is back where it was.
pub fn take_back(
    store: &Store,
    new_id: impl FnMut() -> Uuid,
    now: i64,
    put: &Put,
) -> Result<(), FoodError> {
    let tx = store.transaction()?;
    remove(store, now, &put.entries)?;
    if let Some(from) = put.moved_from {
        set_place(&tx, now, from)?;
    }
    undo_log(store, new_id, now, &put.logged)?;
    Ok(tx.commit()?)
}

/// Puts a food on the plate with the values it has now.
pub fn add(
    store: &Store,
    id: Uuid,
    now: i64,
    food: &FoodId,
    amount: &Amount,
) -> Result<(), FoodError> {
    let tx = store.transaction()?;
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
    let tx = store.transaction()?;
    let mut entries = Vec::new();
    for Ingredient { food, amount } in foods {
        let id = new_id();
        if matches!(food.id, FoodId::Estimate(_)) {
            food::name(&food.name)?;
            food.values.check(food.base)?;
            insert_food(&tx, id, now, food.clone(), amount)?;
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
    let tx = store.transaction()?;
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
    insert_food(conn, id, now, food, amount)
}

fn insert_food(
    conn: &Connection,
    id: Uuid,
    now: i64,
    food: Food,
    amount: &Amount,
) -> Result<(), FoodError> {
    let recipe = recipe::find(conn, &food.id)?;
    let entry = Entry {
        id: id.to_string(),
        food,
        amount: amount.clone(),
    };
    insert(conn, &entry, now, recipe.as_ref())
}

/// `recipe` is the one its food is, if it is one.
pub(crate) fn insert(
    conn: &Connection,
    Entry { id, food, amount }: &Entry,
    now: i64,
    recipe: Option<&recipe::Draft>,
) -> Result<(), FoodError> {
    amount.check()?;
    let values = &food.values;
    let portion = amount.portion.as_ref();
    conn.execute(
        &format!(
            "INSERT INTO plate_entry (id, updated_at, {VALUES})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)"
        ),
        params![
            id,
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
            recipe.and_then(|r| r.gram()).map(|gram| gram.size),
        ],
    )?;
    if let Some(recipe) = recipe {
        recipe::replace_ingredients(conn, PLATE.ingredient, id, &recipe.portion())?;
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
    let tx = store.transaction()?;
    for id in ids {
        PLATE.delete(&tx, now, id)?;
    }
    tx.commit()?;
    Ok(())
}

/// Undoes [`remove`] for one entry. The plate can be for another meal by now.
pub fn put_back(store: &Store, now: i64, id: &str) -> Result<(), FoodError> {
    let tx = store.transaction()?;
    let place = place(&tx)?;
    tx.execute(
        "UPDATE plate_entry SET updated_at = ?1, deleted_at = NULL WHERE id = ?2",
        (now, id),
    )?;
    if let Some(place) = place {
        set_place(&tx, now, place)?;
    }
    Ok(tx.commit()?)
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
    let tx = store.transaction()?;
    let mut logged = Vec::new();
    let (dishes, entries) = dish::split(&tx, entries(&tx)?)?;
    for dish in dishes {
        let entry = dish::save(&tx, new_id(), now, &dish)?;
        let new = new_id().to_string();
        let kept = std::iter::once(&entry).chain(&dish.entries);
        let kept: Vec<&str> = kept.map(|entry| entry.id.as_str()).collect();
        log_entry(&tx, now, Place { day, meal }, &new, &kept)?;
        logged.push(new);
    }
    for Entry { id, .. } in entries {
        // The latest id is the last amount of its food, so it is one of now.
        let new = new_id().to_string();
        log_entry(&tx, now, Place { day, meal }, &new, &[&id])?;
        logged.push(new);
    }
    tx.commit()?;
    Ok(logged)
}

/// Copies the first of the entries of the plate to the log as `new`, which takes them all off.
fn log_entry(
    conn: &Connection,
    now: i64,
    Place { day, meal }: Place,
    new: &str,
    entries: &[&str],
) -> Result<(), FoodError> {
    conn.execute(
        &format!(
            "INSERT INTO food_entry (id, day, meal, updated_at, {VALUES})
             SELECT ?1, ?2, ?3, ?4, {VALUES} FROM plate_entry WHERE id = ?5"
        ),
        (new, day, meal, now, entries[0]),
    )?;
    PLATE.copy_ingredients(conn, entries[0], &LOG, new)?;
    for id in entries {
        PLATE.delete(conn, now, id)?;
        conn.execute(
            "UPDATE plate_entry SET logged = ?1 WHERE id = ?2",
            [new, *id],
        )?;
    }
    Ok(())
}

/// Moves what [`log`] logged back onto the plate, all or nothing, as it is by now. Of a dish that is
/// how much was eaten: its foods come back as they were, and its recipe goes unless it is used or
/// was edited. What was deleted from the log since stays gone. The plate is for the meal it was for before, or stays for the one it
/// is for by now.
pub fn undo_log(
    store: &Store,
    mut new_id: impl FnMut() -> Uuid,
    now: i64,
    logged: &[String],
) -> Result<(), FoodError> {
    let tx = store.transaction()?;
    let waits = place(&tx)?;
    for id in logged {
        let dish = dish::of_logged(&tx, id)?;
        if let Some(entry) = log::one(&tx, id)? {
            let before = place_where(&tx, "logged = ?1", [id])?;
            let place = waits.or(before).unwrap_or(Place {
                day: entry.day,
                meal: entry.meal,
            });
            if let Some(dish) = &dish {
                dish::unsave(&tx, now, dish, &entry, place)?;
            } else {
                copy_logged(&tx, new_id(), now, id, place)?;
                LOG.delete(&tx, now, id)?;
            }
        }
        if let Some(dish) = dish {
            recipe::uncook(&tx, now, &dish)?;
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
    let tx = store.transaction()?;
    let mut entries = Vec::new();
    for entry in log::of_day_before(&tx, day)? {
        if entry.meal == meal {
            let id = new_id();
            copy_logged(&tx, id, now, &entry.id, Place { day, meal })?;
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
    Place { day, meal }: Place,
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
        // Also when they went to another meal than the plate was for.
        undo(&store, &log_to(&store, Meal::Dinner));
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

    #[test]
    fn it_keeps_its_day_and_meal_and_asks_before_another() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        let amount = plain(100.0);
        let put_first = |to, first| {
            let adding = Adding::Food(&skyr, &amount);
            super::put(&store, Uuid::now_v7, 1, TODAY, to, &adding, first).unwrap()
        };
        let state = || {
            let plate = read(&store).unwrap();
            (plate.place, plate.count(), eaten(&store))
        };
        // The evening of the last day of February goes on until 4:00.
        let dinner = log::place_at(TODAY.at(3, 59, 0, 0));
        let breakfast = log::place_at(TODAY.at(4, 0, 0, 0));
        assert_eq!(dinner.day, date(2026, 2, 28));
        put_first(dinner, None);
        assert_eq!(put_first(breakfast, None), Answer::Waits(dinner));
        assert_eq!(state(), (Some(dinner), 1, None));

        let Answer::Done(moved) = put_first(breakfast, Some(First::Move)) else {
            panic!("it asks again");
        };
        assert_eq!(state(), (Some(breakfast), 2, None));
        take_back(&store, Uuid::now_v7, 2, &moved).unwrap();
        assert_eq!(state(), (Some(dinner), 1, None));

        let Answer::Done(logged) = put_first(breakfast, Some(First::Log)) else {
            panic!("it asks again");
        };
        assert_eq!(state(), (Some(breakfast), 1, None));
        assert_eq!(
            log::place(store.conn(), &logged.logged[0]).unwrap(),
            Some(dinner)
        );
        take_back(&store, Uuid::now_v7, 2, &logged).unwrap();
        assert_eq!(state(), (Some(dinner), 1, None));

        move_to(&store, 3, TODAY, breakfast).unwrap();
        assert_eq!(state().0, Some(breakfast));
        let tomorrow = Place {
            day: date(2026, 3, 2),
            ..breakfast
        };
        assert!(matches!(
            move_to(&store, 3, TODAY, tomorrow),
            Err(FoodError::FutureDay)
        ));
        // Emptied it is free for any meal, and what comes back joins that one.
        let id = read(&store).unwrap().entries[0].id.clone();
        clear(&store, 4).unwrap();
        assert!(matches!(put_first(dinner, None), Answer::Done(_)));
        put_back(&store, 5, &id).unwrap();
        assert_eq!(state(), (Some(dinner), 2, None));
    }

    #[test]
    fn a_plate_without_a_meal_gets_the_first_one() {
        let store = store();
        let skyr = own(&store, "Skyr", Base::Gram, 60.0, None);
        put(&store, &skyr, plain(100.0));
        assert_eq!(read(&store).unwrap().place, None);
        let lunch = Place {
            day: TODAY,
            meal: Meal::Lunch,
        };
        let adding = Adding::Food(&skyr, &plain(50.0));
        super::put(&store, Uuid::now_v7, 1, TODAY, lunch, &adding, None).unwrap();
        let plate = read(&store).unwrap();
        assert_eq!((plate.place, plate.count()), (Some(lunch), 2));
    }
}
