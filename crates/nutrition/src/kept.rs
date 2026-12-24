//! Foods in an amount with the values they had at the time, whatever becomes of the foods. The log
//! and the plate keep them alike, each in tables of its own, so that nothing that reads the log
//! finds what is only on the plate.

use hugin_store::Store;
use rusqlite::{Connection, OptionalExtension};

use crate::food::{self, Amount, Food, FoodError, FoodId, GRAM, Portion};
use crate::log::{Adjusted, Adjustment, Totals};
use crate::recipe::{self, Ingredient, RecipeError};

/// The tables of one of the two.
pub(crate) struct Kept {
    pub entry: &'static str,
    /// Of one portion of a recipe.
    pub ingredient: &'static str,
    /// Of one portion before it was adjusted.
    pub original: &'static str,
}

pub(crate) const LOG: Kept = Kept {
    entry: "food_entry",
    ingredient: "entry_ingredient",
    original: "entry_original",
};

pub(crate) const PLATE: Kept = Kept {
    entry: "plate_entry",
    ingredient: "plate_ingredient",
    original: "plate_original",
};

/// The columns that an entry has both in the log and on the plate, except its own id and dates.
pub(crate) const VALUES: &str = "food, name, base, kcal, protein, carbs, fat, fibre, sugar, salt,
    quantity, portion_name, portion_size, gram";

impl Kept {
    /// What is eaten with an entry: its food, or as much of the ingredients of a recipe.
    pub fn foods(
        &self,
        conn: &Connection,
        id: &str,
        food: &Food,
        amount: &Amount,
    ) -> Result<Vec<Ingredient>, FoodError> {
        if matches!(food.id, FoodId::Recipe(_)) {
            let portion = recipe::ingredients_of(conn, self.ingredient, id)?;
            return Ok(recipe::for_amount(&portion, amount));
        }
        Ok(vec![Ingredient {
            food: food.clone(),
            amount: amount.clone(),
        }])
    }

    /// What the amount of an entry can be changed to: the portion it has, then the others its food
    /// has now.
    pub fn portions(
        &self,
        store: &Store,
        id: &str,
        food: &Food,
        used: Option<&Portion>,
    ) -> Result<Vec<Portion>, FoodError> {
        let mut portions = food::portions(store, food, used)?;
        if matches!(food.id, FoodId::Recipe(_)) {
            // The weight the recipe has now is not that of what was eaten.
            let sql = format!("SELECT gram FROM {} WHERE id = ?1", self.entry);
            let gram: Option<f64> = store.conn().query_row(&sql, [id], |row| row.get(0))?;
            portions.retain(|portion| portion.name != GRAM || Some(portion) == used);
            let gram = gram.map(|size| Portion {
                name: GRAM.to_owned(),
                size,
            });
            portions.extend(gram.filter(|gram| Some(gram) != used));
        }
        Ok(portions)
    }

    /// Gives a saved entry of a recipe other ingredients.
    pub fn adjust(
        &self,
        conn: &Connection,
        now: i64,
        id: &str,
        adjustment: &Adjustment,
    ) -> Result<Adjusted, RecipeError> {
        recipe::check(&adjustment.ingredients)?;
        let table = self.entry;
        let sql = format!("SELECT * FROM {table} WHERE id = ?1 AND deleted_at IS NULL");
        let entry = conn.query_row(&sql, [id], Ingredient::read).optional()?;
        let Ingredient { food, amount } = entry
            .filter(|entry| matches!(entry.food.id, FoodId::Recipe(_)))
            .ok_or(FoodError::UnknownFood)?;
        let before = match recipe::original(conn, self.original, id)? {
            Some(original) => original,
            None => recipe::food_totals(&recipe::ingredients_of(conn, self.ingredient, id)?),
        };
        let after = recipe::for_portion(&adjustment.ingredients, &amount);
        let values = Totals::of(&after).values();
        conn.execute(
            &format!(
                "UPDATE {table} SET kcal = ?1, protein = ?2, carbs = ?3, fat = ?4, fibre = ?5,
                    sugar = ?6, salt = ?7
                 WHERE id = ?8"
            ),
            (
                values.kcal,
                values.protein,
                values.carbs,
                values.fat,
                values.fibre,
                values.sugar,
                values.salt,
                id,
            ),
        )?;
        recipe::replace_ingredients(conn, self.ingredient, id, &after)?;
        let is_repeated = adjustment.updates_recipe
            && recipe::repeat_change(conn, now, &food.id, &before, &after)?;
        let original = if is_repeated { &[] } else { &before[..] };
        recipe::set_original(conn, self.original, id, original)?;
        Ok(if adjustment.updates_recipe && !is_repeated {
            Adjusted::RecipeKept
        } else {
            Adjusted::Done
        })
    }

    /// Gives the entry `new` in the other tables what belongs to the entry `id` in these.
    pub fn copy_ingredients(
        &self,
        conn: &Connection,
        id: &str,
        to: &Self,
        new: &str,
    ) -> Result<(), FoodError> {
        let ingredients = recipe::ingredients_of(conn, self.ingredient, id)?;
        recipe::replace_ingredients(conn, to.ingredient, new, &ingredients)?;
        let original = recipe::original(conn, self.original, id)?;
        recipe::set_original(conn, to.original, new, &original.unwrap_or_default())
    }

    pub fn delete(&self, conn: &Connection, now: i64, id: &str) -> Result<(), FoodError> {
        let table = self.entry;
        conn.execute(
            &format!(
                "UPDATE {table} SET updated_at = ?1, deleted_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL"
            ),
            (now, id),
        )?;
        Ok(())
    }
}
