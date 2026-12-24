//! Recipes: their list and form, and other ingredients for one entry of the log.

use hugin_nutrition::food::{self, FoodId};
use hugin_nutrition::recipe::{self, RecipeError};
use hugin_nutrition::{log, search};
use jiff::civil::Date;
use uuid::Uuid;

use crate::food::{Food, FoodAmount, FoodPortion, FoodTotals, FoundFood, Meal};
use crate::{BridgeError, Hugin, now};

/// An amount of a food in a recipe or in an entry of one. One that the user leaves alone goes back
/// as it came, not rounded as it was shown.
#[derive(uniffi::Record)]
pub struct Ingredient {
    pub food: Food,
    pub amount: FoodAmount,
}

/// A recipe as its form holds it.
#[derive(uniffi::Record)]
pub struct RecipeDraft {
    pub name: String,
    /// For all portions together.
    pub ingredients: Vec<Ingredient>,
    pub portions: f64,
    /// Of the finished dish, in g.
    pub weight: Option<f64>,
}

/// What the ingredients in a form add up to.
#[derive(uniffi::Record)]
pub struct RecipeTotals {
    pub portion: FoodTotals,
    /// None without a weight.
    pub per_100_g: Option<FoodTotals>,
}

/// What the screen that adjusts an entry starts from.
#[derive(uniffi::Record)]
pub struct AdjustStart {
    pub recipe: FoodId,
    pub name: String,
    /// In the amount that is eaten.
    pub ingredients: Vec<Ingredient>,
    /// Whether the recipe is still there to be updated too.
    pub has_recipe: bool,
    /// Of the finished dish, in g, as the recipe has it now.
    pub weight: Option<f64>,
}

/// Other ingredients for an entry.
#[derive(uniffi::Record)]
pub struct Adjustment {
    /// All of them, in the amount that is eaten.
    pub ingredients: Vec<Ingredient>,
    /// Whether the recipe gets the same change.
    pub updates_recipe: bool,
}

/// An adjusted entry was logged.
#[derive(uniffi::Record)]
pub struct AdjustedLog {
    /// By which `delete_food_entry` undoes it.
    pub entry_id: String,
    pub adjusted: Adjusted,
}

#[derive(uniffi::Enum)]
pub enum Adjusted {
    Done,
    /// The entry is saved, but its recipe could not take the change.
    RecipeKept,
}

/// The values of a recipe while its form is filled. The portions have to be more than 0.
#[uniffi::export]
pub fn recipe_totals(draft: RecipeDraft) -> RecipeTotals {
    let draft = recipe::Draft::from(draft);
    RecipeTotals {
        portion: draft.totals().into(),
        per_100_g: draft.totals_per_100_g().map(Into::into),
    }
}

/// What the ingredients of an entry add up to.
#[uniffi::export]
pub fn ingredient_totals(ingredients: Vec<Ingredient>) -> FoodTotals {
    log::Totals::of(&into_all(ingredients)).into()
}

#[uniffi::export]
impl Hugin {
    /// Every recipe by name.
    pub fn recipes(&self) -> Result<Vec<FoundFood>, BridgeError> {
        Ok(into_all(recipe::list(&self.store())?))
    }

    /// Like `search_foods`, but only what a recipe can hold.
    pub fn search_ingredients(&self, text: String) -> Result<Vec<FoundFood>, BridgeError> {
        Ok(into_all(search::search_ingredients(&self.store(), &text)?))
    }

    /// The portions an ingredient can be counted in, the one it has first.
    pub fn ingredient_portions(
        &self,
        ingredient: Ingredient,
    ) -> Result<Vec<FoodPortion>, BridgeError> {
        let recipe::Ingredient { food, amount } = ingredient.into();
        let portions = food::portions(&self.store(), &food, amount.portion.as_ref())?;
        Ok(into_all(portions))
    }

    /// The recipe as it is now, None once it is deleted.
    pub fn recipe_draft(&self, id: FoodId) -> Result<Option<RecipeDraft>, BridgeError> {
        Ok(recipe::draft(&self.store(), &id)?.map(Into::into))
    }

    /// The form of a new recipe with what a meal holds.
    pub fn recipe_from_meal(&self, day: Date, meal: Meal) -> Result<RecipeDraft, BridgeError> {
        Ok(recipe::from_meal(&self.store(), day, meal.into())?.into())
    }

    pub fn create_recipe(&self, draft: RecipeDraft) -> Result<FoodId, BridgeError> {
        let id = Uuid::now_v7();
        Ok(recipe::create(&self.store(), id, now(), &draft.into())?)
    }

    pub fn update_recipe(&self, id: FoodId, draft: RecipeDraft) -> Result<(), BridgeError> {
        Ok(recipe::update(&self.store(), now(), &id, &draft.into())?)
    }

    pub fn delete_recipe(&self, id: FoodId) -> Result<(), BridgeError> {
        Ok(recipe::delete(&self.store(), now(), &id)?)
    }

    /// For an amount of a recipe that is about to be logged. None once the recipe is deleted.
    pub fn adjust_recipe(
        &self,
        id: FoodId,
        amount: FoodAmount,
    ) -> Result<Option<AdjustStart>, BridgeError> {
        let store = self.store();
        let recipe = recipe::draft(&store, &id)?;
        let sheet = food::sheet(&store, &id)?;
        Ok(sheet.map(|sheet| {
            let ingredients = recipe::for_amount(&sheet.ingredients, &amount.into());
            start(sheet.food, ingredients, recipe)
        }))
    }

    /// For an entry of a recipe, whose amount can be another one by now. None once the entry is
    /// deleted.
    pub fn adjust_entry(
        &self,
        entry_id: String,
        amount: FoodAmount,
    ) -> Result<Option<AdjustStart>, BridgeError> {
        let store = self.store();
        let Some(sheet) = log::sheet(&store, &entry_id)? else {
            return Ok(None);
        };
        let recipe = recipe::draft(&store, &sheet.entry.food.id)?;
        let ingredients = recipe::for_amount(&sheet.ingredients, &amount.into());
        Ok(Some(start(sheet.entry.food, ingredients, recipe)))
    }

    /// Like `log_food`, with other ingredients than the recipe has.
    pub fn log_adjusted(
        &self,
        day: Date,
        meal: Meal,
        recipe: FoodId,
        amount: FoodAmount,
        adjustment: Adjustment,
        today: Date,
    ) -> Result<AdjustedLog, BridgeError> {
        let id = Uuid::now_v7();
        let new = log::New {
            day,
            meal: meal.into(),
            food: recipe,
            amount: amount.into(),
        };
        let adjustment = adjustment.into();
        let adjusted = log::add_adjusted(&self.store(), id, now(), today, &new, &adjustment)?;
        Ok(AdjustedLog {
            entry_id: id.to_string(),
            adjusted: adjusted.into(),
        })
    }

    /// Like `update_food_entry`, also with other ingredients.
    pub fn save_adjusted(
        &self,
        entry_id: String,
        meal: Meal,
        amount: FoodAmount,
        adjustment: Adjustment,
    ) -> Result<Adjusted, BridgeError> {
        let (meal, amount, adjustment) = (meal.into(), amount.into(), adjustment.into());
        let store = self.store();
        Ok(log::adjust(&store, now(), &entry_id, meal, &amount, &adjustment)?.into())
    }
}

fn start(
    food: food::Food,
    ingredients: Vec<recipe::Ingredient>,
    recipe: Option<recipe::Draft>,
) -> AdjustStart {
    AdjustStart {
        recipe: food.id,
        name: food.name,
        ingredients: into_all(ingredients),
        has_recipe: recipe.is_some(),
        weight: recipe.and_then(|recipe| recipe.weight),
    }
}

pub(crate) fn into_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(Into::into).collect()
}

impl From<RecipeError> for BridgeError {
    fn from(e: RecipeError) -> Self {
        match e {
            RecipeError::Food(e) => e.into(),
            RecipeError::NoIngredients => Self::RecipeNoIngredients,
            RecipeError::RecipeInside => Self::RecipeInside,
        }
    }
}

impl From<recipe::Ingredient> for Ingredient {
    fn from(ingredient: recipe::Ingredient) -> Self {
        Self {
            food: ingredient.food.into(),
            amount: ingredient.amount.into(),
        }
    }
}

impl From<Ingredient> for recipe::Ingredient {
    fn from(ingredient: Ingredient) -> Self {
        Self {
            food: ingredient.food.into(),
            amount: ingredient.amount.into(),
        }
    }
}

impl From<recipe::Draft> for RecipeDraft {
    fn from(draft: recipe::Draft) -> Self {
        Self {
            name: draft.name,
            ingredients: into_all(draft.ingredients),
            portions: draft.portions,
            weight: draft.weight,
        }
    }
}

impl From<RecipeDraft> for recipe::Draft {
    fn from(draft: RecipeDraft) -> Self {
        Self {
            name: draft.name,
            ingredients: into_all(draft.ingredients),
            portions: draft.portions,
            weight: draft.weight,
        }
    }
}

impl From<Adjustment> for log::Adjustment {
    fn from(adjustment: Adjustment) -> Self {
        Self {
            ingredients: into_all(adjustment.ingredients),
            updates_recipe: adjustment.updates_recipe,
        }
    }
}

impl From<log::Adjusted> for Adjusted {
    fn from(adjusted: log::Adjusted) -> Self {
        match adjusted {
            log::Adjusted::Done => Self::Done,
            log::Adjusted::RecipeKept => Self::RecipeKept,
        }
    }
}
