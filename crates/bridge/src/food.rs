//! The food log on Today and the Food screen, finding foods for it, and own foods.

use hugin_checkins as checkins;
use hugin_nutrition::code::Code;
use hugin_nutrition::food::{self, FoodError, FoodId};
use hugin_nutrition::{days, log, plan, plate, search, typed};
use hugin_store::Store;
use hugin_training as training;
use jiff::civil::{Date, DateTime};
use uuid::Uuid;

use crate::plan::PlanWorkout;
use crate::plan_adapting::of_body;
use crate::target::{self, DayDoubt, DayMark, DayTarget, TargetProposal};
use crate::training_calories::TrainingDay;
use crate::{BridgeError, Hugin, now};

// A `String` in Kotlin, such as "bls:C133000".
uniffi::custom_type!(FoodId, String, {
    remote,
    lower: |id| id.to_string(),
    try_lift: |id| Ok(id.parse()?),
});

#[derive(uniffi::Enum)]
pub enum Meal {
    Breakfast,
    Lunch,
    Dinner,
    Snacks,
}

/// A day and meal to log to.
#[derive(uniffi::Record)]
pub struct FoodPlace {
    pub day: Date,
    pub meal: Meal,
}

/// What the values of a food are for, and the unit of its amounts.
#[derive(uniffi::Enum)]
pub enum FoodBase {
    /// 100 g.
    Gram,
    /// 100 ml.
    Millilitre,
    /// One portion.
    Portion,
}

/// Energy in kcal, the rest in g. None is unknown.
#[derive(uniffi::Record)]
pub struct FoodValues {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fibre: Option<f64>,
    pub sugar: Option<f64>,
    pub salt: Option<f64>,
}

/// The parts of the bar of protein, carbs and fat. They add up to 1, or are all 0.
#[derive(uniffi::Record)]
pub struct MacroShares {
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
}

#[derive(uniffi::Record)]
pub struct Food {
    pub id: FoodId,
    pub is_own: bool,
    /// Of Open Food Facts.
    pub is_product: bool,
    pub is_recipe: bool,
    /// By Claude, for one meal.
    pub is_estimate: bool,
    pub name: String,
    pub base: FoodBase,
    /// For 100 g, 100 ml or one portion.
    pub values: FoodValues,
}

#[derive(uniffi::Record)]
pub struct FoodPortion {
    pub name: String,
    /// In g, ml or portions, by the base of the food.
    pub size: f64,
}

#[derive(uniffi::Record)]
pub struct FoodAmount {
    /// How many of `portion`, else how many g, ml or portions.
    pub quantity: f64,
    pub portion: Option<FoodPortion>,
}

/// What an amount of a food holds.
#[derive(uniffi::Record)]
pub struct AmountValues {
    pub values: FoodValues,
    pub shares: MacroShares,
}

/// A row in the list of the Add food screen.
#[derive(uniffi::Record)]
pub struct FoundFood {
    pub id: FoodId,
    pub is_own: bool,
    /// Of Open Food Facts.
    pub is_product: bool,
    pub is_recipe: bool,
    /// By Claude, for one meal.
    pub is_estimate: bool,
    pub name: String,
    pub base: FoodBase,
    /// For 100 g, 100 ml or one portion.
    pub kcal: f64,
    pub shares: MacroShares,
    /// What Plus puts on the plate. None if it has to ask for the amount.
    pub last: Option<LastAmount>,
    /// What it puts there instead: the amount in the text, or that of the food to swap.
    pub typed: Option<LastAmount>,
}

#[derive(uniffi::Record)]
pub struct LastAmount {
    pub amount: FoodAmount,
    pub kcal: f64,
    pub protein: f64,
}

/// What the amount sheet of a food opens with.
#[derive(uniffi::Record)]
pub struct FoodSheet {
    pub food: Food,
    pub amount: FoodAmount,
    pub portions: Vec<FoodPortion>,
    /// Whether the kcal and the macros of a product clearly contradict each other.
    pub is_doubtful: bool,
}

/// What the sheet of an entry opens with.
#[derive(uniffi::Record)]
pub struct FoodEntrySheet {
    pub meal: Meal,
    /// As it was logged.
    pub food: Food,
    pub amount: FoodAmount,
    pub portions: Vec<FoodPortion>,
}

/// An own food as its form holds it.
#[derive(uniffi::Record)]
pub struct FoodDraft {
    pub name: String,
    pub base: FoodBase,
    pub values: FoodValues,
}

/// The food of the day on Today.
#[derive(uniffi::Record)]
pub struct FoodCard {
    /// None without entries.
    pub totals: Option<FoodTotals>,
    /// None without a goal.
    pub target: Option<DayTarget>,
    /// None as long as the training of a bad morning asks.
    pub proposal: Option<TargetProposal>,
    /// With the question whether calories should follow training, once nothing else asks and until
    /// it is answered.
    pub training_suggestion: Vec<TrainingDay>,
    /// How many foods are on the plate, not logged yet.
    pub on_plate: u32,
}

#[derive(uniffi::Record)]
pub struct FoodDay {
    pub totals: FoodTotals,
    /// None on days before the first goal.
    pub target: Option<DayTarget>,
    pub has_goal: bool,
    /// What the calories for training are for, if the target has some.
    pub training: Option<PlanWorkout>,
    /// The day to ask about here.
    pub doubt: Option<DayDoubt>,
    pub mark: Option<DayMark>,
    /// How many foods are on the plate, not logged yet, whatever day this is.
    pub on_plate: u32,
    /// All four, also without entries.
    pub meals: Vec<MealLog>,
}

#[derive(uniffi::Record)]
pub struct MealLog {
    pub meal: Meal,
    pub kcal: f64,
    pub shares: MacroShares,
    /// Whether to offer the foods it had the day before, by `repeat_meal`.
    pub can_repeat: bool,
    /// Whether to offer saving it as a recipe.
    pub makes_recipe: bool,
    pub entries: Vec<FoodEntry>,
}

/// A food in a meal or on the plate.
#[derive(uniffi::Record)]
pub struct FoodEntry {
    pub id: String,
    pub food: FoodId,
    pub is_recipe: bool,
    /// By Claude, for one meal.
    pub is_estimate: bool,
    pub name: String,
    pub base: FoodBase,
    pub amount: FoodAmount,
    pub kcal: f64,
}

#[derive(uniffi::Record)]
pub struct FoodTotals {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub shares: MacroShares,
    pub fibre: FoodSum,
    pub sugar: FoodSum,
    pub salt: FoodSum,
}

/// A total of a value that some foods do not have.
#[derive(uniffi::Record)]
pub struct FoodSum {
    /// None when no food has it.
    pub grams: Option<f64>,
    pub is_complete: bool,
}

/// The days and meals to log to at a local time, the one to start with first: only one, except
/// after midnight.
#[uniffi::export]
pub fn food_places(at: DateTime) -> Vec<FoodPlace> {
    let places = log::places(at).into_iter();
    places
        .map(|place| FoodPlace {
            day: place.day,
            meal: place.meal.into(),
        })
        .collect()
}

/// The values of an amount, for a sheet to show while typing.
#[uniffi::export]
pub fn amount_values(food: Food, amount: FoodAmount) -> AmountValues {
    let values = food::Food::from(food).values_of(&amount.into());
    AmountValues {
        shares: values.shares().into(),
        values: values.into(),
    }
}

/// An amount in g, ml or portions.
#[uniffi::export]
pub fn amount_total(amount: FoodAmount) -> f64 {
    food::Amount::from(amount).total()
}

/// Whether an amount can be logged.
#[uniffi::export]
pub fn check_amount(amount: FoodAmount) -> Result<(), BridgeError> {
    Ok(food::Amount::from(amount).check()?)
}

/// Whether `portion` is the gram of a recipe with a weight, not one of the user's.
#[uniffi::export]
pub fn is_gram(food: FoodId, portion: FoodPortion) -> bool {
    food::is_gram(&food, &portion.name)
}

/// What a sheet starts from when another unit is picked: `portion`, or the unit of the food.
#[uniffi::export]
pub fn start_amount(base: FoodBase, portion: Option<FoodPortion>) -> FoodAmount {
    food::Amount::start(base.into(), portion.map(Into::into)).into()
}

/// What the minus or plus beside an amount leads to, None at its ends.
#[uniffi::export]
pub fn step_amount(base: FoodBase, amount: FoodAmount, up: bool) -> Option<FoodAmount> {
    let amount = food::Amount::from(amount);
    amount.step(base.into(), up).map(Into::into)
}

#[uniffi::export]
impl Hugin {
    pub fn food_card(&self, today: Date) -> Result<FoodCard, BridgeError> {
        let store = self.adapted(today)?;
        let (proposal, training_suggestion) = questions(&store, today)?;
        Ok(FoodCard {
            totals: log::summary(&store, today)?.map(Into::into),
            target: plan::day(&store, today)?.map(Into::into),
            proposal,
            training_suggestion,
            on_plate: plate::count(&store)?,
        })
    }

    pub fn food_day(&self, day: Date, today: Date) -> Result<FoodDay, BridgeError> {
        let store = self.adapted(today)?;
        let log = log::day(&store, day)?;
        let target = plan::day(&store, day)?;
        let training = match &target {
            Some(target) if target.target.training != 0 => training::longest_on(&store, day)?,
            _ => None,
        };
        Ok(FoodDay {
            totals: log.totals.into(),
            target: target.map(Into::into),
            training: training.map(Into::into),
            has_goal: plan::has_goal(&store, today)?,
            doubt: days::question(&store, today, day)?.map(Into::into),
            mark: days::marked(&store, day)?.map(Into::into),
            on_plate: plate::count(&store)?,
            meals: log.meals.into_iter().map(Into::into).collect(),
        })
    }

    /// The foods that match `text`, the best first; without a text, the ones logged last.
    pub fn search_foods(&self, text: String) -> Result<Vec<FoundFood>, BridgeError> {
        let found = search::search(&self.store(), &text)?;
        Ok(found.into_iter().map(Into::into).collect())
    }

    /// The food as it is now, None once it is deleted. The form that changes it starts from it too.
    pub fn food_sheet(&self, id: FoodId) -> Result<Option<FoodSheet>, BridgeError> {
        let sheet = food::sheet(&self.store(), &id)?;
        Ok(sheet.map(Into::into))
    }

    /// None once the entry is deleted.
    pub fn food_entry_sheet(&self, id: String) -> Result<Option<FoodEntrySheet>, BridgeError> {
        let sheet = log::sheet(&self.store(), &id)?;
        Ok(sheet.map(|sheet| FoodEntrySheet {
            meal: sheet.entry.meal.into(),
            food: sheet.entry.food.into(),
            amount: sheet.entry.amount.into(),
            portions: sheet.portions.into_iter().map(Into::into).collect(),
        }))
    }

    pub fn update_food_entry(
        &self,
        id: String,
        meal: Meal,
        amount: FoodAmount,
    ) -> Result<(), BridgeError> {
        let amount = amount.into();
        Ok(log::update(
            &self.store(),
            now(),
            &id,
            meal.into(),
            &amount,
        )?)
    }

    pub fn delete_food_entry(&self, id: String) -> Result<(), BridgeError> {
        Ok(log::delete(&self.store(), now(), &id)?)
    }

    /// The next scan finds the food by its `code`, if it has one.
    pub fn create_food(&self, draft: FoodDraft, code: Option<Code>) -> Result<FoodId, BridgeError> {
        let (store, id, now) = (self.store(), Uuid::now_v7(), now());
        let draft = draft.into();
        Ok(match code {
            Some(code) => food::create_with_code(&store, id, now, &code, &draft)?,
            None => food::create(&store, id, now, &draft)?,
        })
    }

    pub fn update_food(&self, id: FoodId, draft: FoodDraft) -> Result<(), BridgeError> {
        Ok(food::update(&self.store(), now(), &id, &draft.into())?)
    }

    pub fn delete_food(&self, id: FoodId) -> Result<(), BridgeError> {
        Ok(food::delete(&self.store(), now(), &id)?)
    }

    /// Adds a portion, or gives the one with this name another size. Returns it as saved.
    pub fn save_portion(
        &self,
        food: FoodId,
        portion: FoodPortion,
    ) -> Result<FoodPortion, BridgeError> {
        let portion = portion.into();
        Ok(food::save_portion(&self.store(), Uuid::now_v7(), now(), &food, &portion)?.into())
    }

    pub fn delete_portion(&self, food: FoodId, name: String) -> Result<(), BridgeError> {
        Ok(food::delete_portion(&self.store(), now(), &food, &name)?)
    }
}

/// What Today asks about calories: nothing as long as the training of a bad morning asks.
pub(crate) fn questions(
    store: &Store,
    today: Date,
) -> Result<(Option<TargetProposal>, Vec<TrainingDay>), BridgeError> {
    let morning = of_body(checkins::condition(store, today)?);
    if training::asks_today(store, today, morning)? {
        return Ok((None, Vec::new()));
    }
    target::questions(store, today)
}

impl From<FoodError> for BridgeError {
    fn from(e: FoodError) -> Self {
        match e {
            FoodError::Sqlite(e) => Self::Store(e.to_string()),
            FoodError::UnknownFood => Self::UnknownFood,
            FoodError::NameMissing => Self::FoodNameMissing,
            FoodError::NameTaken => Self::PortionNameTaken,
            FoodError::ValueOutOfRange { kcal, grams } => Self::FoodValueOutOfRange { kcal, grams },
            FoodError::AmountOutOfRange => Self::AmountOutOfRange,
            FoodError::FutureDay => Self::FutureDay,
        }
    }
}

same_variants!(log::Meal => Meal: Breakfast Lunch Dinner Snacks);
same_variants!(Meal => log::Meal: Breakfast Lunch Dinner Snacks);
same_variants!(food::Base => FoodBase: Gram Millilitre Portion);
same_variants!(FoodBase => food::Base: Gram Millilitre Portion);

impl From<food::Values> for FoodValues {
    fn from(values: food::Values) -> Self {
        Self {
            kcal: values.kcal,
            protein: values.protein,
            carbs: values.carbs,
            fat: values.fat,
            fibre: values.fibre,
            sugar: values.sugar,
            salt: values.salt,
        }
    }
}

impl From<FoodValues> for food::Values {
    fn from(values: FoodValues) -> Self {
        Self {
            kcal: values.kcal,
            protein: values.protein,
            carbs: values.carbs,
            fat: values.fat,
            fibre: values.fibre,
            sugar: values.sugar,
            salt: values.salt,
        }
    }
}

impl From<[f64; 3]> for MacroShares {
    fn from([protein, carbs, fat]: [f64; 3]) -> Self {
        Self {
            protein,
            carbs,
            fat,
        }
    }
}

impl From<food::Food> for Food {
    fn from(food: food::Food) -> Self {
        Self {
            is_own: matches!(food.id, FoodId::Own(_)),
            is_product: matches!(food.id, FoodId::Off(_)),
            is_recipe: matches!(food.id, FoodId::Recipe(_)),
            is_estimate: matches!(food.id, FoodId::Estimate(_)),
            id: food.id,
            name: food.name,
            base: food.base.into(),
            values: food.values.into(),
        }
    }
}

impl From<Food> for food::Food {
    fn from(food: Food) -> Self {
        Self {
            id: food.id,
            name: food.name,
            base: food.base.into(),
            values: food.values.into(),
        }
    }
}

impl From<food::Portion> for FoodPortion {
    fn from(portion: food::Portion) -> Self {
        Self {
            name: portion.name,
            size: portion.size,
        }
    }
}

impl From<FoodPortion> for food::Portion {
    fn from(portion: FoodPortion) -> Self {
        Self {
            name: portion.name,
            size: portion.size,
        }
    }
}

impl From<food::Amount> for FoodAmount {
    fn from(amount: food::Amount) -> Self {
        Self {
            quantity: amount.quantity,
            portion: amount.portion.map(Into::into),
        }
    }
}

impl From<FoodAmount> for food::Amount {
    fn from(amount: FoodAmount) -> Self {
        Self {
            quantity: amount.quantity,
            portion: amount.portion.map(Into::into),
        }
    }
}

impl From<FoodDraft> for food::Draft {
    fn from(draft: FoodDraft) -> Self {
        Self {
            name: draft.name,
            base: draft.base.into(),
            values: draft.values.into(),
        }
    }
}

impl From<food::Sheet> for FoodSheet {
    fn from(sheet: food::Sheet) -> Self {
        Self {
            is_doubtful: sheet.is_doubtful,
            food: sheet.food.into(),
            amount: sheet.amount.into(),
            portions: sheet.portions.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<search::Found> for FoundFood {
    fn from(found: search::Found) -> Self {
        let values = found.last_values();
        let last = found.last.zip(values).map(|(amount, values)| LastAmount {
            amount: amount.into(),
            kcal: values.kcal,
            protein: values.protein,
        });
        let food = found.food;
        Self {
            is_own: matches!(food.id, FoodId::Own(_)),
            is_product: matches!(food.id, FoodId::Off(_)),
            is_recipe: matches!(food.id, FoodId::Recipe(_)),
            is_estimate: matches!(food.id, FoodId::Estimate(_)),
            id: food.id,
            name: food.name,
            base: food.base.into(),
            kcal: food.values.kcal,
            shares: food.values.shares().into(),
            last,
            typed: None,
        }
    }
}

impl From<typed::Hit> for FoundFood {
    fn from(hit: typed::Hit) -> Self {
        let values = hit.typed_values();
        let typed = hit.typed.zip(values).map(|(amount, values)| LastAmount {
            amount: amount.into(),
            kcal: values.kcal,
            protein: values.protein,
        });
        Self {
            typed,
            ..hit.found.into()
        }
    }
}

impl From<log::MealLog> for MealLog {
    fn from(log: log::MealLog) -> Self {
        Self {
            meal: log.meal.into(),
            kcal: log.totals.kcal,
            shares: log.totals.shares().into(),
            can_repeat: log.can_repeat,
            makes_recipe: log.makes_recipe(),
            entries: log.entries.into_iter().map(Into::into).collect(),
        }
    }
}

impl FoodEntry {
    pub(crate) fn new(id: String, food: food::Food, amount: food::Amount, kcal: f64) -> Self {
        Self {
            id,
            is_recipe: matches!(food.id, FoodId::Recipe(_)),
            is_estimate: matches!(food.id, FoodId::Estimate(_)),
            name: food.name,
            food: food.id,
            base: food.base.into(),
            amount: amount.into(),
            kcal,
        }
    }
}

impl From<log::Entry> for FoodEntry {
    fn from(entry: log::Entry) -> Self {
        let kcal = entry.values().kcal;
        Self::new(entry.id, entry.food, entry.amount, kcal)
    }
}

impl From<log::Totals> for FoodTotals {
    fn from(totals: log::Totals) -> Self {
        Self {
            shares: totals.shares().into(),
            kcal: totals.kcal,
            protein: totals.protein,
            carbs: totals.carbs,
            fat: totals.fat,
            fibre: totals.fibre.into(),
            sugar: totals.sugar.into(),
            salt: totals.salt.into(),
        }
    }
}

impl From<log::Sum> for FoodSum {
    fn from(sum: log::Sum) -> Self {
        Self {
            grams: sum.grams,
            is_complete: sum.is_complete,
        }
    }
}
