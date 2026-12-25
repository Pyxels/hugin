//! The plate: collecting foods and logging them together.

use hugin_nutrition::food::FoodId;
use hugin_nutrition::plate;
use jiff::civil::Date;
use uuid::Uuid;

use crate::food::{Food, FoodAmount, FoodEntry, FoodPortion, Meal};
use crate::recipe::into_all;
use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct FoodOnPlate {
    pub food: FoodId,
    /// How many entries it has.
    pub count: u32,
}

/// What the sheet of an entry on the plate opens with.
#[derive(uniffi::Record)]
pub struct PlateEntrySheet {
    /// As it was put there.
    pub food: Food,
    pub amount: FoodAmount,
    pub portions: Vec<FoodPortion>,
}

#[uniffi::export]
impl Hugin {
    /// None once the entry is gone.
    pub fn plate_entry_sheet(&self, id: String) -> Result<Option<PlateEntrySheet>, BridgeError> {
        let sheet = plate::sheet(&self.store(), &id)?;
        Ok(sheet.map(|sheet| PlateEntrySheet {
            food: sheet.entry.food.into(),
            amount: sheet.entry.amount.into(),
            portions: into_all(sheet.portions),
        }))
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
