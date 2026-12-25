//! Foods and amounts of them: the BLS, own foods, products, recipes and the portions of all.

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use hugin_store::Store;
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::code::Code;
use crate::recipe::{self, Ingredient};
use crate::search::fold;
use crate::{bls, log, product};

/// The most of a food that one entry or portion holds, in g, ml or portions.
const MOST: f64 = 10_000.0;

/// The name of the portion by which a recipe with a weight is logged in g.
pub const GRAM: &str = "g";

#[derive(Debug, thiserror::Error)]
pub enum FoodError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("there is no such food")]
    UnknownFood,
    #[error("there is no such entry")]
    Gone,
    #[error("a food or portion needs a name")]
    NameMissing,
    #[error("the name {GRAM} is taken by the grams of a recipe")]
    NameTaken,
    #[error("a value is negative, or higher than {kcal} kcal or {grams} g")]
    ValueOutOfRange { kcal: f64, grams: f64 },
    #[error("an amount is more than 0 and at most {MOST}")]
    AmountOutOfRange,
    #[error("food cannot be logged for a future day")]
    FutureDay,
}

/// A food for good, also across app and BLS versions. As text, such as `bls:C133000`, it goes
/// through the bridge and into the database.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FoodId {
    /// A BLS code.
    Bls(String),
    Own(String),
    /// A product of Open Food Facts, by its [`crate::code::Code`].
    Off(String),
    Recipe(String),
    /// What Claude estimated for one meal. It is only in the entries and recipes that hold it.
    Estimate(String),
}

impl fmt::Display for FoodId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bls(code) => write!(f, "bls:{code}"),
            Self::Own(id) => write!(f, "own:{id}"),
            Self::Off(code) => write!(f, "off:{code}"),
            Self::Recipe(id) => write!(f, "recipe:{id}"),
            Self::Estimate(id) => write!(f, "claude:{id}"),
        }
    }
}

impl FromStr for FoodId {
    type Err = FoodError;

    fn from_str(text: &str) -> Result<Self, FoodError> {
        match text.split_once(':') {
            Some(("bls", code)) => Ok(Self::Bls(code.to_owned())),
            Some(("own", id)) => Ok(Self::Own(id.to_owned())),
            Some(("off", code)) => Ok(Self::Off(code.to_owned())),
            Some(("recipe", id)) => Ok(Self::Recipe(id.to_owned())),
            Some(("claude", id)) => Ok(Self::Estimate(id.to_owned())),
            _ => Err(FoodError::UnknownFood),
        }
    }
}

impl ToSql for FoodId {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        self.to_string().to_sql(a)
    }
}

impl FromSql for FoodId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        value.as_str()?.parse().map_err(FromSqlError::other)
    }
}

/// What the values of a food are for, and the unit of its amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Base {
    /// 100 g.
    Gram,
    /// 100 ml.
    Millilitre,
    /// One portion.
    Portion,
}

impl Base {
    /// How many g, ml or portions the values are for.
    pub fn size(self) -> f64 {
        match self {
            Self::Gram | Self::Millilitre => 100.0,
            Self::Portion => 1.0,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Gram => "g",
            Self::Millilitre => "ml",
            Self::Portion => "portion",
        }
    }
}

impl ToSql for Base {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        self.name().to_sql(a)
    }
}

impl FromSql for Base {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let stored = value.as_str()?;
        [Self::Gram, Self::Millilitre, Self::Portion]
            .into_iter()
            .find(|base| base.name() == stored)
            .ok_or(FromSqlError::InvalidType)
    }
}

/// Energy in kcal, the rest in g. None is unknown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Values {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fibre: Option<f64>,
    pub sugar: Option<f64>,
    pub salt: Option<f64>,
}

impl Values {
    fn times(&self, factor: f64) -> Self {
        Self {
            kcal: self.kcal * factor,
            protein: self.protein * factor,
            carbs: self.carbs * factor,
            fat: self.fat * factor,
            fibre: self.fibre.map(|g| g * factor),
            sugar: self.sugar.map(|g| g * factor),
            salt: self.salt.map(|g| g * factor),
        }
    }

    /// The parts of the bar of protein, carbs and fat, as in [`energy_shares`].
    pub fn shares(&self) -> [f64; 3] {
        energy_shares(self.protein, self.carbs, self.fat)
    }

    pub(crate) fn check(&self, base: Base) -> Result<(), FoodError> {
        // 100 g hold no more than 100 g of anything, and pure fat has 900 kcal.
        let (kcal, grams) = match base {
            Base::Gram => (900.0, 100.0),
            Base::Millilitre | Base::Portion => (MOST, 1000.0),
        };
        let needed = [self.protein, self.carbs, self.fat];
        let optional = [self.fibre, self.sugar, self.salt];
        let mut nutrients = needed.into_iter().chain(optional.into_iter().flatten());
        let fits =
            (0.0..=kcal).contains(&self.kcal) && nutrients.all(|g| (0.0..=grams).contains(&g));
        fits.then_some(())
            .ok_or(FoodError::ValueOutOfRange { kcal, grams })
    }

    /// Reads the columns named like the fields.
    pub(crate) fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            kcal: row.get("kcal")?,
            protein: row.get("protein")?,
            carbs: row.get("carbs")?,
            fat: row.get("fat")?,
            fibre: row.get("fibre")?,
            sugar: row.get("sugar")?,
            salt: row.get("salt")?,
        })
    }
}

/// How much of the energy comes from protein, carbs and fat, given in g. The three add up to 1,
/// or are 0 for a food without any.
pub fn energy_shares(protein: f64, carbs: f64, fat: f64) -> [f64; 3] {
    let kcal = [protein * 4.0, carbs * 4.0, fat * 9.0];
    let sum: f64 = kcal.iter().sum();
    kcal.map(|part| if sum > 0.0 { part / sum } else { 0.0 })
}

/// A food; in an entry, as it was when it was logged.
#[derive(Debug, Clone, PartialEq)]
pub struct Food {
    pub id: FoodId,
    pub name: String,
    pub base: Base,
    /// For 100 g, 100 ml or one portion.
    pub values: Values,
}

impl Food {
    /// The values of an amount, for the sheet to show while typing.
    pub fn values_of(&self, amount: &Amount) -> Values {
        self.values.times(amount.total() / self.base.size())
    }
}

/// "1 medium = 150 g".
#[derive(Debug, Clone, PartialEq)]
pub struct Portion {
    pub name: String,
    /// In the unit of the food.
    pub size: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Amount {
    /// How many of `portion`, else how many g, ml or portions, by the base of the food.
    pub quantity: f64,
    pub portion: Option<Portion>,
}

impl Amount {
    /// What to start from: one of a portion, else 100 g, 100 ml or one portion.
    pub fn start(base: Base, portion: Option<Portion>) -> Self {
        let quantity = match &portion {
            None => base.size(),
            Some(portion) if portion.name == GRAM => 100.0,
            Some(_) => 1.0,
        };
        Self { quantity, portion }
    }

    /// In g, ml or portions, by the base of the food.
    pub fn total(&self) -> f64 {
        self.quantity * self.portion.as_ref().map_or(1.0, |p| p.size)
    }

    /// The next amount that a minus or plus leads to. None below the smallest one and above what
    /// can be logged.
    pub fn step(&self, base: Base, up: bool) -> Option<Self> {
        let is_gram = self.portion.as_ref().is_some_and(|p| p.name == GRAM);
        let is_counted = match self.portion {
            Some(_) => !is_gram,
            None => base == Base::Portion,
        };
        let step = match self.quantity {
            _ if is_counted => 0.5,
            // Down from 50 is 45, up is 60.
            q if q < 50.0 || q == 50.0 && !up => 5.0,
            q if q < 500.0 || q == 500.0 && !up => 10.0,
            _ => 50.0,
        };
        let steps = self.quantity / step;
        let next = if up {
            steps.floor() + 1.0
        } else {
            steps.ceil() - 1.0
        };
        let next = Self {
            quantity: next * step,
            portion: self.portion.clone(),
        };
        next.check().is_ok().then_some(next)
    }

    /// Whether it can be logged.
    pub fn check(&self) -> Result<(), FoodError> {
        if self.quantity <= 0.0 {
            return Err(FoodError::AmountOutOfRange);
        }
        check_size(self.total())
    }
}

pub(crate) fn check_size(size: f64) -> Result<(), FoodError> {
    let fits = size > 0.0 && size <= MOST;
    fits.then_some(()).ok_or(FoodError::AmountOutOfRange)
}

/// An own food as its form holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    pub base: Base,
    pub values: Values,
}

impl Draft {
    /// The name to save, once the values are fine.
    pub(crate) fn check(&self) -> Result<&str, FoodError> {
        self.values.check(self.base)?;
        name(&self.name)
    }
}

pub(crate) fn name(text: &str) -> Result<&str, FoodError> {
    Some(text.trim())
        .filter(|name| !name.is_empty())
        .ok_or(FoodError::NameMissing)
}

/// Creates an own food and returns it, for the amount sheet to open.
pub fn create(store: &Store, id: Uuid, now: i64, draft: &Draft) -> Result<FoodId, FoodError> {
    insert(store, id, now, None, draft)
}

/// Creates the own food of a barcode, which the next scan of it finds.
pub fn create_with_code(
    store: &Store,
    id: Uuid,
    now: i64,
    code: &Code,
    draft: &Draft,
) -> Result<FoodId, FoodError> {
    insert(store, id, now, Some(code), draft)
}

fn insert(
    store: &Store,
    id: Uuid,
    now: i64,
    code: Option<&Code>,
    draft: &Draft,
) -> Result<FoodId, FoodError> {
    let name = draft.check()?;
    let values = &draft.values;
    store.conn().execute(
        "INSERT INTO own_food
            (id, name, base, kcal, protein, carbs, fat, fibre, sugar, salt, updated_at, code)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        (
            id.to_string(),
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
            code.map(Code::as_str),
        ),
    )?;
    Ok(FoodId::Own(id.to_string()))
}

/// Changes an own food. Entries keep the values they were logged with. After a change of the base
/// its portions and last amount are gone, until the base is changed back.
pub fn update(store: &Store, now: i64, id: &FoodId, draft: &Draft) -> Result<(), FoodError> {
    let name = draft.check()?;
    let values = &draft.values;
    let tx = store.conn().unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE own_food SET name = ?1, base = ?2, kcal = ?3, protein = ?4, carbs = ?5, fat = ?6,
            fibre = ?7, sugar = ?8, salt = ?9, updated_at = ?10
         WHERE id = ?11 AND deleted_at IS NULL",
        (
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
            own(id)?,
        ),
    )?;
    if changed == 0 {
        return Err(FoodError::UnknownFood);
    }
    recipe::follow(&tx, id)?;
    tx.commit()?;
    Ok(())
}

/// Deletes an own food. Its entries stay.
pub fn delete(store: &Store, now: i64, id: &FoodId) -> Result<(), FoodError> {
    store.conn().execute(
        "UPDATE own_food SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        (now, own(id)?),
    )?;
    Ok(())
}

fn own(id: &FoodId) -> Result<&str, FoodError> {
    match id {
        FoodId::Own(id) => Ok(id),
        FoodId::Bls(_) | FoodId::Off(_) | FoodId::Recipe(_) | FoodId::Estimate(_) => {
            Err(FoodError::UnknownFood)
        }
    }
}

/// What the amount sheet of a food opens with.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub food: Food,
    /// The last one, else one of the first portion, else 100 g, 100 ml or one portion.
    pub amount: Amount,
    pub portions: Vec<Portion>,
    /// Whether the kcal and the macros of a product clearly contradict each other.
    pub is_doubtful: bool,
    /// Of one portion of a recipe, empty for any other food.
    pub ingredients: Vec<Ingredient>,
}

/// The food as it is now, None once it is deleted; the form of an own food starts from it too.
pub fn sheet(store: &Store, id: &FoodId) -> Result<Option<Sheet>, FoodError> {
    let Some(food) = find(store.conn(), id)? else {
        return Ok(None);
    };
    let portions = Portions::all(store.conn())?;
    let portions = portions.of(&food);
    let amount = last_amount(store.conn(), &food, portions)?.unwrap_or_else(|| {
        let first = portions.iter().find(|portion| portion.name != GRAM);
        Amount::start(food.base, first.cloned())
    });
    let portions = portions.to_vec();
    let recipe = recipe::find(store.conn(), id)?;
    Ok(Some(Sheet {
        is_doubtful: product::is_doubtful(store.conn(), id)?,
        ingredients: recipe.map(|recipe| recipe.portion()).unwrap_or_default(),
        food,
        amount,
        portions,
    }))
}

/// What Plus puts on the plate. None if it has to ask for the amount.
pub(crate) fn last_amount(
    conn: &Connection,
    food: &Food,
    portions: &[Portion],
) -> Result<Option<Amount>, FoodError> {
    let last = log::last(conn, &food.id)?;
    Ok(last.and_then(|entry| again(&entry, food, portions)))
}

/// The amount of an entry for logging its food again: a portion with the size it has now, or
/// without the portion once that is deleted. None if the food has another base by now.
pub(crate) fn again(entry: &log::Entry, food: &Food, portions: &[Portion]) -> Option<Amount> {
    if entry.food.base != food.base {
        return None;
    }
    let Some(portion) = &entry.amount.portion else {
        return Some(entry.amount.clone());
    };
    let portion = portions.iter().find(|p| p.name == portion.name);
    let amount = Amount {
        quantity: portion.map_or(entry.amount.total(), |_| entry.amount.quantity),
        portion: portion.cloned(),
    };
    // The portion can have grown past what an entry holds.
    amount.check().is_ok().then_some(amount)
}

/// Names a food to find it again. Every estimate is a food of its own, also when Claude is told the
/// same again.
pub(crate) fn key(food: &Food) -> String {
    match food.id {
        FoodId::Estimate(_) => format!("claude:{}", fold(&food.name)),
        _ => food.id.to_string(),
    }
}

/// Whether a portion with this name is the gram of a recipe, which comes from its weight.
pub fn is_gram(food: &FoodId, portion: &str) -> bool {
    portion == GRAM && matches!(food, FoodId::Recipe(_))
}

/// Gives a food a portion, or the one it has under this name another size. Returns it as saved.
/// The name of the gram of a recipe is taken.
pub fn save_portion(
    store: &Store,
    id: Uuid,
    now: i64,
    food: &FoodId,
    portion: &Portion,
) -> Result<Portion, FoodError> {
    let name = name(&portion.name)?;
    check_size(portion.size)?;
    if is_gram(food, name) {
        return Err(FoodError::NameTaken);
    }
    let base = base(store.conn(), food)?;
    let tx = store.conn().unchecked_transaction()?;
    tx.execute(
        "INSERT INTO food_portion (id, food, base, name, size, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (food, base, name) DO UPDATE SET
            size = excluded.size, updated_at = excluded.updated_at, deleted_at = NULL",
        (id.to_string(), food, base, name, portion.size, now),
    )?;
    recipe::follow(&tx, food)?;
    tx.commit()?;
    Ok(Portion {
        name: name.to_owned(),
        size: portion.size,
    })
}

/// Deletes the portion of a food with this name. Entries keep it.
pub fn delete_portion(store: &Store, now: i64, food: &FoodId, name: &str) -> Result<(), FoodError> {
    let base = base(store.conn(), food)?;
    store.conn().execute(
        "UPDATE food_portion SET updated_at = ?1, deleted_at = ?1
         WHERE food = ?2 AND base = ?3 AND name = ?4 AND deleted_at IS NULL",
        (now, food, base, name),
    )?;
    Ok(())
}

fn base(conn: &Connection, food: &FoodId) -> Result<Base, FoodError> {
    let food = find(conn, food)?.ok_or(FoodError::UnknownFood)?;
    Ok(food.base)
}

/// The size of a portion now, or its last one if it is deleted.
pub(crate) fn last_size(
    conn: &Connection,
    food: &Food,
    portion: &str,
) -> Result<Option<f64>, FoodError> {
    let sql = "SELECT size FROM food_portion WHERE food = ?1 AND base = ?2 AND name = ?3";
    let mut stmt = conn.prepare_cached(sql)?;
    let size = stmt.query_row((&food.id, food.base, portion), |row| row.get(0));
    Ok(size.optional()?)
}

/// Every portion, in order of creation, the grams of a recipe last.
pub(crate) struct Portions(HashMap<(FoodId, Base), Vec<Portion>>);

impl Portions {
    pub fn all(conn: &Connection) -> Result<Self, FoodError> {
        let mut portions: HashMap<_, Vec<_>> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT food, base, name, size FROM food_portion WHERE deleted_at IS NULL ORDER BY id",
        )?;
        let mut rows = stmt.query(())?;
        while let Some(row) = rows.next()? {
            let portion = Portion {
                name: row.get("name")?,
                size: row.get("size")?,
            };
            let food = (row.get("food")?, row.get("base")?);
            portions.entry(food).or_default().push(portion);
        }
        for (recipe, gram) in recipe::grams(conn)? {
            let of_recipe = portions.entry((recipe, Base::Portion)).or_default();
            of_recipe.push(gram);
        }
        Ok(Self(portions))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0
            .values()
            .flatten()
            .map(|portion| portion.name.as_str())
    }

    /// Those that fit the base the food has now.
    pub fn of(&self, food: &Food) -> &[Portion] {
        let portions = self.0.get(&(food.id.clone(), food.base));
        portions.map_or(&[], Vec::as_slice)
    }
}

/// What an amount of a food can be changed to: the portion it has, then the others its food has now.
pub fn portions(
    store: &Store,
    food: &Food,
    used: Option<&Portion>,
) -> Result<Vec<Portion>, FoodError> {
    let all = Portions::all(store.conn())?;
    let others = all.of(food).iter().filter(|portion| Some(*portion) != used);
    Ok(used.into_iter().chain(others).cloned().collect())
}

/// The food as it is now. One that a newer BLS no longer has is as it was last logged.
pub(crate) fn find(conn: &Connection, id: &FoodId) -> Result<Option<Food>, FoodError> {
    match id {
        FoodId::Bls(_) => match bls::entry(id) {
            Some(entry) => Ok(Some(entry.food.clone())),
            None => Ok(log::last(conn, id)?.map(|entry| entry.food)),
        },
        FoodId::Own(own) => {
            let sql = "SELECT * FROM own_food WHERE id = ?1 AND deleted_at IS NULL";
            Ok(conn.query_row(sql, [own], read_own).optional()?)
        }
        FoodId::Off(code) => product::find(conn, code),
        FoodId::Recipe(_) => {
            let recipe = recipe::find(conn, id)?;
            Ok(recipe.map(|recipe| recipe::food(id.clone(), recipe)))
        }
        FoodId::Estimate(_) => Ok(log::last(conn, id)?.map(|entry| entry.food)),
    }
}

/// An ingredient as it is now, or as it was when it was deleted. None for a code that a newer BLS
/// no longer has, and for an estimate, which never changes.
pub(crate) fn last_known(conn: &Connection, id: &FoodId) -> Result<Option<Food>, FoodError> {
    match id {
        FoodId::Bls(_) => Ok(bls::entry(id).map(|entry| entry.food.clone())),
        FoodId::Own(own) => {
            let mut stmt = conn.prepare_cached("SELECT * FROM own_food WHERE id = ?1")?;
            Ok(stmt.query_row([own], read_own).optional()?)
        }
        FoodId::Off(_) | FoodId::Recipe(_) => find(conn, id),
        FoodId::Estimate(_) => Ok(None),
    }
}

/// The own food made for a code, the latest if there are several.
pub(crate) fn own_with_code(conn: &Connection, code: &Code) -> Result<Option<FoodId>, FoodError> {
    let sql = "SELECT id FROM own_food WHERE code = ?1 AND deleted_at IS NULL
        ORDER BY id DESC LIMIT 1";
    let id = conn.query_row(sql, [code.as_str()], |row| row.get(0));
    Ok(id.optional()?.map(FoodId::Own))
}

/// Every own food.
pub(crate) fn all_own(conn: &Connection) -> Result<Vec<Food>, FoodError> {
    let mut stmt = conn.prepare("SELECT * FROM own_food WHERE deleted_at IS NULL")?;
    let foods = stmt.query_map((), read_own)?;
    Ok(foods.collect::<Result<_, _>>()?)
}

fn read_own(row: &Row<'_>) -> rusqlite::Result<Food> {
    Ok(Food {
        id: FoodId::Own(row.get("id")?),
        name: row.get("name")?,
        base: row.get("base")?,
        values: Values::read(row)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_steps_to_round_ones() {
        let step = |quantity, base, up| {
            let amount = Amount {
                quantity,
                portion: None,
            };
            amount.step(base, up).map(|next| next.quantity)
        };
        let ends = |quantity, base| (step(quantity, base, false), step(quantity, base, true));
        for (quantity, less, more) in [
            (3.0, None, Some(5.0)),
            (5.0, None, Some(10.0)),
            (47.0, Some(45.0), Some(50.0)),
            (50.0, Some(45.0), Some(60.0)),
            (125.0, Some(120.0), Some(130.0)),
            (500.0, Some(490.0), Some(550.0)),
            (10_000.0, Some(9_950.0), None),
        ] {
            assert_eq!(ends(quantity, Base::Gram), (less, more), "{quantity}");
        }
        assert_eq!(ends(1.0, Base::Portion), (Some(0.5), Some(1.5)));
        assert_eq!(ends(0.5, Base::Portion), (None, Some(1.0)));
        assert_eq!(ends(1.2, Base::Portion), (Some(1.0), Some(1.5)));
        let of = |name: &str| Amount {
            quantity: 100.0,
            portion: Some(Portion {
                name: name.into(),
                size: 2.0,
            }),
        };
        let next = |name| of(name).step(Base::Gram, true).map(|next| next.quantity);
        assert_eq!((next("slice"), next(GRAM)), (Some(100.5), Some(110.0)));
    }
}
