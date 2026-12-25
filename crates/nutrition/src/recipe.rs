//! Recipes: foods made of other foods. Their values are always the sum of the ingredients, for
//! one portion.

use std::collections::BTreeSet;

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Params, Row, params};
use uuid::Uuid;

use crate::food::{self, Amount, Base, Food, FoodError, FoodId, GRAM, Portion, Values};
use crate::log::{self, Meal, Totals};

#[derive(Debug, thiserror::Error)]
pub enum RecipeError {
    #[error(transparent)]
    Food(#[from] FoodError),
    #[error("a recipe needs an ingredient")]
    NoIngredients,
    #[error("a recipe cannot hold a recipe")]
    RecipeInside,
}

impl From<rusqlite::Error> for RecipeError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Food(e.into())
    }
}

/// An amount of a food in a recipe or in an entry of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Ingredient {
    /// In a recipe as it is now, in an entry as it was logged.
    pub food: Food,
    pub amount: Amount,
}

impl Ingredient {
    pub(crate) fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        let name: Option<String> = row.get("portion_name")?;
        let size: Option<f64> = row.get("portion_size")?;
        Ok(Self {
            food: Food {
                id: row.get("food")?,
                name: row.get("name")?,
                base: row.get("base")?,
                values: Values::read(row)?,
            },
            amount: Amount {
                quantity: row.get("quantity")?,
                portion: name.zip(size).map(|(name, size)| Portion { name, size }),
            },
        })
    }

    /// With the food and the size of the portion as they are now, or as they last were. Unchanged
    /// if the food has another base by now, for which the amount means nothing.
    pub(crate) fn current(self, conn: &Connection) -> Result<Self, FoodError> {
        let food = food::last_known(conn, &self.food.id)?;
        let Some(food) = food.filter(|food| food.base == self.food.base) else {
            return Ok(self);
        };
        let mut amount = self.amount;
        if let Some(portion) = &mut amount.portion {
            let size = food::last_size(conn, &food, &portion.name)?;
            portion.size = size.unwrap_or(portion.size);
        }
        Ok(Self { food, amount })
    }
}

/// The ingredients in an amount of a recipe, from those of one portion.
pub fn for_amount(portion: &[Ingredient], amount: &Amount) -> Vec<Ingredient> {
    times(portion, amount.total())
}

/// The ingredients of one portion, from those in an amount.
pub(crate) fn for_portion(ingredients: &[Ingredient], amount: &Amount) -> Vec<Ingredient> {
    times(ingredients, 1.0 / amount.total())
}

fn times(ingredients: &[Ingredient], factor: f64) -> Vec<Ingredient> {
    let mut ingredients = ingredients.to_vec();
    for ingredient in &mut ingredients {
        ingredient.amount.quantity *= factor;
    }
    ingredients
}

pub(crate) fn check(ingredients: &[Ingredient]) -> Result<(), RecipeError> {
    if ingredients.is_empty() {
        return Err(RecipeError::NoIngredients);
    }
    for ingredient in ingredients {
        if matches!(ingredient.food.id, FoodId::Recipe(_)) {
            return Err(RecipeError::RecipeInside);
        }
        ingredient.amount.check()?;
    }
    Ok(())
}

/// A recipe as its form holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    /// For all portions together.
    pub ingredients: Vec<Ingredient>,
    pub portions: f64,
    /// Of the finished dish, in g.
    pub weight: Option<f64>,
}

impl Draft {
    /// For one portion. The portions have to be more than 0, here and in [`Self::gram`].
    pub fn totals(&self) -> Totals {
        Totals::of(&self.portion())
    }

    /// The unit to log by weight: how much of a portion 1 g is. None without a weight.
    pub fn gram(&self) -> Option<Portion> {
        self.weight.map(|weight| Portion {
            name: GRAM.to_owned(),
            size: self.portions / weight,
        })
    }

    /// None without a weight, or while it is 0.
    pub fn totals_per_100_g(&self) -> Option<Totals> {
        self.weight
            .filter(|weight| *weight > 0.0)
            .map(|weight| Totals::of(&times(&self.ingredients, 100.0 / weight)))
    }

    /// The ingredients of one portion.
    pub(crate) fn portion(&self) -> Vec<Ingredient> {
        times(&self.ingredients, 1.0 / self.portions)
    }

    /// The name to save, once the rest is fine.
    fn check(&self) -> Result<&str, RecipeError> {
        food::check_size(self.portions)?;
        self.weight.map_or(Ok(()), food::check_size)?;
        check(&self.ingredients)?;
        Ok(food::name(&self.name)?)
    }
}

/// Creates a recipe and returns it, for the amount sheet to open.
pub fn create(store: &Store, id: Uuid, now: i64, draft: &Draft) -> Result<FoodId, RecipeError> {
    draft.check()?;
    let tx = store.conn().unchecked_transaction()?;
    let id = insert(&tx, id, now, draft)?;
    tx.commit()?;
    Ok(id)
}

/// Saves a new recipe that is known to be fine.
fn insert(conn: &Connection, id: Uuid, now: i64, draft: &Draft) -> Result<FoodId, FoodError> {
    let id = id.to_string();
    conn.execute(
        "INSERT INTO recipe (id, name, portions, weight, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        (
            &id,
            food::name(&draft.name)?,
            draft.portions,
            draft.weight,
            now,
        ),
    )?;
    save_ingredients(conn, &id, &draft.ingredients)?;
    Ok(FoodId::Recipe(id))
}

/// Changes a recipe. Entries keep what they were logged with.
pub fn update(store: &Store, now: i64, id: &FoodId, draft: &Draft) -> Result<(), RecipeError> {
    let tx = store.conn().unchecked_transaction()?;
    save(&tx, now, id, draft)?;
    tx.commit()?;
    Ok(())
}

fn save(conn: &Connection, now: i64, id: &FoodId, draft: &Draft) -> Result<(), RecipeError> {
    let name = draft.check()?;
    let id = recipe(id)?;
    let changed = conn.execute(
        "UPDATE recipe SET name = ?1, portions = ?2, weight = ?3, is_cooked = 0, updated_at = ?4
         WHERE id = ?5 AND deleted_at IS NULL",
        (name, draft.portions, draft.weight, now, id),
    )?;
    if changed == 0 {
        return Err(FoodError::UnknownFood.into());
    }
    Ok(save_ingredients(conn, id, &draft.ingredients)?)
}

/// Saves the recipe of a dish that is logged, which is known to be fine, and returns it. One that
/// the same dish became before gets its newest amounts instead of a second one beside it: with the
/// same `id` after the log was undone, or with the same name and foods. What was edited since stays
/// as it is.
pub(crate) fn cook(
    conn: &Connection,
    now: i64,
    id: &str,
    draft: &Draft,
) -> Result<FoodId, FoodError> {
    let own = FoodId::Recipe(id.to_owned());
    if find(conn, &own)?.is_some() && !is_cooked(conn, &own)? {
        return Ok(own);
    }
    let of = |draft: &Draft| -> BTreeSet<String> {
        let foods = draft.ingredients.iter();
        foods.map(|i| food::key(&i.food)).collect()
    };
    let name = food::name(&draft.name)?;
    let mut same = query(conn, "AND name = ?1 AND is_cooked", [name])?;
    same.retain(|(id, other)| *id == own || of(other) == of(draft));
    let id = match same.iter().any(|(id, _)| *id == own) {
        true => own,
        false => same.pop().map_or(own, |(id, _)| id),
    };
    conn.execute(
        "INSERT INTO recipe (id, name, portions, weight, is_cooked, updated_at)
         VALUES (?1, ?2, ?3, ?4, 1, ?5)
         ON CONFLICT (id) DO UPDATE SET
            name = excluded.name, portions = excluded.portions, weight = excluded.weight,
            is_cooked = 1, updated_at = excluded.updated_at, deleted_at = NULL",
        (recipe(&id)?, name, draft.portions, draft.weight, now),
    )?;
    save_ingredients(conn, recipe(&id)?, &draft.ingredients)?;
    Ok(id)
}

/// Removes the recipe that the dish `id` became, unless it was edited or is used in the log or on
/// the plate.
pub(crate) fn uncook(conn: &Connection, now: i64, id: &str) -> Result<(), FoodError> {
    let id = FoodId::Recipe(id.to_owned());
    let sql = "SELECT EXISTS (SELECT 1 FROM food_entry WHERE food = ?1 AND deleted_at IS NULL)
            OR EXISTS (SELECT 1 FROM plate_entry WHERE food = ?1 AND deleted_at IS NULL)";
    let is_used: bool = conn.query_row(sql, [&id], |row| row.get(0))?;
    if !is_used && is_cooked(conn, &id)? {
        remove(conn, now, &id)?;
    }
    Ok(())
}

/// Whether it is as a dish was logged, not edited since.
fn is_cooked(conn: &Connection, id: &FoodId) -> Result<bool, FoodError> {
    let sql = "SELECT is_cooked FROM recipe WHERE id = ?1";
    let is_cooked = conn.query_row(sql, [recipe(id)?], |row| row.get(0));
    Ok(is_cooked.optional()?.unwrap_or(false))
}

/// How much of a food there is, in g, ml or portions by its base.
pub(crate) struct Total {
    food: FoodId,
    base: Base,
    amount: f64,
}

/// Each food once: it can be there twice, and in another unit it is still as much.
pub(crate) fn food_totals(ingredients: &[Ingredient]) -> Vec<Total> {
    let mut totals: Vec<Total> = Vec::new();
    for Ingredient { food, amount } in ingredients {
        match totals.iter_mut().find(|total| total.is_of(food)) {
            Some(total) => total.amount += amount.total(),
            None => totals.push(Total {
                food: food.id.clone(),
                base: food.base,
                amount: amount.total(),
            }),
        }
    }
    totals
}

impl Total {
    fn is_of(&self, food: &Food) -> bool {
        self.food == food.id && self.base == food.base
    }
}

/// What one portion of an entry held before the changes that its recipe did not get. None if
/// there are no such changes.
pub(crate) fn original(
    conn: &Connection,
    table: &str,
    entry: &str,
) -> Result<Option<Vec<Total>>, FoodError> {
    let sql = format!("SELECT * FROM {table} WHERE owner = ?1");
    let mut stmt = conn.prepare_cached(&sql)?;
    let totals = stmt.query_map([entry], |row| {
        Ok(Total {
            food: row.get("food")?,
            base: row.get("base")?,
            amount: row.get("amount")?,
        })
    })?;
    let totals: Vec<_> = totals.collect::<Result<_, _>>()?;
    Ok((!totals.is_empty()).then_some(totals))
}

/// Keeps what [`original`] returns, nothing once the recipe has the changes.
pub(crate) fn set_original(
    conn: &Connection,
    table: &str,
    entry: &str,
    totals: &[Total],
) -> Result<(), FoodError> {
    conn.execute(&format!("DELETE FROM {table} WHERE owner = ?1"), [entry])?;
    for total in totals {
        conn.execute(
            &format!("INSERT INTO {table} (owner, food, base, amount) VALUES (?1, ?2, ?3, ?4)"),
            (entry, &total.food, total.base, total.amount),
        )?;
    }
    Ok(())
}

/// Makes the change to an entry in its recipe too, given one portion of the entry before and
/// after. Returns false, and leaves the recipe as it is, if that would take its last ingredient
/// or give it more of one than fits.
pub(crate) fn repeat_change(
    conn: &Connection,
    now: i64,
    id: &FoodId,
    before: &[Total],
    after: &[Ingredient],
) -> Result<bool, RecipeError> {
    let mut draft = find(conn, id)?.ok_or(FoodError::UnknownFood)?;
    draft.ingredients = changed(&draft, before, after);
    if check(&draft.ingredients).is_err() {
        return Ok(false);
    }
    save(conn, now, id, &draft)?;
    Ok(true)
}

/// The ingredients of a recipe after a change to an entry. Foods the entry has more or less of
/// change by the same factor, whatever amount and unit the recipe has by now. New ones are added
/// for all portions, unless the recipe got them too in the meantime. All else stays.
fn changed(recipe: &Draft, before: &[Total], after: &[Ingredient]) -> Vec<Ingredient> {
    let totals = food_totals(after);
    let factor = |food: &Food| -> f64 {
        // The base can be another one by now.
        let old = before
            .iter()
            .find(|old| old.is_of(food))
            .or_else(|| before.iter().find(|old| old.food == food.id));
        old.map_or(1.0, |old| {
            let new = totals
                .iter()
                .find(|new| new.food == old.food && new.base == old.base);
            new.map_or(0.0, |new| new.amount / old.amount)
        })
    };
    let mut ingredients = Vec::new();
    for ingredient in &recipe.ingredients {
        let factor = factor(&ingredient.food);
        if factor > 0.0 {
            let mut ingredient = ingredient.clone();
            // Scaling to an amount and back leaves a trace.
            if (factor - 1.0).abs() > 1e-9 {
                ingredient.amount.quantity *= factor;
            }
            ingredients.push(ingredient);
        }
    }
    let there = food_totals(&ingredients);
    let is_new = |food: &Food| !before.iter().chain(&there).any(|total| total.is_of(food));
    let added = after.iter().filter(|i| is_new(&i.food)).cloned();
    ingredients.extend(times(&added.collect::<Vec<_>>(), recipe.portions));
    ingredients
}

/// Deletes a recipe. Its entries stay.
pub fn delete(store: &Store, now: i64, id: &FoodId) -> Result<(), FoodError> {
    remove(store.conn(), now, id)
}

fn remove(conn: &Connection, now: i64, id: &FoodId) -> Result<(), FoodError> {
    conn.execute(
        "UPDATE recipe SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        (now, recipe(id)?),
    )?;
    Ok(())
}

fn recipe(id: &FoodId) -> Result<&str, FoodError> {
    match id {
        FoodId::Recipe(id) => Ok(id),
        FoodId::Bls(_) | FoodId::Own(_) | FoodId::Off(_) | FoodId::Estimate(_) => {
            Err(FoodError::UnknownFood)
        }
    }
}

/// The recipe as it is now, for its form. None once it is deleted.
pub fn draft(store: &Store, id: &FoodId) -> Result<Option<Draft>, FoodError> {
    find(store.conn(), id)
}

/// The form of a new recipe from what a meal holds, with one portion and still without a name.
/// A recipe in the meal comes as its ingredients, as much as was eaten.
pub fn from_meal(store: &Store, day: Date, meal: Meal) -> Result<Draft, FoodError> {
    let conn = store.conn();
    let mut ingredients = Vec::new();
    for entry in log::of_day(conn, day)? {
        if entry.meal == meal {
            ingredients.extend(log::foods(conn, &entry)?);
        }
    }
    let current = ingredients.into_iter().map(|i| i.current(conn));
    Ok(Draft {
        name: String::new(),
        ingredients: current.collect::<Result<_, _>>()?,
        portions: 1.0,
        weight: None,
    })
}

/// None for another food and for a deleted recipe.
pub(crate) fn find(conn: &Connection, id: &FoodId) -> Result<Option<Draft>, FoodError> {
    let FoodId::Recipe(id) = id else {
        return Ok(None);
    };
    let found = query(conn, "AND id = ?1", [id])?.pop();
    Ok(found.map(|(_, draft)| draft))
}

/// Every recipe as a food.
pub(crate) fn all(conn: &Connection) -> Result<Vec<Food>, FoodError> {
    let recipes = query(conn, "", ())?.into_iter();
    Ok(recipes.map(|(id, draft)| food(id, draft)).collect())
}

pub(crate) fn food(id: FoodId, draft: Draft) -> Food {
    Food {
        id,
        base: Base::Portion,
        values: draft.totals().values(),
        name: draft.name,
    }
}

/// The unit to log each recipe with a weight by.
pub(crate) fn grams(conn: &Connection) -> Result<Vec<(FoodId, Portion)>, FoodError> {
    let recipes = without_ingredients(conn, "", ())?.into_iter();
    let grams = recipes.filter_map(|(id, draft)| Some((id, draft.gram()?)));
    Ok(grams.collect())
}

fn query(
    conn: &Connection,
    filter: &str,
    params: impl Params,
) -> Result<Vec<(FoodId, Draft)>, FoodError> {
    let mut recipes = without_ingredients(conn, filter, params)?;
    for (id, draft) in &mut recipes {
        draft.ingredients = ingredients_of(conn, IN_RECIPE, recipe(id)?)?;
        for ingredient in &mut draft.ingredients {
            // The others were saved when they changed; the BLS changes with the app.
            if let Some(entry) = crate::bls::entry(&ingredient.food.id) {
                ingredient.food = entry.food.clone();
            }
        }
    }
    Ok(recipes)
}

fn without_ingredients(
    conn: &Connection,
    filter: &str,
    params: impl Params,
) -> Result<Vec<(FoodId, Draft)>, FoodError> {
    let sql = format!("SELECT * FROM recipe WHERE deleted_at IS NULL {filter}");
    let mut stmt = conn.prepare_cached(&sql)?;
    let recipes = stmt.query_map(params, |row| {
        let draft = Draft {
            name: row.get("name")?,
            ingredients: Vec::new(),
            portions: row.get("portions")?,
            weight: row.get("weight")?,
        };
        Ok((FoodId::Recipe(row.get("id")?), draft))
    })?;
    Ok(recipes.collect::<Result<_, _>>()?)
}

/// The table of the ingredients of recipes, beside those of [`crate::kept`].
const IN_RECIPE: &str = "recipe_ingredient";

pub(crate) fn ingredients_of(
    conn: &Connection,
    table: &str,
    owner: &str,
) -> Result<Vec<Ingredient>, FoodError> {
    let sql = format!("SELECT * FROM {table} WHERE owner = ?1 ORDER BY position");
    let mut stmt = conn.prepare_cached(&sql)?;
    let ingredients = stmt.query_map([owner], Ingredient::read)?;
    Ok(ingredients.collect::<Result<_, _>>()?)
}

/// Replaces the ingredients of a recipe or entry.
pub(crate) fn replace_ingredients(
    conn: &Connection,
    table: &str,
    owner: &str,
    ingredients: &[Ingredient],
) -> Result<(), FoodError> {
    conn.execute(&format!("DELETE FROM {table} WHERE owner = ?1"), [owner])?;
    let mut stmt = conn.prepare_cached(&format!(
        "INSERT INTO {table}
            (owner, position, food, name, base, kcal, protein, carbs, fat, fibre, sugar, salt,
             quantity, portion_name, portion_size)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)"
    ))?;
    for (position, Ingredient { food, amount }) in (0_u32..).zip(ingredients) {
        let values = &food.values;
        let portion = amount.portion.as_ref();
        stmt.execute(params![
            owner,
            position,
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
        ])?;
    }
    Ok(())
}

/// Saves the ingredients of a recipe as their foods are now.
fn save_ingredients(
    conn: &Connection,
    id: &str,
    ingredients: &[Ingredient],
) -> Result<(), FoodError> {
    let current = ingredients.iter().cloned().map(|i| i.current(conn));
    let current: Vec<_> = current.collect::<Result<_, _>>()?;
    replace_ingredients(conn, IN_RECIPE, id, &current)
}

/// Brings the recipes with a food up to date. Whatever changes a food or the size of a portion
/// calls it in the same transaction, so a recipe always holds the last values of its foods.
pub(crate) fn follow(conn: &Connection, food: &FoodId) -> Result<(), FoodError> {
    let mut stmt =
        conn.prepare_cached("SELECT DISTINCT owner FROM recipe_ingredient WHERE food = ?1")?;
    let recipes = stmt.query_map([food], |row| row.get(0))?;
    let recipes: Vec<String> = recipes.collect::<Result<_, _>>()?;
    for id in recipes {
        save_ingredients(conn, &id, &ingredients_of(conn, IN_RECIPE, &id)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::{Adjusted, Adjustment, New};
    use crate::plate;
    use crate::search::{self, Found};
    use jiff::civil::date;

    const TODAY: Date = date(2026, 3, 1);

    fn store() -> Store {
        Store::open_in_memory(&[hugin_store::setting::MIGRATIONS, crate::MIGRATIONS]).unwrap()
    }

    fn form(name: &str, base: Base, kcal: f64, fibre: Option<f64>) -> food::Draft {
        food::Draft {
            name: name.to_owned(),
            base,
            values: Values {
                kcal,
                protein: 10.0,
                carbs: 0.0,
                fat: 0.0,
                fibre,
                sugar: None,
                salt: Some(0.0),
            },
        }
    }

    fn own(store: &Store, name: &str, kcal: f64, fibre: Option<f64>) -> FoodId {
        let form = form(name, Base::Gram, kcal, fibre);
        food::create(store, Uuid::now_v7(), 1, &form).unwrap()
    }

    fn change(store: &Store, id: &FoodId, base: Base, kcal: f64) {
        food::update(store, 2, id, &form("Changed", base, kcal, None)).unwrap();
    }

    fn save_portion(store: &Store, food: &FoodId, name: &str, size: f64) {
        let name = name.to_owned();
        food::save_portion(store, Uuid::now_v7(), 1, food, &Portion { name, size }).unwrap();
    }

    fn plain(quantity: f64) -> Amount {
        let portion = None;
        Amount { quantity, portion }
    }

    fn of(quantity: f64, name: &str, size: f64) -> Amount {
        let name = name.to_owned();
        let portion = Some(Portion { name, size });
        Amount { quantity, portion }
    }

    fn ingredient(store: &Store, id: &FoodId, amount: Amount) -> Ingredient {
        let food = food::sheet(store, id).unwrap().unwrap().food;
        Ingredient { food, amount }
    }

    fn draft(ingredients: Vec<Ingredient>, portions: f64, weight: Option<f64>) -> Draft {
        Draft {
            name: " Pasta ".to_owned(),
            ingredients,
            portions,
            weight,
        }
    }

    fn save(store: &Store, draft: &Draft) -> FoodId {
        create(store, Uuid::now_v7(), 1, draft).unwrap()
    }

    /// 400 g noodles with 300 kcal and 200 g cheese with 400 kcal per 100 g, for 2 portions of
    /// 500 g: 1000 kcal each.
    fn pasta(store: &Store) -> (FoodId, FoodId, FoodId) {
        let noodles = own(store, "Noodles", 300.0, Some(3.0));
        let cheese = own(store, "Cheese", 400.0, Some(1.0));
        let ingredients = vec![
            ingredient(store, &noodles, plain(400.0)),
            ingredient(store, &cheese, plain(200.0)),
        ];
        let pasta = save(store, &draft(ingredients, 2.0, Some(1000.0)));
        (pasta, noodles, cheese)
    }

    fn new(food: &FoodId, amount: Amount) -> New {
        New {
            day: TODAY,
            meal: Meal::Lunch,
            food: food.clone(),
            amount,
        }
    }

    fn log(store: &Store, food: &FoodId, amount: Amount) -> String {
        let id = Uuid::now_v7();
        log::add(store, id, 1, TODAY, &new(food, amount)).unwrap();
        id.to_string()
    }

    /// Logs a recipe with other ingredients, as the app does.
    fn add_adjusted(
        store: &Store,
        id: Uuid,
        new: &New,
        adjustment: &Adjustment,
    ) -> Result<Adjusted, RecipeError> {
        let on_plate = Uuid::now_v7();
        let adjusted = plate::add_adjusted(store, on_plate, 1, &new.food, &new.amount, adjustment)?;
        plate::log(store, || id, 1, TODAY, new.day, new.meal)?;
        Ok(adjusted)
    }

    fn entry(store: &Store, id: &str) -> log::Sheet {
        log::sheet(store, id).unwrap().unwrap()
    }

    fn eaten(store: &Store, id: &str) -> f64 {
        entry(store, id).entry.values().kcal
    }

    /// Of one portion.
    fn kcal(store: &Store, recipe: &FoodId) -> f64 {
        food::sheet(store, recipe)
            .unwrap()
            .unwrap()
            .food
            .values
            .kcal
    }

    fn quantities(ingredients: &[Ingredient]) -> Vec<f64> {
        ingredients.iter().map(|i| i.amount.quantity).collect()
    }

    #[test]
    fn values_are_the_sum_per_portion_and_per_100_g() {
        let store = store();
        let (pasta, ..) = pasta(&store);
        let saved = super::draft(&store, &pasta).unwrap().unwrap();
        assert_eq!(saved.name, "Pasta");
        assert_eq!(saved.totals().kcal, 1000.0);
        // 12 g and 2 g for both portions.
        assert_eq!(saved.totals().fibre.grams, Some(7.0));
        assert_eq!(saved.totals_per_100_g().unwrap().kcal, 200.0);

        let half = Draft {
            portions: 0.5,
            weight: None,
            ..saved
        };
        assert_eq!(half.totals().kcal, 4000.0);
        assert_eq!(half.totals_per_100_g(), None);
    }

    #[test]
    fn a_value_one_ingredient_lacks_is_unknown_and_a_total_counts_the_others() {
        let store = store();
        let known = own(&store, "Noodles", 300.0, Some(3.0));
        let unknown = own(&store, "Sauce", 50.0, None);
        let ingredients = [&known, &unknown].map(|id| ingredient(&store, id, plain(100.0)));
        let form = draft(ingredients.to_vec(), 1.0, None);
        let is = |sum: log::Sum| (sum.grams, sum.is_complete);
        assert_eq!(is(form.totals().fibre), (Some(3.0), false));
        let recipe = save(&store, &form);
        let values = food::sheet(&store, &recipe).unwrap().unwrap().food.values;
        assert_eq!((values.kcal, values.fibre), (350.0, None));
        assert_eq!(values.salt, Some(0.0));

        log(&store, &recipe, plain(2.0));
        log(&store, &known, plain(100.0));
        let totals = log::summary(&store, TODAY).unwrap().unwrap();
        assert_eq!(
            (totals.kcal, is(totals.fibre)),
            (1000.0, (Some(9.0), false))
        );
        assert_eq!(is(totals.salt), (Some(0.0), true));
        let day = log::day(&store, TODAY).unwrap();
        assert_eq!((day.totals, day.meals[1].totals), (totals, totals));
    }

    #[test]
    fn a_recipe_follows_its_foods_and_keeps_the_last_values_of_a_deleted_one() {
        let store = store();
        let (pasta, _, cheese) = pasta(&store);
        change(&store, &cheese, Base::Gram, 500.0);
        assert_eq!(kcal(&store, &pasta), 1100.0);
        let saved = super::draft(&store, &pasta).unwrap().unwrap();
        assert_eq!(saved.ingredients[1].food.name, "Changed");

        // 200 g mean nothing for a food by the portion.
        change(&store, &cheese, Base::Portion, 80.0);
        assert_eq!(kcal(&store, &pasta), 1100.0);
        change(&store, &cheese, Base::Gram, 600.0);
        assert_eq!(kcal(&store, &pasta), 1200.0);

        food::delete(&store, 3, &cheese).unwrap();
        assert_eq!(kcal(&store, &pasta), 1200.0);
        // Also when the recipe is saved from an old state of the food.
        let mut stale = super::draft(&store, &pasta).unwrap().unwrap();
        stale.ingredients[1].food.values.kcal = 1.0;
        update(&store, 4, &pasta, &stale).unwrap();
        assert_eq!(kcal(&store, &pasta), 1200.0);
    }

    #[test]
    fn a_recipe_follows_the_size_of_a_portion_until_that_is_deleted() {
        let store = store();
        let egg: FoodId = "bls:E111100".parse().unwrap();
        save_portion(&store, &egg, "medium", 50.0);
        let eggs = vec![ingredient(&store, &egg, of(2.0, "medium", 50.0))];
        let per_100 = eggs[0].food.values.kcal;
        let recipe = save(&store, &draft(eggs, 1.0, None));
        assert_eq!(kcal(&store, &recipe), per_100);
        save_portion(&store, &egg, "medium", 100.0);
        assert_eq!(kcal(&store, &recipe), per_100 * 2.0);
        food::delete_portion(&store, 2, &egg, "medium").unwrap();
        assert_eq!(kcal(&store, &recipe), per_100 * 2.0);
    }

    #[test]
    fn the_foods_of_the_bls_are_those_of_the_app_and_a_gone_one_stays() {
        let store = store();
        let oats: FoodId = "bls:C133000".parse().unwrap();
        let recipe = save(
            &store,
            &draft(vec![ingredient(&store, &oats, plain(100.0))], 1.0, None),
        );
        let conn = store.conn();
        conn.execute("UPDATE recipe_ingredient SET kcal = 1", ())
            .unwrap();
        assert_eq!(kcal(&store, &recipe), 348.0);

        conn.execute(
            "UPDATE recipe_ingredient SET kcal = 340, food = 'bls:GONE'",
            (),
        )
        .unwrap();
        assert_eq!(kcal(&store, &recipe), 340.0);
        let saved = super::draft(&store, &recipe).unwrap().unwrap();
        update(&store, 2, &recipe, &saved).unwrap();
        assert_eq!(kcal(&store, &recipe), 340.0);
        assert_eq!(eaten(&store, &log(&store, &recipe, plain(2.0))), 680.0);
    }

    #[test]
    fn a_recipe_logs_by_portion_and_by_weight_and_entries_stay_when_it_changes() {
        let store = store();
        let (pasta, _, cheese) = pasta(&store);
        let sheet = || food::sheet(&store, &pasta).unwrap().unwrap();
        assert_eq!(sheet().amount, plain(1.0));
        let gram = sheet().portions.remove(0);
        assert_eq!(
            Amount::start(Base::Portion, Some(gram)),
            of(100.0, GRAM, 0.002)
        );

        let by_portion = log(&store, &pasta, plain(1.5));
        let by_weight = log(&store, &pasta, of(250.0, GRAM, 0.002));
        let both = || (eaten(&store, &by_portion), eaten(&store, &by_weight));
        assert_eq!(both(), (1500.0, 500.0));

        // The dish now weighs 800 g and has 4 portions of 200 g and 500 kcal.
        let mut changed = super::draft(&store, &pasta).unwrap().unwrap();
        (changed.portions, changed.weight) = (4.0, Some(800.0));
        update(&store, 2, &pasta, &changed).unwrap();
        change(&store, &cheese, Base::Gram, 800.0);
        assert_eq!(both(), (1500.0, 500.0));
        assert_eq!(sheet().amount, of(250.0, GRAM, 0.005));
        // The old entries still count 500 g as a portion.
        for id in [&by_portion, &by_weight] {
            assert_eq!(
                entry(&store, id).portions,
                [of(1.0, GRAM, 0.002).portion.unwrap()]
            );
        }

        changed.weight = None;
        update(&store, 3, &pasta, &changed).unwrap();
        assert_eq!((sheet().amount, sheet().portions), (plain(0.5), vec![]));
        delete(&store, 4, &pasta).unwrap();
        assert_eq!(food::sheet(&store, &pasta).unwrap(), None);
        assert_eq!(both(), (1500.0, 500.0));
        assert_eq!(
            quantities(&entry(&store, &by_weight).ingredients),
            [200.0, 100.0]
        );
    }

    #[test]
    fn an_adjusted_entry_leaves_the_recipe_and_keeps_its_own_values() {
        let store = store();
        let (pasta, _, cheese) = pasta(&store);
        // Half a portion holds 100 g noodles and 50 g cheese. Eaten with 25 g cheese.
        let half = plain(0.5);
        let portion = food::sheet(&store, &pasta).unwrap().unwrap().ingredients;
        let mut eaten_now = for_amount(&portion, &half);
        assert_eq!(quantities(&eaten_now), [100.0, 50.0]);
        eaten_now[1].amount.quantity = 25.0;
        let id = Uuid::now_v7();
        let first = adjustment(&eaten_now, false);
        let new = new(&pasta, half.clone());
        add_adjusted(&store, id, &new, &first).unwrap();
        let id = id.to_string();
        assert_eq!(eaten(&store, &id), 400.0);
        assert_eq!(kcal(&store, &pasta), 1000.0);

        // Twice as much holds twice the adjusted ingredients, whatever cheese has by now.
        change(&store, &cheese, Base::Gram, 1.0);
        log::update(&store, 2, &id, Meal::Lunch, &plain(1.0)).unwrap();
        let sheet = entry(&store, &id);
        assert_eq!(sheet.entry.values().kcal, 800.0);
        let mut later = for_amount(&sheet.ingredients, &sheet.entry.amount);
        assert_eq!(quantities(&later), [200.0, 50.0]);

        // Another 50 g with the old 400 kcal, and an apple with today's 60 kcal.
        later[1].amount.quantity = 100.0;
        let apple = own(&store, "Apple", 60.0, None);
        later.push(ingredient(&store, &apple, plain(100.0)));
        let whole = plain(1.0);
        let second = adjustment(&later, false);
        log::adjust(&store, 3, &id, Meal::Dinner, &whole, &second).unwrap();
        let sheet = entry(&store, &id);
        assert_eq!(sheet.entry.values().kcal, 1060.0);
        assert_eq!(sheet.entry.values().fibre, None);
        assert_eq!(sheet.entry.meal, Meal::Dinner);
        // 1200 kcal of noodles and 2 of cheese, for 2 portions.
        assert_eq!(kcal(&store, &pasta), 601.0);
    }

    fn adjustment(ingredients: &[Ingredient], updates_recipe: bool) -> Adjustment {
        Adjustment {
            ingredients: ingredients.to_vec(),
            updates_recipe,
        }
    }

    /// Opens an entry, changes its ingredients and saves them to the recipe too.
    fn adjust(store: &Store, id: &str, change: impl FnOnce(&mut Vec<Ingredient>)) -> Adjusted {
        let entry = entry(store, id);
        let (meal, amount) = (entry.entry.meal, entry.entry.amount);
        let mut eaten = for_amount(&entry.ingredients, &amount);
        change(&mut eaten);
        log::adjust(store, 3, id, meal, &amount, &adjustment(&eaten, true)).unwrap()
    }

    fn in_recipe(store: &Store, recipe: &FoodId) -> Vec<f64> {
        quantities(&super::draft(store, recipe).unwrap().unwrap().ingredients)
    }

    #[test]
    fn an_adjusted_half_portion_changes_the_whole_recipe_alike() {
        let store = store();
        let (pasta, ..) = pasta(&store);
        let half = plain(0.5);
        let portion = food::sheet(&store, &pasta).unwrap().unwrap().ingredients;
        let mut eaten = for_amount(&portion, &half);
        eaten[1].amount.quantity = 25.0;
        let apple = own(&store, "Apple", 60.0, None);
        eaten.push(ingredient(&store, &apple, plain(10.0)));
        let (id, new) = (Uuid::now_v7(), new(&pasta, half));
        let done = add_adjusted(&store, id, &new, &adjustment(&eaten, true));
        assert_eq!(done.unwrap(), Adjusted::Done);
        // Half the cheese, and 20 g apple for each of the 2 portions.
        assert_eq!(in_recipe(&store, &pasta), [400.0, 100.0, 40.0]);
    }

    #[test]
    fn a_portion_resized_while_adjusting_is_no_change_to_the_recipe() {
        let store = store();
        let egg = own(&store, "Egg", 150.0, None);
        let apple = own(&store, "Apple", 60.0, None);
        save_portion(&store, &egg, "medium", 50.0);
        let snack = vec![
            ingredient(&store, &egg, of(2.0, "medium", 50.0)),
            ingredient(&store, &apple, plain(100.0)),
        ];
        let snack = save(&store, &draft(snack, 1.0, None));
        let mut eaten_now = food::sheet(&store, &snack).unwrap().unwrap().ingredients;
        save_portion(&store, &egg, "medium", 100.0);
        eaten_now[1].amount.quantity = 50.0;
        let (id, new) = (Uuid::now_v7(), new(&snack, plain(1.0)));
        add_adjusted(&store, id, &new, &adjustment(&eaten_now, true)).unwrap();
        assert_eq!(in_recipe(&store, &snack), [2.0, 50.0]);
        // 200 g egg and 50 g apple.
        assert_eq!(eaten(&store, &id.to_string()), 330.0);
    }

    #[test]
    fn an_old_entry_changes_only_the_same_foods_of_the_recipe() {
        let store = store();
        let (pasta, noodles, cheese) = pasta(&store);
        let id = log(&store, &pasta, plain(1.0));
        let [onion, salt] = ["Onion", "Salt"].map(|name| own(&store, name, 40.0, None));

        // Since then: 4 portions, more cheese, and an onion.
        let mut changed = super::draft(&store, &pasta).unwrap().unwrap();
        changed.portions = 4.0;
        changed.ingredients[1].amount = plain(300.0);
        let new = ingredient(&store, &onion, plain(80.0));
        changed.ingredients.push(new.clone());
        update(&store, 2, &pasta, &changed).unwrap();

        // The entry holds 200 g noodles and 100 g cheese. Half the cheese there, half here.
        adjust(&store, &id, |eaten| eaten[1].amount = plain(50.0));
        assert_eq!(in_recipe(&store, &pasta), [400.0, 150.0, 80.0]);
        // Salt is added for 4 portions. The onion is there already.
        let pinch = ingredient(&store, &salt, plain(2.0));
        adjust(&store, &id, |eaten| eaten.extend([pinch, new]));
        assert_eq!(in_recipe(&store, &pasta), [400.0, 150.0, 80.0, 8.0]);
        adjust(&store, &id, |eaten| drop(eaten.remove(0)));
        assert_eq!(in_recipe(&store, &pasta), [150.0, 80.0, 8.0]);

        // The recipe no longer has the cheese that changes.
        let mut changed = super::draft(&store, &pasta).unwrap().unwrap();
        changed.ingredients.remove(0);
        update(&store, 4, &pasta, &changed).unwrap();
        adjust(&store, &id, |eaten| eaten[0].amount = plain(500.0));
        assert_eq!(in_recipe(&store, &pasta), [80.0, 8.0]);
        let left = entry(&store, &id).ingredients;
        assert!(left.iter().any(|i| i.food.id == cheese));
        assert!(!left.iter().any(|i| i.food.id == noodles));
    }

    #[test]
    fn a_change_is_measured_from_what_the_recipe_gave_until_the_recipe_gets_it() {
        let store = store();
        let (pasta, _, cheese) = pasta(&store);
        let apple = own(&store, "Apple", 60.0, None);
        let id = log(&store, &pasta, plain(1.0));
        // Changes the entry only, then its amount: the lists after it are for that.
        let alone = |amount: f64, change: &dyn Fn(&mut Vec<Ingredient>)| {
            let entry = entry(&store, &id);
            let mut eaten = for_amount(&entry.ingredients, &entry.entry.amount);
            change(&mut eaten);
            let (meal, was) = (Meal::Lunch, entry.entry.amount);
            log::adjust(&store, 2, &id, meal, &was, &adjustment(&eaten, false)).unwrap();
            log::update(&store, 2, &id, meal, &plain(amount)).unwrap();
        };

        // 100 g cheese to 50 g, twice as much eaten, and back to 200 g for 2 portions.
        alone(2.0, &|eaten| eaten[1].amount = plain(50.0));
        adjust(&store, &id, |eaten| eaten[1].amount = plain(200.0));
        assert_eq!(in_recipe(&store, &pasta), [400.0, 200.0]);

        // Half the cheese and an apple, saved to the recipe later without another change.
        let fruit = ingredient(&store, &apple, plain(20.0));
        alone(1.0, &|eaten| {
            eaten[1].amount = plain(100.0);
            eaten.push(fruit.clone());
        });
        assert_eq!(in_recipe(&store, &pasta), [400.0, 200.0]);
        adjust(&store, &id, |_| ());
        assert_eq!(in_recipe(&store, &pasta), [400.0, 100.0, 20.0]);
        // And only once.
        adjust(&store, &id, |_| ());
        assert_eq!(in_recipe(&store, &pasta), [400.0, 100.0, 20.0]);

        // Cheese taken out and put back, the apple only taken out.
        alone(1.0, &|eaten| eaten.truncate(1));
        let back = ingredient(&store, &cheese, plain(50.0));
        adjust(&store, &id, |eaten| eaten.push(back));
        assert_eq!(in_recipe(&store, &pasta), [400.0, 100.0]);
    }

    #[test]
    fn a_change_the_recipe_cannot_take_is_still_measured_later() {
        let store = store();
        let (pasta, noodles, _) = pasta(&store);
        // 10 of the 500 g of a portion hold 4 g noodles. 150 g would be 15 kg in the recipe.
        let id = log(&store, &pasta, of(10.0, GRAM, 0.002));
        let much = adjust(&store, &id, |eaten| eaten[0].amount = plain(150.0));
        assert_eq!(much, Adjusted::RecipeKept);
        assert_eq!(in_recipe(&store, &pasta), [400.0, 200.0]);
        let entry = entry(&store, &id);
        let eaten = for_amount(&entry.ingredients, &entry.entry.amount);
        assert!((eaten[0].amount.quantity - 150.0).abs() < 1e-9);
        assert_eq!(eaten[0].food.id, noodles);

        let less = adjust(&store, &id, |eaten| eaten[0].amount = plain(8.0));
        assert_eq!(less, Adjusted::Done);
        assert_eq!(in_recipe(&store, &pasta), [800.0, 200.0]);
    }

    #[test]
    fn a_change_counts_all_of_a_food_whatever_its_unit() {
        let store = store();
        let cheese = own(&store, "Cheese", 400.0, None);
        save_portion(&store, &cheese, "slice", 20.0);
        let twice = [plain(60.0), of(2.0, "slice", 20.0)];
        let twice = twice.map(|amount| ingredient(&store, &cheese, amount));
        let recipe = save(&store, &draft(twice.to_vec(), 1.0, None));
        let id = log(&store, &recipe, plain(1.0));

        // As much as before, then half of it.
        let slices = |quantity| vec![ingredient(&store, &cheese, of(quantity, "slice", 20.0))];
        adjust(&store, &id, |eaten| *eaten = slices(5.0));
        assert_eq!(in_recipe(&store, &recipe), [60.0, 2.0]);
        adjust(&store, &id, |eaten| *eaten = slices(2.5));
        assert_eq!(in_recipe(&store, &recipe), [30.0, 1.0]);

        // By the portion now, it takes the place of the old one.
        change(&store, &cheese, Base::Portion, 80.0);
        let new = vec![ingredient(&store, &cheese, plain(3.0))];
        adjust(&store, &id, |eaten| *eaten = new);
        assert_eq!(in_recipe(&store, &recipe), [3.0]);
        assert_eq!(kcal(&store, &recipe), 240.0);
    }

    #[test]
    fn a_recipe_does_not_lose_its_last_ingredient_and_a_deleted_one_stays_gone() {
        let store = store();
        let (pasta, ..) = pasta(&store);
        let id = log(&store, &pasta, plain(1.0));
        let mut changed = super::draft(&store, &pasta).unwrap().unwrap();
        changed.ingredients.remove(0);
        update(&store, 2, &pasta, &changed).unwrap();
        let kept = adjust(&store, &id, |eaten| drop(eaten.remove(1)));
        assert_eq!(kept, Adjusted::RecipeKept);
        assert_eq!(in_recipe(&store, &pasta), [200.0]);
        assert_eq!(eaten(&store, &id), 600.0);

        // Then the entry is not changed either.
        delete(&store, 4, &pasta).unwrap();
        let same = adjustment(&entry(&store, &id).ingredients, true);
        let refused = log::adjust(&store, 5, &id, Meal::Snacks, &plain(3.0), &same);
        assert!(matches!(
            refused,
            Err(RecipeError::Food(FoodError::UnknownFood))
        ));
        let entry = entry(&store, &id).entry;
        assert_eq!((entry.meal, entry.amount), (Meal::Lunch, plain(1.0)));
    }

    #[test]
    fn the_limit_is_for_what_was_eaten() {
        let store = store();
        let (pasta, noodles, _) = pasta(&store);
        // 10 of the 500 g of a portion.
        let new = new(&pasta, of(10.0, GRAM, 0.002));
        let add = |quantity| {
            let much = vec![ingredient(&store, &noodles, plain(quantity))];
            let id = Uuid::now_v7();
            add_adjusted(&store, id, &new, &adjustment(&much, false))
        };
        assert_eq!(add(250.0).unwrap(), Adjusted::Done);
        let kcal = log::summary(&store, TODAY).unwrap().unwrap().kcal;
        assert!((kcal - 750.0).abs() < 1e-9);
        assert!(matches!(
            add(10_001.0),
            Err(RecipeError::Food(FoodError::AmountOutOfRange))
        ));
    }

    #[test]
    fn a_meal_becomes_a_recipe_with_what_was_eaten() {
        let store = store();
        let (pasta, noodles, cheese) = pasta(&store);
        save_portion(&store, &cheese, "slice", 20.0);
        log(&store, &noodles, plain(50.0));
        // 250 of the 1000 g hold 100 g noodles and 50 g cheese.
        log(&store, &pasta, of(250.0, GRAM, 0.002));
        log(&store, &cheese, of(2.0, "slice", 20.0));
        let dinner = New {
            meal: Meal::Dinner,
            ..new(&cheese, plain(999.0))
        };
        log::add(&store, Uuid::now_v7(), 1, TODAY, &dinner).unwrap();

        let mut meal = from_meal(&store, TODAY, Meal::Lunch).unwrap();
        assert_eq!(quantities(&meal.ingredients), [50.0, 100.0, 50.0, 2.0]);
        // 450 kcal of noodles and 360 of cheese.
        assert_eq!((meal.portions, meal.totals().kcal), (1.0, 810.0));
        let nameless = create(&store, Uuid::now_v7(), 1, &meal);
        assert!(matches!(
            nameless,
            Err(RecipeError::Food(FoodError::NameMissing))
        ));
        meal.name = "Lunch".to_owned();
        assert_eq!(kcal(&store, &save(&store, &meal)), 810.0);
    }

    #[test]
    fn a_recipe_holds_a_food_and_no_recipe() {
        let store = store();
        let (pasta, noodles, _) = pasta(&store);
        let none = create(&store, Uuid::now_v7(), 1, &draft(vec![], 1.0, None));
        assert!(matches!(none, Err(RecipeError::NoIngredients)));

        let inside = vec![ingredient(&store, &pasta, plain(1.0))];
        let nested = create(&store, Uuid::now_v7(), 1, &draft(inside.clone(), 1.0, None));
        assert!(matches!(nested, Err(RecipeError::RecipeInside)));
        let adjustment = adjustment(&inside, false);
        let new = new(&pasta, plain(1.0));
        let nested = add_adjusted(&store, Uuid::now_v7(), &new, &adjustment);
        assert!(matches!(nested, Err(RecipeError::RecipeInside)));

        let noodles = vec![ingredient(&store, &noodles, plain(1.0))];
        for (portions, weight) in [(0.0, None), (f64::NAN, None), (1.0, Some(0.0))] {
            let draft = draft(noodles.clone(), portions, weight);
            let refused = create(&store, Uuid::now_v7(), 1, &draft);
            assert!(matches!(
                refused,
                Err(RecipeError::Food(FoodError::AmountOutOfRange))
            ));
        }
    }

    #[test]
    fn recipes_are_found_like_foods_but_not_as_ingredients() {
        let store = store();
        let (pasta, noodles, _) = pasta(&store);
        let ids = |found: Vec<Found>| -> Vec<FoodId> {
            found.into_iter().map(|found| found.food.id).collect()
        };
        let search = |text| ids(search::search(&store, text).unwrap());
        assert!(search("pasta").contains(&pasta));
        log(&store, &noodles, plain(50.0));
        log(&store, &pasta, plain(1.5));
        assert_eq!(search("pasta")[0], pasta);
        assert_eq!(search(""), [pasta.clone(), noodles.clone()]);
        for text in ["", "pasta"] {
            let found = ids(search::search_ingredients(&store, text).unwrap());
            assert!(!found.contains(&pasta), "{text}");
        }
        // Own foods and recipes together, by name.
        let mine = |text| search::search_mine(&store, text).unwrap();
        let by_name = mine("");
        assert_eq!(by_name.last().unwrap().food.id, pasta);
        assert_eq!(by_name.last().unwrap().last, Some(plain(1.5)));
        assert!(by_name.iter().any(|found| found.food.id == noodles));
        assert_eq!(ids(mine("pas")), std::slice::from_ref(&pasta));

        delete(&store, 2, &pasta).unwrap();
        assert_eq!(search(""), [noodles]);
        assert!(!search("pasta").contains(&pasta));
        assert!(mine("pasta").is_empty());
    }
}
