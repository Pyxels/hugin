//! Meals from a photo or a text: the list that Claude makes of one.

use hugin_nutrition::food::{self, FoodId};
use hugin_nutrition::{describe, recipe, typed};
use jiff::civil::Date;
use uuid::Uuid;

use crate::claude::ClaudeAgreed;
use crate::food::{FoodSheet, FoundFood};
use crate::recipe::{Ingredient, into_all};
use crate::{BridgeError, Hugin};

/// What Claude made of a meal. Nothing of it is on the plate yet.
#[derive(uniffi::Record)]
pub struct DescribedMeal {
    pub foods: Vec<DescribedFood>,
    /// About, in dollars.
    pub cost: f64,
}

#[derive(uniffi::Record)]
pub struct DescribedFood {
    /// What to eat: the food that matches, else the estimate.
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
        agreed: ClaudeAgreed,
        text: String,
        photo: Option<Vec<u8>>,
        today: Date,
    ) -> Result<DescribedMeal, BridgeError> {
        let (items, cost) = self.ask_claude(&key, agreed, today, |client| {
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

    /// Like `search_foods`, for a food that takes the place of `old`. Each has the amount of `old` as
    /// `typed`, or the one in the text.
    pub fn search_swap(
        &self,
        old: Ingredient,
        text: String,
    ) -> Result<Vec<FoundFood>, BridgeError> {
        Ok(into_all(typed::search_for(
            &self.store(),
            &old.into(),
            &text,
        )?))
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
