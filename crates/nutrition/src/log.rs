//! The food log: what was eaten on a day, by meal, and the day's totals.

use hugin_store::{Holding, Store, day};
use jiff::civil::{Date, DateTime, Time, time};
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Params, Row};
#[cfg(test)]
use uuid::Uuid;

use crate::food::{self, Amount, Food, FoodError, FoodId, Portion, Values};
use crate::kept::LOG;
use crate::recipe::{self, Ingredient, RecipeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meal {
    Breakfast,
    Lunch,
    Dinner,
    Snacks,
}

impl Meal {
    /// In the order the Food screen shows them.
    pub const ALL: [Self; 4] = [Self::Breakfast, Self::Lunch, Self::Dinner, Self::Snacks];

    /// In the order of the day.
    pub const OF_DAY: [Self; 4] = [Self::Breakfast, Self::Lunch, Self::Snacks, Self::Dinner];

    fn at(now: Time) -> Self {
        if now < time(11, 0, 0, 0) {
            Self::Breakfast
        } else if now < time(15, 0, 0, 0) {
            Self::Lunch
        } else if now < time(17, 30, 0, 0) {
            Self::Snacks
        } else {
            Self::Dinner
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Breakfast => "breakfast",
            Self::Lunch => "lunch",
            Self::Dinner => "dinner",
            Self::Snacks => "snacks",
        }
    }
}

impl ToSql for Meal {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        self.name().to_sql(a)
    }
}

impl FromSql for Meal {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let stored = value.as_str()?;
        let meal = Self::ALL.into_iter().find(|meal| meal.name() == stored);
        meal.ok_or(FromSqlError::InvalidType)
    }
}

/// A day and meal to log to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub day: Date,
    pub meal: Meal,
}

/// Where to log to at a local time, the likely one first. Until 4:00 the evening before goes on, so
/// both days are offered.
pub fn places(at: DateTime) -> Vec<Place> {
    let today = Place {
        day: at.date(),
        meal: Meal::at(at.time()),
    };
    let evening = Place {
        day: day::of_evening(at),
        meal: Meal::Dinner,
    };
    if evening.day == today.day {
        vec![today]
    } else {
        vec![evening, today]
    }
}

/// The likely one of [`places`].
pub fn place_at(at: DateTime) -> Place {
    places(at)[0]
}

/// Something eaten, with the food as it was then.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub day: Date,
    pub meal: Meal,
    pub food: Food,
    pub amount: Amount,
}

impl Entry {
    pub fn values(&self) -> Values {
        self.food.values_of(&self.amount)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Totals {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fibre: Sum,
    pub sugar: Sum,
    pub salt: Sum,
}

/// A total of a value that some foods do not have, also an ingredient of a recipe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sum {
    /// Of the foods that have it, None if there are some and none has.
    pub grams: Option<f64>,
    pub is_complete: bool,
}

impl Totals {
    /// Also of what a recipe holds, for its form and its amount sheet.
    pub fn of(foods: &[Ingredient]) -> Self {
        let values = foods.iter().map(|i| i.food.values_of(&i.amount));
        let values: Vec<Values> = values.collect();
        // From 0, as the sum of no floats is -0.
        let add = |sum, value| sum + value;
        let sum = |value: fn(&Values) -> f64| values.iter().map(value).fold(0.0, add);
        let sum_known = |value: fn(&Values) -> Option<f64>| {
            let known: Vec<f64> = values.iter().filter_map(value).collect();
            let is_complete = known.len() == values.len();
            Sum {
                grams: (is_complete || !known.is_empty()).then(|| known.into_iter().fold(0.0, add)),
                is_complete,
            }
        };
        Self {
            kcal: sum(|v| v.kcal),
            protein: sum(|v| v.protein),
            carbs: sum(|v| v.carbs),
            fat: sum(|v| v.fat),
            fibre: sum_known(|v| v.fibre),
            sugar: sum_known(|v| v.sugar),
            salt: sum_known(|v| v.salt),
        }
    }

    /// The values of a recipe with this in one portion. An incomplete sum is unknown.
    pub(crate) fn values(&self) -> Values {
        let known = |sum: Sum| sum.grams.filter(|_| sum.is_complete);
        Values {
            kcal: self.kcal,
            protein: self.protein,
            carbs: self.carbs,
            fat: self.fat,
            fibre: known(self.fibre),
            sugar: known(self.sugar),
            salt: known(self.salt),
        }
    }

    /// The parts of the bar of protein, carbs and fat, as in [`food::energy_shares`].
    pub fn shares(&self) -> [f64; 3] {
        food::energy_shares(self.protein, self.carbs, self.fat)
    }
}

/// A day on the Food screen.
#[derive(Debug, PartialEq)]
pub struct Day {
    pub totals: Totals,
    /// All four, also without entries.
    pub meals: [MealLog; 4],
}

#[derive(Debug, PartialEq)]
pub struct MealLog {
    pub meal: Meal,
    pub totals: Totals,
    /// In the order they were logged.
    pub entries: Vec<Entry>,
}

impl MealLog {
    /// Whether it is worth saving as a recipe.
    pub fn makes_recipe(&self) -> bool {
        self.entries.len() > 1
    }
}

pub fn day(store: &Store, day: Date) -> Result<Day, FoodError> {
    let mut meals = Meal::ALL.map(|meal| (meal, Vec::new(), Vec::new()));
    let mut all = Vec::new();
    for entry in of_day(store.conn(), day)? {
        let eaten = foods(store.conn(), &entry)?;
        all.extend_from_slice(&eaten);
        for (meal, entries, foods) in &mut meals {
            if *meal == entry.meal {
                entries.push(entry.clone());
                foods.extend_from_slice(&eaten);
            }
        }
    }
    Ok(Day {
        totals: Totals::of(&all),
        meals: meals.map(|(meal, entries, foods)| MealLog {
            meal,
            totals: Totals::of(&foods),
            entries,
        }),
    })
}

/// What was eaten with an entry: its food, or as much of the ingredients of a recipe.
pub(crate) fn foods(conn: &Connection, entry: &Entry) -> Result<Vec<Ingredient>, FoodError> {
    LOG.foods(conn, &entry.id, &entry.food, &entry.amount)
}

/// The card on Today, None without entries.
pub fn summary(store: &Store, today: Date) -> Result<Option<Totals>, FoodError> {
    let mut eaten = Vec::new();
    for entry in of_day(store.conn(), today)? {
        eaten.extend(foods(store.conn(), &entry)?);
    }
    Ok((!eaten.is_empty()).then(|| Totals::of(&eaten)))
}

/// Other ingredients for an entry of a recipe.
#[derive(Debug, Clone, PartialEq)]
pub struct Adjustment {
    /// All of them, for the amount of the entry, as in [`recipe::for_amount`].
    pub ingredients: Vec<Ingredient>,
    /// Whether the recipe gets the same change, together with earlier ones it did not get. What
    /// did not change here stays there.
    pub updates_recipe: bool,
}

/// What an adjustment did. The entry is saved either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjusted {
    Done,
    /// The recipe should have changed too, but would have lost its last ingredient or got more of
    /// one than fits.
    RecipeKept,
}

fn portion_columns(amount: &Amount) -> (Option<&str>, Option<f64>) {
    let portion = amount.portion.as_ref();
    (portion.map(|p| p.name.as_str()), portion.map(|p| p.size))
}

/// What the sheet of an entry shows.
#[derive(Debug, PartialEq)]
pub struct Sheet {
    pub entry: Entry,
    /// The one it was logged with, then the others its food has now.
    pub portions: Vec<Portion>,
    /// Of one portion of a recipe as it was logged, empty for any other food.
    pub ingredients: Vec<Ingredient>,
}

/// None once the entry is deleted.
pub fn sheet(store: &Store, id: &str) -> Result<Option<Sheet>, FoodError> {
    let Some(entry) = one(store.conn(), id)? else {
        return Ok(None);
    };
    let portions = LOG.portions(store, id, &entry.food, entry.amount.portion.as_ref())?;
    Ok(Some(Sheet {
        ingredients: recipe::ingredients_of(store.conn(), LOG.ingredient, id)?,
        entry,
        portions,
    }))
}

/// Gives an entry another amount or meal. The food in it stays as it was logged.
pub fn update(
    store: &Store,
    now: i64,
    id: &str,
    meal: Meal,
    amount: &Amount,
) -> Result<(), FoodError> {
    save(store.conn(), now, id, meal, amount)
}

/// Like [`update`], but also gives an entry of a recipe other ingredients. Those it had come with
/// the values they were logged with.
pub fn adjust(
    store: &Store,
    now: i64,
    id: &str,
    meal: Meal,
    amount: &Amount,
    adjustment: &Adjustment,
) -> Result<Adjusted, RecipeError> {
    let tx = store.conn().unchecked_transaction()?;
    save(&tx, now, id, meal, amount)?;
    let adjusted = LOG.adjust(&tx, now, id, adjustment)?;
    tx.commit()?;
    Ok(adjusted)
}

fn save(
    conn: &Connection,
    now: i64,
    id: &str,
    meal: Meal,
    amount: &Amount,
) -> Result<(), FoodError> {
    amount.check()?;
    let (portion, size) = portion_columns(amount);
    let changed = conn.execute(
        "UPDATE food_entry SET meal = ?1, quantity = ?2, portion_name = ?3, portion_size = ?4,
            updated_at = ?5
         WHERE id = ?6 AND deleted_at IS NULL",
        (meal, amount.quantity, portion, size, now, id),
    )?;
    if changed == 0 {
        return Err(FoodError::Gone);
    }
    Ok(())
}

pub fn delete(store: &Store, now: i64, id: &str) -> Result<(), FoodError> {
    LOG.delete(store.conn(), now, id)
}

/// Deletes all entries of a meal.
pub fn delete_meal(store: &Store, now: i64, place: Place) -> Result<(), FoodError> {
    store.conn().execute(
        "UPDATE food_entry SET updated_at = ?1, deleted_at = ?1
         WHERE day = ?2 AND meal = ?3 AND deleted_at IS NULL",
        (now, place.day, place.meal),
    )?;
    Ok(())
}

/// Entries that got another day or meal, for [`move_back`].
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub to: Place,
    /// Where each was before.
    pub entries: Vec<(String, Place)>,
    /// If the move gave the only one another amount.
    pub amount: Option<AmountChange>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmountChange {
    pub from: Amount,
    pub to: Amount,
}

/// Moves entries to a meal, all or nothing. What is there already stays beside them.
pub fn move_entries(
    store: &Store,
    now: i64,
    today: Date,
    ids: &[String],
    to: Place,
) -> Result<Moved, FoodError> {
    let tx = store.transaction()?;
    let moved = move_all(&tx, now, today, ids, to)?;
    tx.commit()?;
    Ok(moved)
}

/// Like [`move_entries`], for one entry that gets another `amount` with it.
pub fn move_entry(
    store: &Store,
    now: i64,
    today: Date,
    id: &str,
    amount: &Amount,
    to: Place,
) -> Result<Moved, FoodError> {
    let tx = store.transaction()?;
    let mut moved = move_all(&tx, now, today, &[id.to_owned()], to)?;
    if let Some(entry) = one(&tx, id)?.filter(|_| !moved.entries.is_empty())
        && entry.amount != *amount
    {
        save(&tx, now, id, to.meal, amount)?;
        moved.amount = Some(AmountChange {
            from: entry.amount,
            to: amount.clone(),
        });
    }
    tx.commit()?;
    Ok(moved)
}

fn move_all(
    conn: &Connection,
    now: i64,
    today: Date,
    ids: &[String],
    to: Place,
) -> Result<Moved, FoodError> {
    if to.day > today {
        return Err(FoodError::FutureDay);
    }
    let mut entries = Vec::new();
    for id in ids {
        if let Some(from) = place(conn, id)?.filter(|from| *from != to) {
            put(conn, now, id, to)?;
            entries.push((id.clone(), from));
        }
    }
    Ok(Moved {
        to,
        entries,
        amount: None,
    })
}

/// Like [`move_entries`], for all entries of a meal.
pub fn move_meal(
    store: &Store,
    now: i64,
    today: Date,
    from: Place,
    to: Place,
) -> Result<Moved, FoodError> {
    let entries = of_meal(store.conn(), from)?.into_iter();
    let ids: Vec<String> = entries.map(|entry| entry.id).collect();
    move_entries(store, now, today, &ids, to)
}

/// Undoes a move. What was moved again or deleted since stays as it is,
/// and so does an amount changed since.
pub fn move_back(store: &Store, now: i64, moved: &Moved) -> Result<(), FoodError> {
    let tx = store.transaction()?;
    for (id, from) in &moved.entries {
        if place(&tx, id)? == Some(moved.to) {
            if let Some(change) = &moved.amount
                && one(&tx, id)?.is_some_and(|entry| entry.amount == change.to)
            {
                save(&tx, now, id, from.meal, &change.from)?;
            }
            put(&tx, now, id, *from)?;
        }
    }
    Ok(tx.commit()?)
}

fn put(conn: &Connection, now: i64, id: &str, to: Place) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE food_entry SET day = ?1, meal = ?2, updated_at = ?3 WHERE id = ?4",
        (to.day, to.meal, now, id),
    )?;
    Ok(())
}

pub fn is_empty(store: &Store, place: Place) -> Result<bool, FoodError> {
    Ok(of_meal(store.conn(), place)?.is_empty())
}

/// The entries of the food log.
pub fn holding(store: &Store) -> Result<Holding, FoodError> {
    Ok(store.conn().query_row(
        "SELECT count(*), min(day) FROM food_entry WHERE deleted_at IS NULL",
        (),
        |row| {
            Ok(Holding {
                count: row.get(0)?,
                since: row.get(1)?,
            })
        },
    )?)
}

pub(crate) fn of_day(conn: &Connection, day: Date) -> Result<Vec<Entry>, FoodError> {
    query(conn, "day = ?1 ORDER BY id", [day])
}

pub(crate) fn of_meal(conn: &Connection, place: Place) -> Result<Vec<Entry>, FoodError> {
    query(
        conn,
        "day = ?1 AND meal = ?2 ORDER BY id",
        (place.day, place.meal),
    )
}

/// From `start` to `end`, both included, in the order they were logged.
pub(crate) fn between(conn: &Connection, start: Date, end: Date) -> Result<Vec<Entry>, FoodError> {
    query(conn, "day BETWEEN ?1 AND ?2 ORDER BY id", [start, end])
}

/// The day and meal of an entry, None once it is deleted.
pub(crate) fn place(conn: &Connection, id: &str) -> Result<Option<Place>, FoodError> {
    let sql = "SELECT day, meal FROM food_entry WHERE id = ?1 AND deleted_at IS NULL";
    let place = conn.query_row(sql, [id], |row| {
        Ok(Place {
            day: row.get(0)?,
            meal: row.get(1)?,
        })
    });
    Ok(place.optional()?)
}

pub(crate) fn one(conn: &Connection, id: &str) -> Result<Option<Entry>, FoodError> {
    Ok(query(conn, "id = ?1", [id])?.pop())
}

/// The latest entry of a food. The ids are UUIDv7: the highest is the latest.
pub(crate) fn last(conn: &Connection, food: &FoodId) -> Result<Option<Entry>, FoodError> {
    Ok(query(conn, "food = ?1 ORDER BY id DESC LIMIT 1", [food])?.pop())
}

/// The latest entry of every food, the latest first.
pub(crate) fn last_of_each(conn: &Connection) -> Result<Vec<Entry>, FoodError> {
    let latest = "id IN (SELECT max(id) FROM food_entry WHERE deleted_at IS NULL GROUP BY food)
        ORDER BY id DESC";
    query(conn, latest, ())
}

/// The entries that are not deleted and match `filter`.
fn query(conn: &Connection, filter: &str, params: impl Params) -> Result<Vec<Entry>, FoodError> {
    let sql = format!("SELECT * FROM food_entry WHERE deleted_at IS NULL AND {filter}");
    let mut stmt = conn.prepare(&sql)?;
    let entries = stmt.query_map(params, read)?;
    Ok(entries.collect::<Result<_, _>>()?)
}

fn read(row: &Row<'_>) -> rusqlite::Result<Entry> {
    let Ingredient { food, amount } = Ingredient::read(row)?;
    Ok(Entry {
        id: row.get("id")?,
        day: row.get("day")?,
        meal: row.get("meal")?,
        food,
        amount,
    })
}

/// What a test logs.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub struct New {
    pub day: Date,
    pub meal: Meal,
    pub food: FoodId,
    pub amount: Amount,
}

/// Logs a food as the app does: by an empty plate.
#[cfg(test)]
pub fn add(store: &Store, id: Uuid, now: i64, today: Date, new: &New) -> Result<(), FoodError> {
    crate::plate::add(store, Uuid::now_v7(), now, &new.food, &new.amount)?;
    crate::plate::log(store, || id, now, today, new.day, new.meal)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::{Base, Draft};
    use jiff::civil::date;

    const TODAY: Date = date(2026, 3, 1);

    fn store() -> Store {
        Store::open_in_memory(&[hugin_store::setting::MIGRATIONS, crate::MIGRATIONS]).unwrap()
    }

    fn draft(base: Base, kcal: f64, sugar: Option<f64>) -> Draft {
        Draft {
            name: " Skyr ".to_owned(),
            base,
            values: Values {
                kcal,
                protein: 10.0,
                carbs: 4.0,
                fat: 0.5,
                fibre: Some(0.0),
                sugar,
                salt: None,
            },
        }
    }

    fn own(store: &Store, draft: &Draft) -> FoodId {
        food::create(store, Uuid::now_v7(), 1, draft).unwrap()
    }

    fn plain(quantity: f64) -> Amount {
        Amount {
            quantity,
            portion: None,
        }
    }

    fn cups(quantity: f64, size: f64) -> Amount {
        let name = "cup".to_owned();
        Amount {
            quantity,
            portion: Some(Portion { name, size }),
        }
    }

    fn log(store: &Store, meal: Meal, food: &FoodId, amount: Amount) -> String {
        let id = Uuid::now_v7();
        let new = New {
            day: TODAY,
            meal,
            food: food.clone(),
            amount,
        };
        add(store, id, 1, TODAY, &new).unwrap();
        id.to_string()
    }

    fn kcal(store: &Store) -> f64 {
        day(store, TODAY).unwrap().totals.kcal
    }

    #[test]
    fn until_four_the_evening_before_goes_on() {
        let at = |hour, minute| places(TODAY.at(hour, minute, 0, 0));
        let place = |day, meal| Place { day, meal };
        let yesterday = place(date(2026, 2, 28), Meal::Dinner);
        let today = place(TODAY, Meal::Breakfast);
        assert_eq!(at(0, 0), [yesterday, today]);
        assert_eq!(at(3, 59), [yesterday, today]);
        assert_eq!(at(4, 0), [today]);
        assert_eq!(at(23, 59), [place(TODAY, Meal::Dinner)]);
    }

    #[test]
    fn the_time_chooses_the_meal() {
        let at = |hour, minute| Meal::at(time(hour, minute, 0, 0));
        assert_eq!([at(0, 0), at(10, 59)], [Meal::Breakfast; 2]);
        assert_eq!([at(11, 0), at(14, 59)], [Meal::Lunch; 2]);
        assert_eq!([at(15, 0), at(17, 29)], [Meal::Snacks; 2]);
        assert_eq!([at(17, 30), at(23, 59)], [Meal::Dinner; 2]);
    }

    #[test]
    fn a_day_adds_up_by_meal_and_says_which_totals_lack_a_value() {
        let store = store();
        assert_eq!(summary(&store, TODAY).unwrap(), None);
        let known = own(&store, &draft(Base::Gram, 60.0, Some(4.0)));
        let unknown = own(&store, &draft(Base::Portion, 200.0, None));
        log(&store, Meal::Breakfast, &known, cups(1.5, 200.0));
        log(&store, Meal::Dinner, &unknown, plain(0.5));

        let day = day(&store, TODAY).unwrap();
        let totals = day.totals;
        // 300 g and half a portion.
        assert_eq!((totals.kcal, totals.protein), (280.0, 35.0));
        let sum = |grams, is_complete| Sum { grams, is_complete };
        assert_eq!(totals.fibre, sum(Some(0.0), true));
        assert_eq!(totals.sugar, sum(Some(12.0), false));
        assert_eq!(totals.salt, sum(None, false));
        assert_eq!(summary(&store, TODAY).unwrap(), Some(totals));

        let meals = day.meals.map(|m| (m.meal, m.totals.kcal, m.totals.sugar));
        assert_eq!(meals[0], (Meal::Breakfast, 180.0, sum(Some(12.0), true)));
        assert_eq!(meals[1], (Meal::Lunch, 0.0, sum(Some(0.0), true)));
        // Not -0, which would show.
        assert!(meals[1].1.is_sign_positive());
        assert_eq!(meals[2], (Meal::Dinner, 100.0, sum(None, false)));
    }

    #[test]
    fn an_entry_keeps_its_food_when_that_changes_or_goes() {
        let store = store();
        let food = own(&store, &draft(Base::Gram, 60.0, None));
        let id = log(&store, Meal::Snacks, &food, plain(100.0));

        food::update(&store, 2, &food, &draft(Base::Portion, 500.0, None)).unwrap();
        assert_eq!(kcal(&store), 60.0);
        // The last amount was in grams and means nothing for a portion.
        assert_eq!(
            food::sheet(&store, &food).unwrap().unwrap().amount,
            plain(1.0)
        );

        food::delete(&store, 3, &food).unwrap();
        assert_eq!(food::sheet(&store, &food).unwrap(), None);
        update(&store, 4, &id, Meal::Lunch, &plain(200.0)).unwrap();
        let entry = sheet(&store, &id).unwrap().unwrap().entry;
        assert_eq!(
            (entry.food.name.as_str(), entry.meal),
            ("Skyr", Meal::Lunch)
        );
        assert_eq!(entry.values().kcal, 120.0);
    }

    #[test]
    fn a_deleted_entry_does_not_count() {
        let store = store();
        let food = own(&store, &draft(Base::Gram, 60.0, None));
        let id = log(&store, Meal::Lunch, &food, plain(100.0));
        delete(&store, 2, &id).unwrap();
        assert_eq!(kcal(&store), 0.0);
        let late = update(&store, 2, &id, Meal::Dinner, &plain(1.0));
        assert!(matches!(late, Err(FoodError::Gone)));
    }

    #[test]
    fn a_food_a_newer_bls_lacks_is_logged_as_before() {
        let store = store();
        let oats: FoodId = "bls:C133000".parse().unwrap();
        log(&store, Meal::Breakfast, &oats, plain(50.0));
        let gone = FoodId::Bls("GONE".to_owned());
        let conn = store.conn();
        conn.execute("UPDATE food_entry SET food = ?1", [&gone])
            .unwrap();

        let cup = cups(1.0, 40.0);
        let portion = cup.portion.clone().unwrap();
        food::save_portion(&store, Uuid::now_v7(), 2, &gone, &portion).unwrap();
        let sheet = food::sheet(&store, &gone).unwrap().unwrap();
        assert_eq!(sheet.food.name, "Hafer Flocken");
        assert_eq!((sheet.amount, sheet.portions), (plain(50.0), vec![portion]));
        log(&store, Meal::Breakfast, &gone, plain(50.0));
        assert_eq!(kcal(&store), 348.0);
        let found = crate::search::search(&store, "hafer flocken").unwrap();
        assert_eq!(found[0].food.id, gone);
    }

    #[test]
    fn a_portion_is_offered_with_its_size_and_an_entry_keeps_its_own() {
        let store = store();
        let food = own(&store, &draft(Base::Millilitre, 60.0, None));
        assert_eq!(
            food::sheet(&store, &food).unwrap().unwrap().amount,
            plain(100.0)
        );
        let save = |name: &str, size| {
            let name = name.to_owned();
            food::save_portion(&store, Uuid::now_v7(), 1, &food, &Portion { name, size })
        };
        assert_eq!(
            save(" cup ", 200.0).unwrap(),
            cups(1.0, 200.0).portion.unwrap()
        );
        save("glass", 300.0).unwrap();
        assert_eq!(
            food::sheet(&store, &food).unwrap().unwrap().amount,
            cups(1.0, 200.0)
        );

        let id = log(&store, Meal::Lunch, &food, cups(2.0, 200.0));
        save("cup", 250.0).unwrap();
        let sizes = |portions: Vec<Portion>| -> Vec<f64> {
            portions.iter().map(|portion| portion.size).collect()
        };
        let now = food::sheet(&store, &food).unwrap().unwrap();
        assert_eq!(now.amount, cups(2.0, 250.0));
        assert_eq!(sizes(now.portions), [250.0, 300.0]);
        let entry = sheet(&store, &id).unwrap().unwrap();
        assert_eq!(entry.entry.values().kcal, 240.0);
        assert_eq!(sizes(entry.portions), [200.0, 250.0, 300.0]);

        assert!(matches!(save(" ", 1.0), Err(FoodError::NameMissing)));
        assert!(matches!(save("x", 0.0), Err(FoodError::AmountOutOfRange)));
    }

    #[test]
    fn a_portion_belongs_to_the_base_it_was_made_for() {
        let store = store();
        let food = own(&store, &draft(Base::Gram, 60.0, None));
        let cup = |size| cups(1.0, size).portion.unwrap();
        food::save_portion(&store, Uuid::now_v7(), 1, &food, &cup(200.0)).unwrap();
        food::update(&store, 2, &food, &draft(Base::Millilitre, 60.0, None)).unwrap();
        food::save_portion(&store, Uuid::now_v7(), 2, &food, &cup(250.0)).unwrap();
        food::delete_portion(&store, 3, &food, "cup").unwrap();
        assert_eq!(food::sheet(&store, &food).unwrap().unwrap().portions, []);
        food::update(&store, 4, &food, &draft(Base::Gram, 60.0, None)).unwrap();
        assert_eq!(
            food::sheet(&store, &food).unwrap().unwrap().portions,
            [cup(200.0)]
        );
    }

    #[test]
    fn impossible_values_amounts_and_days_are_refused() {
        let store = store();
        let create = |draft| food::create(&store, Uuid::now_v7(), 1, &draft);
        for (base, kcal) in [
            (Base::Gram, 901.0),
            (Base::Portion, -1.0),
            (Base::Millilitre, f64::NAN),
        ] {
            let refused = create(draft(base, kcal, None));
            assert!(matches!(refused, Err(FoodError::ValueOutOfRange { .. })));
        }
        let too_sweet = create(draft(Base::Gram, 1.0, Some(101.0)));
        assert!(matches!(too_sweet, Err(FoodError::ValueOutOfRange { .. })));

        let food = create(draft(Base::Gram, 60.0, None)).unwrap();
        let try_add = |day, amount| {
            let new = New {
                day,
                meal: Meal::Lunch,
                food: food.clone(),
                amount,
            };
            add(&store, Uuid::now_v7(), 1, TODAY, &new)
        };
        for amount in [
            plain(0.0),
            plain(f64::NAN),
            cups(101.0, 100.0),
            cups(-1.0, -5.0),
        ] {
            assert!(matches!(
                try_add(TODAY, amount),
                Err(FoodError::AmountOutOfRange)
            ));
        }
        let tomorrow = try_add(date(2026, 3, 2), plain(1.0));
        assert!(matches!(tomorrow, Err(FoodError::FutureDay)));
    }

    #[test]
    fn a_meal_moves_to_another_day_and_back() {
        let store = store();
        let food = own(&store, &draft(Base::Gram, 60.0, None));
        let place = |day, meal| Place { day, meal };
        let (from, to) = (
            place(TODAY, Meal::Lunch),
            place(date(2026, 2, 28), Meal::Dinner),
        );
        let ids = [100.0, 200.0, 300.0].map(|g| log(&store, Meal::Lunch, &food, plain(g)));
        log(&store, Meal::Dinner, &food, plain(1000.0));
        let grams = |place| {
            let entries = of_meal(store.conn(), place).unwrap().into_iter();
            entries.map(|e| e.amount.quantity).collect::<Vec<_>>()
        };
        let moved = move_meal(&store, 2, TODAY, from, to).unwrap();
        assert_eq!(
            (grams(from), grams(to)),
            (vec![], vec![100.0, 200.0, 300.0])
        );
        assert!(is_empty(&store, from).unwrap());
        // What was deleted or moved again meanwhile stays so.
        delete(&store, 3, &ids[0]).unwrap();
        let on = place(TODAY, Meal::Snacks);
        let again = move_entries(&store, 3, TODAY, &ids[..2], on).unwrap();
        assert_eq!(again.entries, [(ids[1].clone(), to)]);
        move_back(&store, 4, &moved).unwrap();
        assert_eq!(
            (grams(from), grams(to), grams(on)),
            (vec![300.0], vec![], vec![200.0])
        );
        // With another amount, which Undo takes back too.
        let id = &ids[2];
        let moved = move_entry(&store, 4, TODAY, id, &plain(150.0), to).unwrap();
        assert_eq!((grams(from), grams(to)), (vec![], vec![150.0]));
        move_back(&store, 4, &moved).unwrap();
        assert_eq!((grams(from), grams(to)), (vec![300.0], vec![]));
        // But not one that was changed after the move.
        let moved = move_entry(&store, 4, TODAY, id, &plain(150.0), to).unwrap();
        update(&store, 4, id, to.meal, &plain(180.0)).unwrap();
        move_back(&store, 4, &moved).unwrap();
        assert_eq!((grams(from), grams(to)), (vec![180.0], vec![]));
        update(&store, 4, id, from.meal, &plain(300.0)).unwrap();
        let tomorrow = place(date(2026, 3, 2), Meal::Lunch);
        let refused = move_meal(&store, 5, TODAY, from, tomorrow);
        assert!(matches!(refused, Err(FoodError::FutureDay)));
        delete_meal(&store, 6, from).unwrap();
        assert_eq!(kcal(&store), 720.0);
    }
}
