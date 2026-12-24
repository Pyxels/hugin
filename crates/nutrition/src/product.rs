//! Products of Open Food Facts: found by their barcode, kept on the phone, corrected by the user.

use std::sync::{Mutex, MutexGuard, PoisonError};

use hugin_store::Store;
use rusqlite::{Connection, OptionalExtension, Row, params};
use uuid::Uuid;

use crate::code::Code;
use crate::food::{self, Base, Draft, Food, FoodError, FoodId, Values};
use crate::off::{self, Failure};
use crate::recipe;
use crate::record::Record;

pub use crate::record::{Hit, Known};

/// After this a scan asks for the product again.
const FRESH: i64 = 90 * 24 * 3_600_000;

pub(crate) const SERVING: &str = "Serving";

#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    #[error(transparent)]
    Food(#[from] FoodError),
    #[error(transparent)]
    Failed(#[from] Failure),
}

impl From<rusqlite::Error> for LookupError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Food(e.into())
    }
}

/// What to open for a code.
#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    /// The amount sheet of this food.
    Food(FoodId),
    /// The own-food form, to save with [`food::create_with_code`].
    Form(Prefill),
}

/// What the form starts with. Nothing is known of an unknown product.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefill {
    pub name: Option<String>,
    pub base: Base,
    pub values: Known,
}

impl Prefill {
    const EMPTY: Self = Self {
        name: None,
        base: Base::Gram,
        values: Known::NOTHING,
    };
}

/// Finds a scanned or typed code: on the phone, else at Open Food Facts. `id` is for a new row,
/// `version` the app's. The store is only locked to read and write, never during a request.
pub fn scan(
    store: &Mutex<Store>,
    version: &str,
    code: &Code,
    id: Uuid,
    now: i64,
) -> Result<Lookup, LookupError> {
    if code.is_shop_label() && on_phone(lock(store).conn(), code, now)?.is_none() {
        return Ok(Lookup::Form(Prefill::EMPTY));
    }
    pick(store, version, code, id, now)
}

/// Finds a product that was picked from the results of [`off::search`]: like [`scan`], but a label
/// of a shop is looked up too.
pub fn pick(
    store: &Mutex<Store>,
    version: &str,
    code: &Code,
    id: Uuid,
    now: i64,
) -> Result<Lookup, LookupError> {
    look_up(store, code, id, now, || off::product(version, code))
}

fn look_up(
    store: &Mutex<Store>,
    code: &Code,
    id: Uuid,
    now: i64,
    fetch: impl FnOnce() -> Result<Option<Record>, Failure>,
) -> Result<Lookup, LookupError> {
    let kept = on_phone(lock(store).conn(), code, now)?;
    if let Some((food, true)) = kept {
        return Ok(Lookup::Food(food));
    }
    let fetched = fetch();
    if let Some((food, _)) = kept {
        // The old copy is better than none, whatever went wrong.
        if let Ok(record) = fetched {
            refresh(lock(store).conn(), code, id, now, record)?;
        }
        return Ok(Lookup::Food(food));
    }
    let record = fetched?;
    keep(lock(store).conn(), code, id, now, record)
}

pub(crate) fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The food of a code and whether it can be used as it is.
fn on_phone(conn: &Connection, code: &Code, now: i64) -> Result<Option<(FoodId, bool)>, FoodError> {
    if let Some(own) = food::own_with_code(conn, code)? {
        return Ok(Some((own, true)));
    }
    let sql = "SELECT fetched_at, EXISTS (
            SELECT 1 FROM product_correction c WHERE c.code = p.code AND deleted_at IS NULL
        ) FROM product p WHERE code = ?1";
    let read = |row: &Row<'_>| Ok((row.get(0)?, row.get(1)?));
    let product: Option<(i64, bool)> = conn.query_row(sql, [code.as_str()], read).optional()?;
    Ok(product.map(|(fetched_at, is_corrected)| {
        // A day in the future means that the phone's clock was changed.
        let is_fresh = (0..=FRESH).contains(&(now - fetched_at));
        (FoodId::Off(code.to_string()), is_corrected || is_fresh)
    }))
}

/// Keeps a new product, if it is complete enough to log.
fn keep(
    conn: &Connection,
    code: &Code,
    id: Uuid,
    now: i64,
    record: Option<Record>,
) -> Result<Lookup, LookupError> {
    let Some(record) = record else {
        return Ok(Lookup::Form(Prefill::EMPTY));
    };
    if save(conn, code, id, now, &record)? {
        return Ok(Lookup::Food(FoodId::Off(code.to_string())));
    }
    Ok(Lookup::Form(Prefill {
        name: record.name,
        base: record.base,
        values: record.values,
    }))
}

/// Renews a product. One that is gone or incomplete by now stays as it is for another 90 days.
fn refresh(
    conn: &Connection,
    code: &Code,
    id: Uuid,
    now: i64,
    record: Option<Record>,
) -> Result<(), FoodError> {
    let is_saved = match record {
        Some(record) => save(conn, code, id, now, &record)?,
        None => false,
    };
    if !is_saved {
        let sql = "UPDATE product SET fetched_at = ?1 WHERE code = ?2";
        conn.execute(sql, (now, code.as_str()))?;
    }
    Ok(())
}

/// Returns false if the name, the kcal or a macro is missing.
fn save(
    conn: &Connection,
    code: &Code,
    id: Uuid,
    now: i64,
    record: &Record,
) -> Result<bool, FoodError> {
    let (Some(name), Some(values)) = (&record.name, record.values.complete()) else {
        return Ok(false);
    };
    let tx = conn.unchecked_transaction()?;
    let sql = "SELECT serving FROM product WHERE code = ?1 AND base = ?2";
    let serving = tx.query_row(sql, (code.as_str(), record.base), |row| row.get(0));
    let old_serving: Option<f64> = serving.optional()?.flatten();
    tx.execute(
        "INSERT OR REPLACE INTO product
            (code, name, base, kcal, protein, carbs, fat, fibre, sugar, salt, serving,
             is_doubtful, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            code.as_str(),
            name,
            record.base,
            values.kcal,
            values.protein,
            values.carbs,
            values.fat,
            values.fibre,
            values.sugar,
            values.salt,
            record.serving.or(old_serving),
            record.is_doubtful,
            now,
        ],
    )?;
    if let Some(size) = record.serving {
        // A portion that no longer has the size it was given here is the user's, a deleted one too.
        tx.execute(
            "INSERT INTO food_portion (id, food, base, name, size, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (food, base, name) DO UPDATE SET
                size = excluded.size, updated_at = excluded.updated_at
             WHERE deleted_at IS NULL AND size = ?7 AND size <> excluded.size",
            (
                id.to_string(),
                FoodId::Off(code.to_string()),
                record.base,
                SERVING,
                size,
                now,
                old_serving,
            ),
        )?;
    }
    recipe::follow(&tx, &FoodId::Off(code.to_string()))?;
    tx.commit()?;
    Ok(true)
}

/// Corrects a product for good. Entries keep the values they were logged with.
pub fn correct(
    store: &Store,
    id: Uuid,
    now: i64,
    product: &FoodId,
    draft: &Draft,
) -> Result<(), FoodError> {
    let name = draft.check()?;
    let FoodId::Off(code) = product else {
        return Err(FoodError::UnknownFood);
    };
    if find(store.conn(), code)?.is_none() {
        return Err(FoodError::UnknownFood);
    }
    let values = &draft.values;
    let tx = store.conn().unchecked_transaction()?;
    tx.execute(
        "INSERT INTO product_correction
            (id, code, name, base, kcal, protein, carbs, fat, fibre, sugar, salt, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT (code) DO UPDATE SET
            name = excluded.name, base = excluded.base, kcal = excluded.kcal,
            protein = excluded.protein, carbs = excluded.carbs, fat = excluded.fat,
            fibre = excluded.fibre, sugar = excluded.sugar, salt = excluded.salt,
            updated_at = excluded.updated_at, deleted_at = NULL",
        params![
            id.to_string(),
            code,
            name,
            draft.base,
            values.kcal,
            values.protein,
            values.carbs,
            values.fat,
            values.fibre,
            values.sugar,
            values.salt,
            now,
        ],
    )?;
    recipe::follow(&tx, product)?;
    tx.commit()?;
    Ok(())
}

/// Products as they count, with the user's correction if there is one.
const CURRENT: &str = "SELECT * FROM (
        SELECT code, name, base, kcal, protein, carbs, fat, fibre, sugar, salt, 0 AS is_doubtful
        FROM product_correction WHERE deleted_at IS NULL
        UNION ALL
        SELECT code, name, base, kcal, protein, carbs, fat, fibre, sugar, salt, is_doubtful
        FROM product
        WHERE code NOT IN (SELECT code FROM product_correction WHERE deleted_at IS NULL)
    )";

pub(crate) fn find(conn: &Connection, code: &str) -> Result<Option<Food>, FoodError> {
    let sql = format!("{CURRENT} WHERE code = ?1");
    Ok(conn.query_row(&sql, [code], read).optional()?)
}

/// Every product on the phone.
pub(crate) fn all(conn: &Connection) -> Result<Vec<Food>, FoodError> {
    let mut stmt = conn.prepare(CURRENT)?;
    let foods = stmt.query_map((), read)?;
    Ok(foods.collect::<Result<_, _>>()?)
}

/// Whether the kcal and the macros of a product clearly contradict each other. Never for one the
/// user corrected.
pub(crate) fn is_doubtful(conn: &Connection, id: &FoodId) -> Result<bool, FoodError> {
    let FoodId::Off(code) = id else {
        return Ok(false);
    };
    let sql = format!("SELECT is_doubtful FROM ({CURRENT}) WHERE code = ?1");
    let is_doubtful = conn.query_row(&sql, [code], |row| row.get(0));
    Ok(is_doubtful.optional()?.unwrap_or(false))
}

fn read(row: &Row<'_>) -> rusqlite::Result<Food> {
    Ok(Food {
        id: FoodId::Off(row.get("code")?),
        name: row.get("name")?,
        base: row.get("base")?,
        values: Values::read(row)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::{Amount, Portion};
    use crate::log::{self, Meal, New};
    use crate::search::search;
    use jiff::civil::date;

    const DAY: i64 = 24 * 3_600_000;

    fn store() -> Mutex<Store> {
        Mutex::new(
            Store::open_in_memory(&[hugin_store::setting::MIGRATIONS, crate::MIGRATIONS]).unwrap(),
        )
    }

    fn code() -> Code {
        Code::read("4006381333931").unwrap()
    }

    fn quark(kcal: f64) -> Record {
        Record {
            name: Some("Magerquark (Nordhof)".to_owned()),
            base: Base::Gram,
            values: Known {
                kcal: Some(kcal),
                protein: Some(12.0),
                carbs: Some(4.0),
                fat: Some(0.2),
                ..Known::NOTHING
            },
            serving: Some(250.0),
            is_doubtful: false,
        }
    }

    fn draft(name: &str, kcal: f64) -> Draft {
        Draft {
            name: name.to_owned(),
            base: Base::Gram,
            values: Known {
                kcal: Some(kcal),
                ..quark(0.0).values
            }
            .complete()
            .unwrap(),
        }
    }

    type Answer = Result<Option<Record>, Failure>;

    fn scan(store: &Mutex<Store>, now: i64, answer: Answer) -> Result<Lookup, LookupError> {
        look_up(store, &code(), Uuid::now_v7(), now, || answer)
    }

    fn scan_offline(store: &Mutex<Store>, now: i64) -> Result<Lookup, LookupError> {
        let unasked = || panic!("asked Open Food Facts");
        look_up(store, &code(), Uuid::now_v7(), now, unasked)
    }

    /// The kcal of the food the scan found.
    fn kcal(store: &Mutex<Store>, found: Result<Lookup, LookupError>) -> f64 {
        let Lookup::Food(id) = found.unwrap() else {
            panic!("no food");
        };
        let sheet = food::sheet(&lock(store), &id).unwrap().unwrap();
        sheet.food.values.kcal
    }

    #[test]
    fn a_product_is_fetched_once_and_again_after_90_days() {
        let store = store();
        let first = scan(&store, 0, Ok(Some(quark(68.0))));
        assert_eq!(kcal(&store, first), 68.0);
        let again = scan_offline(&store, 90 * DAY);
        assert_eq!(kcal(&store, again), 68.0);

        let old = scan(&store, 91 * DAY, Err(Failure::Offline));
        assert_eq!(kcal(&store, old), 68.0);
        let renewed = scan(&store, 91 * DAY, Ok(Some(quark(70.0))));
        assert_eq!(kcal(&store, renewed), 70.0);
        let again = scan_offline(&store, 100 * DAY);
        assert_eq!(kcal(&store, again), 70.0);
    }

    #[test]
    fn a_product_that_is_gone_or_incomplete_by_now_stays() {
        let mut incomplete = quark(1.0);
        incomplete.values.fat = None;
        for answer in [None, Some(incomplete)] {
            let store = store();
            scan(&store, 0, Ok(Some(quark(68.0)))).unwrap();
            let kept = scan(&store, 91 * DAY, Ok(answer));
            assert_eq!(kcal(&store, kept), 68.0);
            let again = scan_offline(&store, 92 * DAY);
            assert_eq!(kcal(&store, again), 68.0);
        }
    }

    #[test]
    fn an_unknown_or_incomplete_product_opens_the_form_and_the_next_scan_finds_the_own_food() {
        let store = store();
        let offline = scan(&store, 0, Err(Failure::Offline));
        assert!(matches!(
            offline,
            Err(LookupError::Failed(Failure::Offline))
        ));
        let Lookup::Form(unknown) = scan(&store, 0, Ok(None)).unwrap() else {
            panic!("no form");
        };
        assert_eq!((unknown.name, unknown.values), (None, Known::NOTHING));

        let mut incomplete = quark(68.0);
        incomplete.values.fat = None;
        let Lookup::Form(form) = scan(&store, 0, Ok(Some(incomplete.clone()))).unwrap() else {
            panic!("no form");
        };
        assert_eq!(
            (form.name, form.values),
            (incomplete.name, incomplete.values)
        );

        let own = draft("Quark", 66.0);
        let id = food::create_with_code(&lock(&store), Uuid::now_v7(), 1, &code(), &own).unwrap();
        let found = scan_offline(&store, 1000 * DAY);
        assert_eq!(found.unwrap(), Lookup::Food(id.clone()));

        food::delete(&lock(&store), 2, &id).unwrap();
        assert!(matches!(scan(&store, 3, Ok(None)), Ok(Lookup::Form(_))));
    }

    #[test]
    fn an_own_food_comes_before_the_product() {
        let store = store();
        scan(&store, 0, Ok(Some(quark(68.0)))).unwrap();
        let own = draft("Quark", 66.0);
        food::create_with_code(&lock(&store), Uuid::now_v7(), 1, &code(), &own).unwrap();
        let found = scan_offline(&store, 1000 * DAY);
        assert_eq!(kcal(&store, found), 66.0);
    }

    #[test]
    fn a_correction_outlives_a_refresh_and_entries_keep_their_values() {
        let store = store();
        let mut doubtful = quark(272.0);
        doubtful.is_doubtful = true;
        scan(&store, 0, Ok(Some(doubtful))).unwrap();
        let id = FoodId::Off(code().to_string());
        let sheet = || food::sheet(&lock(&store), &id).unwrap().unwrap();
        assert!(sheet().is_doubtful);

        let today = date(2026, 3, 1);
        let new = New {
            day: today,
            meal: Meal::Lunch,
            food: id.clone(),
            amount: sheet().amount,
        };
        log::add(&lock(&store), Uuid::now_v7(), 1, today, &new).unwrap();
        for kcal in [60.0, 65.0] {
            let draft = draft("Mein Quark", kcal);
            correct(&lock(&store), Uuid::now_v7(), 2, &id, &draft).unwrap();
        }
        let found = scan_offline(&store, 1000 * DAY);
        assert_eq!(kcal(&store, found), 65.0);
        // A refresh that was under way.
        let late = Some(quark(70.0));
        refresh(lock(&store).conn(), &code(), Uuid::now_v7(), 3, late).unwrap();
        assert_eq!(sheet().food.name, "Mein Quark");
        assert_eq!(sheet().food.values.kcal, 65.0);
        assert!(!sheet().is_doubtful);

        let totals = log::summary(&lock(&store), today).unwrap().unwrap();
        assert_eq!(totals.kcal, 272.0 * 2.5);
        let unknown = FoodId::Off("96385074".to_owned());
        let refused = correct(&lock(&store), Uuid::now_v7(), 4, &unknown, &draft("x", 1.0));
        assert!(matches!(refused, Err(FoodError::UnknownFood)));
    }

    #[test]
    fn a_refresh_changes_the_serving_until_the_user_does() {
        let store = store();
        let id = FoodId::Off(code().to_string());
        let fetch = |day: i64, size| {
            let record = Record {
                serving: size,
                ..quark(68.0)
            };
            scan(&store, day * DAY, Ok(Some(record))).unwrap();
        };
        let serving = |size| Portion {
            name: SERVING.to_owned(),
            size,
        };
        let amount = || food::sheet(&lock(&store), &id).unwrap().unwrap().amount;
        let one = |size| Amount::start(Base::Gram, Some(serving(size)));
        fetch(0, Some(250.0));
        assert_eq!(amount(), one(250.0));
        fetch(100, Some(125.0));
        assert_eq!(amount(), one(125.0));
        // Missing for a while.
        fetch(200, None);
        assert_eq!(amount(), one(125.0));
        fetch(300, Some(150.0));
        assert_eq!(amount(), one(150.0));

        food::save_portion(&lock(&store), Uuid::now_v7(), 1, &id, &serving(200.0)).unwrap();
        fetch(400, Some(125.0));
        fetch(500, Some(100.0));
        assert_eq!(amount(), one(200.0));

        food::delete_portion(&lock(&store), 2, &id, SERVING).unwrap();
        fetch(600, Some(125.0));
        assert_eq!(amount(), Amount::start(Base::Gram, None));
    }

    #[test]
    fn a_recipe_follows_a_refresh_and_a_correction() {
        let store = store();
        scan(&store, 0, Ok(Some(quark(68.0)))).unwrap();
        let id = FoodId::Off(code().to_string());
        let sheet = |id| food::sheet(&lock(&store), id).unwrap().unwrap();
        let (food, amount) = (sheet(&id).food, sheet(&id).amount);
        let recipe = recipe::Draft {
            name: "Bowl".to_owned(),
            ingredients: vec![recipe::Ingredient { food, amount }],
            portions: 1.0,
            weight: None,
        };
        let recipe = recipe::create(&lock(&store), Uuid::now_v7(), 1, &recipe).unwrap();
        assert_eq!(sheet(&recipe).food.values.kcal, 170.0);

        // Its one serving goes from 250 to 200 g.
        let renewed = Record {
            serving: Some(200.0),
            ..quark(70.0)
        };
        scan(&store, 91 * DAY, Ok(Some(renewed))).unwrap();
        assert_eq!(sheet(&recipe).food.values.kcal, 140.0);
        let corrected = draft("Quark", 60.0);
        correct(&lock(&store), Uuid::now_v7(), 2, &id, &corrected).unwrap();
        assert_eq!(sheet(&recipe).food.values.kcal, 120.0);
    }

    #[test]
    fn the_search_on_the_phone_finds_products_as_they_are_now() {
        let store = store();
        scan(&store, 0, Ok(Some(quark(68.0)))).unwrap();
        let id = FoodId::Off(code().to_string());
        let first = |text| search(&lock(&store), text).unwrap().swap_remove(0).food;
        assert_eq!(first("nordhof").id, id);
        assert_eq!(first("magerquark").id, id);

        correct(
            &lock(&store),
            Uuid::now_v7(),
            1,
            &id,
            &draft("Lieblingsquark", 65.0),
        )
        .unwrap();
        assert_eq!(first("lieblings").id, id);
        let all = search(&lock(&store), "quark").unwrap();
        assert_eq!(all.iter().filter(|found| found.food.id == id).count(), 1);
    }

    #[test]
    fn a_shop_label_is_not_looked_up() {
        let label = Code::read("2012345012349").unwrap();
        let (store, id) = (store(), Uuid::now_v7());
        let found = super::scan(&store, "0", &label, id, 0);
        assert_eq!(found.unwrap(), Lookup::Form(Prefill::EMPTY));

        // Once it was picked from a search, a scan finds it.
        look_up(&store, &label, id, 0, || Ok(Some(quark(68.0)))).unwrap();
        let found = super::scan(&store, "0", &label, id, 1);
        assert_eq!(found.unwrap(), Lookup::Food(FoodId::Off(label.to_string())));
    }
}
