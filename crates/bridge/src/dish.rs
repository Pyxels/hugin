//! A dish on the plate: foods cooked together for several portions.

use hugin_nutrition::balance::Balance;
use hugin_nutrition::{dish, log, plate};
use jiff::civil::{Date, DateTime};
use uuid::Uuid;

use crate::food::{AmountValues, FoodAmount, FoodEntry, FoodPortion};
use crate::meals::AmountEffect;
use crate::recipe::into_all;
use crate::{BridgeError, Hugin, now};

/// Foods on the plate that were cooked together. It is taken off with all its entries.
#[derive(uniffi::Record)]
pub struct PlateDish {
    pub id: String,
    pub name: String,
    pub portions: u32,
    /// Of the whole pot, in g.
    pub weight: Option<f64>,
    /// In portions, or in g once it has a weight.
    pub eaten: FoodAmount,
    /// What `eaten` can be counted in besides portions, None without a weight.
    pub gram: Option<FoodPortion>,
    /// Of what is eaten.
    pub kcal: f64,
    pub kcal_of_pot: f64,
    /// All that is in the pot.
    pub entries: Vec<FoodEntry>,
}

#[uniffi::export]
impl Hugin {
    /// Makes the single foods on the plate one dish of 1 to 6 portions. Without any it does nothing.
    pub fn cook_dish(&self, portions: u32) -> Result<(), BridgeError> {
        Ok(dish::cook(&self.store(), Uuid::now_v7(), now(), portions)?)
    }

    pub fn set_dish_portions(&self, id: String, portions: u32) -> Result<(), BridgeError> {
        Ok(dish::set_portions(&self.store(), now(), &id, portions)?)
    }

    /// An empty name brings back the one after its foods.
    pub fn rename_dish(&self, id: String, name: String) -> Result<(), BridgeError> {
        Ok(dish::rename(&self.store(), now(), &id, &name)?)
    }

    pub fn weigh_dish(&self, id: String, weight: Option<f64>) -> Result<(), BridgeError> {
        Ok(dish::weigh(&self.store(), now(), &id, weight)?)
    }

    /// No more than there is.
    pub fn eat_dish(&self, id: String, amount: FoodAmount) -> Result<(), BridgeError> {
        Ok(dish::eat(&self.store(), now(), &id, &amount.into())?)
    }

    /// Like `amount_effect`, for how much of a dish is eaten.
    pub fn dish_effect(
        &self,
        id: String,
        amount: FoodAmount,
        today: Date,
        at: DateTime,
    ) -> Result<AmountEffect, BridgeError> {
        let store = self.adapted(today)?;
        let (plate, open) = (plate::read(&store)?, log::place_at(at));
        let day = plate.place.unwrap_or(open).day;
        let balance = Balance::of(&store, day, &plate, open)?;
        let mut dishes = plate.dishes.iter();
        let dish = dishes.find(|dish| dish.id == id);
        let dish = dish.ok_or(BridgeError::UnknownFood)?;
        let values = dish.values_of(&amount.into());
        Ok(AmountEffect {
            day: balance.with(values.kcal - dish.kcal(), 0.0).map(Into::into),
            values: AmountValues {
                shares: values.shares().into(),
                values: values.into(),
            },
        })
    }

    /// "Not a dish"
    pub fn uncook_dish(&self, id: String) -> Result<(), BridgeError> {
        Ok(dish::uncook(&self.store(), now(), &id)?)
    }
}

impl From<dish::Dish> for PlateDish {
    fn from(dish: dish::Dish) -> Self {
        Self {
            kcal: dish.kcal(),
            kcal_of_pot: dish.kcal_of_all(),
            gram: dish.recipe.gram().map(Into::into),
            id: dish.id,
            name: dish.name,
            portions: dish.portions,
            weight: dish.weight,
            eaten: dish.eaten.into(),
            entries: into_all(dish.entries),
        }
    }
}
