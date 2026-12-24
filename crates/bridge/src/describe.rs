//! Meals from a photo or a text: the list that Claude makes of one, and logging it.

use hugin_nutrition::food::{self, FoodId};
use hugin_nutrition::{describe, log, recipe};
use jiff::civil::Date;
use uuid::Uuid;

use crate::claude::ClaudeModel;
use crate::food::{FoodSheet, Meal};
use crate::recipe::{Ingredient, into_all};
use crate::{BridgeError, Hugin, now};

/// What Claude made of a meal. Nothing of it is logged yet.
#[derive(uniffi::Record)]
pub struct DescribedMeal {
    pub foods: Vec<DescribedFood>,
    /// About, in dollars.
    pub cost: f64,
}

#[derive(uniffi::Record)]
pub struct DescribedFood {
    /// What to log: the food that matches, else the estimate.
    pub ingredient: Ingredient,
    /// What Claude called it, with its own values.
    pub estimate: Ingredient,
    /// Whether the kcal and the macros of the estimate clearly contradict each other.
    pub is_doubtful: bool,
}

/// The food as Claude estimated it, in the amount of `old`, which is there now.
#[uniffi::export]
pub fn estimate_again(old: Ingredient, estimate: Ingredient) -> Ingredient {
    describe::estimate_again(&old.into(), estimate.into()).into()
}

#[uniffi::export]
impl Hugin {
    /// Has Claude list the foods in a text, a photo (an upright JPEG without metadata) or both.
    /// Writes only what it cost.
    pub fn describe_meal(
        &self,
        key: String,
        model: ClaudeModel,
        text: String,
        photo: Option<Vec<u8>>,
        today: Date,
    ) -> Result<DescribedMeal, BridgeError> {
        let (items, cost) = self.ask_claude(&key, model, today, |client| {
            describe::read(&self.store, client, &text, photo.as_deref(), Uuid::now_v7)
        })?;
        Ok(DescribedMeal {
            foods: into_all(items),
            cost,
        })
    }

    /// Like `food_sheet`, for a food that takes the place of `old`: with the same amount, if it can
    /// be weighed.
    pub fn swap_sheet(
        &self,
        old: Ingredient,
        id: FoodId,
    ) -> Result<Option<FoodSheet>, BridgeError> {
        let store = self.store();
        let Some(mut sheet) = food::sheet(&store, &id)? else {
            return Ok(None);
        };
        sheet.amount = describe::swap(&store, &old.into(), &id)?.amount;
        Ok(Some(sheet.into()))
    }

    /// Logs all foods or none. Returns the ids of the entries, by which `delete_food_entries`
    /// undoes it.
    pub fn log_meal(
        &self,
        day: Date,
        meal: Meal,
        foods: Vec<Ingredient>,
        today: Date,
    ) -> Result<Vec<String>, BridgeError> {
        let (store, foods) = (self.store(), into_all(foods));
        let meal = meal.into();
        Ok(log::add_all(
            &store,
            Uuid::now_v7,
            now(),
            today,
            day,
            meal,
            &foods,
        )?)
    }

    pub fn delete_food_entries(&self, ids: Vec<String>) -> Result<(), BridgeError> {
        Ok(log::delete_all(&self.store(), now(), &ids)?)
    }
}

impl From<describe::Item> for DescribedFood {
    fn from(item: describe::Item) -> Self {
        let estimate = recipe::Ingredient {
            food: item.estimate,
            amount: item.ingredient.amount.clone(),
        };
        Self {
            ingredient: item.ingredient.into(),
            estimate: estimate.into(),
            is_doubtful: item.is_doubtful,
        }
    }
}
