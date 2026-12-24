//! The plate: collecting foods and logging them together.

use hugin_nutrition::food::FoodId;
use hugin_nutrition::{plan, plate};
use jiff::civil::Date;
use uuid::Uuid;

use crate::food::{Food, FoodAmount, FoodEntry, FoodPortion, FoodTotals, Meal};
use crate::recipe::{Adjusted, Adjustment, Ingredient, into_all};
use crate::target::DayTarget;
use crate::{BridgeError, Hugin, now};

/// What Add food shows of the plate.
#[derive(uniffi::Record)]
pub struct PlateBar {
    /// Of the entries.
    pub count: u32,
    pub kcal: f64,
    /// Each food once.
    pub foods: Vec<FoodOnPlate>,
}

#[derive(uniffi::Record)]
pub struct FoodOnPlate {
    pub food: FoodId,
    /// How many entries it has.
    pub count: u32,
}

/// The opened plate.
#[derive(uniffi::Record)]
pub struct Plate {
    pub entries: Vec<FoodEntry>,
    pub totals: FoodTotals,
    /// That of the day it would be logged to, as if it were. None without a goal.
    pub target: Option<DayTarget>,
}

/// What the sheet of an entry on the plate opens with.
#[derive(uniffi::Record)]
pub struct PlateEntrySheet {
    /// As it was put there.
    pub food: Food,
    pub amount: FoodAmount,
    pub portions: Vec<FoodPortion>,
}

/// An adjusted recipe is on the plate.
#[derive(uniffi::Record)]
pub struct AdjustedOnPlate {
    pub entry_id: String,
    pub adjusted: Adjusted,
}

#[uniffi::export]
impl Hugin {
    /// None while the plate is empty.
    pub fn plate_bar(&self) -> Result<Option<PlateBar>, BridgeError> {
        let plate = plate::read(&self.store())?;
        let foods = plate.foods().into_iter();
        let foods = foods.map(|(food, count)| FoodOnPlate { food, count });
        Ok((!plate.entries.is_empty()).then(|| PlateBar {
            count: plate.entries.len() as u32,
            kcal: plate.totals.kcal,
            foods: foods.collect(),
        }))
    }

    /// For logging it to `day`.
    pub fn plate(&self, day: Date, today: Date) -> Result<Plate, BridgeError> {
        let store = self.adapted(today)?;
        let plate = plate::read(&store)?;
        Ok(Plate {
            target: plan::day_after(&store, day, &plate.totals)?.map(Into::into),
            entries: into_all(plate.entries),
            totals: plate.totals.into(),
        })
    }

    /// None once the entry is gone.
    pub fn plate_entry_sheet(&self, id: String) -> Result<Option<PlateEntrySheet>, BridgeError> {
        let sheet = plate::sheet(&self.store(), &id)?;
        Ok(sheet.map(|sheet| PlateEntrySheet {
            food: sheet.entry.food.into(),
            amount: sheet.entry.amount.into(),
            portions: into_all(sheet.portions),
        }))
    }

    /// Returns the id of the entry, by which `take_off_plate` undoes it.
    pub fn add_to_plate(&self, food: FoodId, amount: FoodAmount) -> Result<String, BridgeError> {
        let id = Uuid::now_v7();
        plate::add(&self.store(), id, now(), &food, &amount.into())?;
        Ok(id.to_string())
    }

    /// Like `add_to_plate`, for all of these foods or none.
    pub fn add_meal_to_plate(&self, foods: Vec<Ingredient>) -> Result<Vec<String>, BridgeError> {
        let (store, foods) = (self.store(), into_all(foods));
        Ok(plate::add_all(&store, Uuid::now_v7, now(), &foods)?)
    }

    /// Puts what the meal was the day before `day` on the plate too, and returns the entries.
    pub fn repeat_meal(&self, day: Date, meal: Meal) -> Result<Vec<String>, BridgeError> {
        let store = self.store();
        Ok(plate::repeat(
            &store,
            Uuid::now_v7,
            now(),
            day,
            meal.into(),
        )?)
    }

    /// Like `add_to_plate`, with other ingredients than the recipe has.
    pub fn add_adjusted_to_plate(
        &self,
        recipe: FoodId,
        amount: FoodAmount,
        adjustment: Adjustment,
    ) -> Result<AdjustedOnPlate, BridgeError> {
        let (id, amount) = (Uuid::now_v7(), amount.into());
        let adjustment = adjustment.into();
        let adjusted =
            plate::add_adjusted(&self.store(), id, now(), &recipe, &amount, &adjustment)?;
        Ok(AdjustedOnPlate {
            entry_id: id.to_string(),
            adjusted: adjusted.into(),
        })
    }

    pub fn update_plate_entry(&self, id: String, amount: FoodAmount) -> Result<(), BridgeError> {
        Ok(plate::update(&self.store(), now(), &id, &amount.into())?)
    }

    pub fn take_off_plate(&self, ids: Vec<String>) -> Result<(), BridgeError> {
        Ok(plate::remove(&self.store(), now(), &ids)?)
    }

    /// Undoes `take_off_plate` for one entry.
    pub fn put_back_on_plate(&self, id: String) -> Result<(), BridgeError> {
        Ok(plate::put_back(&self.store(), now(), &id)?)
    }

    pub fn clear_plate(&self) -> Result<(), BridgeError> {
        Ok(plate::clear(&self.store(), now())?)
    }

    /// Logs everything on the plate and returns the ids of the entries, by which `undo_plate_log`
    /// undoes it. They are none for an empty plate.
    pub fn log_plate(
        &self,
        day: Date,
        meal: Meal,
        today: Date,
    ) -> Result<Vec<String>, BridgeError> {
        let store = self.store();
        Ok(plate::log(
            &store,
            Uuid::now_v7,
            now(),
            today,
            day,
            meal.into(),
        )?)
    }

    pub fn undo_plate_log(&self, ids: Vec<String>) -> Result<(), BridgeError> {
        Ok(plate::undo_log(&self.store(), Uuid::now_v7, now(), &ids)?)
    }
}

impl From<plate::Entry> for FoodEntry {
    fn from(entry: plate::Entry) -> Self {
        let kcal = entry.values().kcal;
        Self::new(entry.id, entry.food, entry.amount, kcal)
    }
}
