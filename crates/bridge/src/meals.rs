//! Food by meals: the last meals to eat again, the plate beside them, and moving a meal.

use hugin_nutrition::balance::{self, Balance};
use hugin_nutrition::food::FoodId;
use hugin_nutrition::plate::{self, Adding, Answer};
use hugin_nutrition::{days, log, meals, pace, plan, typed};
use hugin_store::Store;
use hugin_training as training;
use jiff::civil::{Date, DateTime};
use uuid::Uuid;

use crate::dish::PlateDish;
use crate::food::{
    AmountValues, Food, FoodAmount, FoodEntry, FoodPlace, FoodTotals, FoundFood, Meal,
    amount_values,
};
use crate::food_and_weight::WeightPace;
use crate::plan::PlanWorkout;
use crate::plate::FoodOnPlate;
use crate::recipe::{Adjusted, Adjustment, Ingredient, into_all};
use crate::target::{DayDoubt, DayMark};
use crate::{BridgeError, Hugin, now};

/// The meals Food offers.
const ON_FOOD: usize = 3;

/// The meals Add food offers before "All".
const ON_ADD_FOOD: usize = 2;

/// The day against its target.
#[derive(uniffi::Record)]
pub struct FoodBalance {
    pub kcal: FoodPart,
    pub protein: FoodPart,
    pub carbs: FoodPart,
    pub fat: FoodPart,
}

/// The kcal or one macro of a day.
#[derive(uniffi::Record)]
pub struct FoodPart {
    pub target: u32,
    pub eaten: f64,
    /// Below 0 when more was eaten.
    pub left: i32,
    /// The same with the plate, None if it has nothing for this day.
    pub left_after: Option<i32>,
    pub bar: FoodBar,
}

/// The parts of a bar or ring in their order, of its whole length 1.
#[derive(uniffi::Record)]
pub struct FoodBar {
    pub eaten: f64,
    /// The lighter tone.
    pub plate: f64,
    /// Eaten beyond the target.
    pub over: f64,
    /// On the plate beyond the target.
    pub plate_over: f64,
    /// Where the tick of the target is, 1 while nothing is over it.
    pub target: f64,
}

/// "Oats, Skyr, Blueberries and 2 more".
#[derive(uniffi::Record)]
pub struct FoodNames {
    /// The largest by kcal, at most three.
    pub names: Vec<String>,
    pub more: u32,
}

/// How an offer names its day.
#[derive(uniffi::Enum)]
pub enum OfferDay {
    /// Another meal of the day that is shown.
    SameDay,
    Yesterday,
    /// The day before the one that is shown, which is not today.
    DayBefore,
    /// Its weekday is enough.
    Weekday,
    Date,
}

/// A meal or a single food to eat again.
#[derive(uniffi::Record)]
pub struct MealOffer {
    /// What `AddToPlate.Again` takes.
    pub entries: Vec<String>,
    pub names: FoodNames,
    /// None for a meal.
    pub single: Option<Ingredient>,
    pub day: Date,
    pub when: OfferDay,
    pub meal: Meal,
    /// Whether to name that meal, as it is not the one it is offered for.
    pub is_other_meal: bool,
    /// Whether it is "Same as yesterday" and not only from then.
    pub is_same: bool,
    pub kcal: f64,
    /// None for less than half a gram.
    pub protein: Option<f64>,
    /// The kcal left after it, the plate taken off too. Below 0 for how far over, None without a goal.
    pub leaves: Option<i32>,
}

/// The plate, the same on every screen.
#[derive(uniffi::Record)]
pub struct PlateView {
    /// What it is logged to.
    pub day: Date,
    pub meal: Meal,
    /// How many foods it has, a dish as one.
    pub count: u32,
    pub names: FoodNames,
    pub dishes: Vec<PlateDish>,
    /// Those in no dish.
    pub entries: Vec<FoodEntry>,
    /// Whether to ask "Cooked for more than one?".
    pub can_cook: bool,
    /// Of what is eaten.
    pub totals: FoodTotals,
    /// Each food once, for the lists that show what is on the plate.
    pub foods: Vec<FoodOnPlate>,
    /// Its day with it. None without a goal.
    pub balance: Option<FoodBalance>,
}

/// The meal to log now.
#[derive(uniffi::Record)]
pub struct OpenMeal {
    pub meal: Meal,
    pub offers: Vec<MealOffer>,
}

/// A meal as a line that unfolds.
#[derive(uniffi::Record)]
pub struct MealLine {
    pub meal: Meal,
    pub kcal: f64,
    pub names: FoodNames,
    /// None for an empty meal, which has a plus instead.
    pub entries: Vec<FoodEntry>,
    pub makes_recipe: bool,
    /// Whether it stands unfolded at first.
    pub is_unfolded: bool,
}

/// "82 kcal a day over this week. Tomorrow stays 2,730."
#[derive(uniffi::Record)]
pub struct WeekSoFar {
    /// Below 0 when less was eaten.
    pub over: i32,
    /// None when it is not known yet.
    pub tomorrow: Option<u32>,
}

#[derive(uniffi::Record)]
pub struct FoodScreen {
    pub is_today: bool,
    pub totals: FoodTotals,
    /// None on days before the first goal.
    pub balance: Option<FoodBalance>,
    pub has_goal: bool,
    /// More kcal for training, below 0 for fewer, 0 for none.
    pub training: i32,
    /// What they are for.
    pub training_workout: Option<PlanWorkout>,
    /// Only on a day clearly over its target.
    pub week_so_far: Option<WeekSoFar>,
    /// Asked here if it is this day, else only a link to its day.
    pub doubt: Option<DayDoubt>,
    pub mark: Option<DayMark>,
    pub plate: Option<PlateView>,
    /// Whether the plate is a card in place of the open meal, else a row above it.
    pub is_plate_card: bool,
    pub open: Option<OpenMeal>,
    /// The other meals, in the order of the day.
    pub meals: Vec<MealLine>,
    /// The row that opens Food and weight.
    pub pace: WeightPace,
}

/// The food on Today and behind "+".
#[derive(uniffi::Record)]
pub struct FoodNow {
    pub totals: FoodTotals,
    /// None without a goal.
    pub balance: Option<FoodBalance>,
    pub training: i32,
    pub training_workout: Option<PlanWorkout>,
    /// In place of the offer.
    pub plate: Option<PlateView>,
    /// None once the meal of the time is logged, and without anything to offer.
    pub offer: Option<MealOffer>,
    /// The meal of the time.
    pub place: FoodPlace,
}

/// Add food before anything is typed.
#[derive(uniffi::Record)]
pub struct AddFoodStart {
    pub offers: Vec<MealOffer>,
    /// Whether "All" shows more of them.
    pub has_more: bool,
    /// Those logged most often at this meal first.
    pub foods: Vec<FoundFood>,
}

/// What Add food finds.
#[derive(uniffi::Record)]
pub struct FoundMeals {
    /// First, with their own amounts.
    pub meals: Vec<MealOffer>,
    pub foods: Vec<FoundFood>,
}

/// What to put on the plate.
#[derive(uniffi::Enum)]
pub enum AddToPlate {
    /// With the values it has now.
    Food { food: FoodId, amount: FoodAmount },
    /// All of the list of an AI meal.
    Foods { foods: Vec<Ingredient> },
    /// A recipe with other ingredients.
    Adjusted {
        recipe: FoodId,
        amount: FoodAmount,
        adjustment: Adjustment,
    },
    /// The entries of an offer, as they were logged.
    Again { entries: Vec<String> },
}

/// The answer to `PlateAnswer.Waits`.
#[derive(uniffi::Enum)]
pub enum PlateFirst {
    /// "Log it to Breakfast"
    Log,
    /// "Move it to Lunch"
    Move,
}

#[derive(uniffi::Enum)]
pub enum PlateAnswer {
    Done {
        change: PlateChange,
    },
    /// Nothing happened: the plate waits for another meal, and `add_for_meal` needs an answer.
    Waits {
        place: FoodPlace,
    },
}

/// What was put on the plate, for `undo_plate_change`.
#[derive(uniffi::Record)]
pub struct PlateChange {
    pub entries: Vec<String>,
    /// What was logged before it.
    pub logged: Vec<String>,
    pub moved_from: Option<FoodPlace>,
    pub adjusted: Adjusted,
}

/// Entries that were moved, for `undo_move`.
#[derive(uniffi::Record)]
pub struct MovedFood {
    pub to: FoodPlace,
    pub entries: Vec<MovedEntry>,
    /// If the only one got another amount with it.
    pub amount: Option<MovedAmount>,
}

#[derive(uniffi::Record)]
pub struct MovedAmount {
    pub from: FoodAmount,
    pub to: FoodAmount,
}

#[derive(uniffi::Record)]
pub struct MovedEntry {
    pub id: String,
    pub from: FoodPlace,
}

/// A day before and after a move.
#[derive(uniffi::Record)]
pub struct MovePreview {
    pub day: Date,
    pub target: Option<u32>,
    pub kcal_now: f64,
    pub kcal_then: f64,
}

/// What an amount holds and does to its day, for a sheet to show while typing.
#[derive(uniffi::Record)]
pub struct AmountEffect {
    pub values: AmountValues,
    /// None without a goal.
    pub day: Option<DayWithAmount>,
}

/// The kcal of a day with an amount and the plate.
#[derive(uniffi::Record)]
pub struct DayWithAmount {
    /// Below 0 when it is more.
    pub left: i32,
    pub bar: FoodBar,
}

#[uniffi::export]
impl Hugin {
    /// `at` is the local time: it opens a meal.
    pub fn food_screen(
        &self,
        day: Date,
        today: Date,
        at: DateTime,
    ) -> Result<FoodScreen, BridgeError> {
        let store = self.adapted(today)?;
        let table = Table::read(&store, day, today, at)?;
        let log = log::day(&store, day)?;
        let screen = meals::screen(log.meals, day, &table.plate, log::place_at(at));
        let open = screen.open.map(|meal| {
            Ok::<_, BridgeError>(OpenMeal {
                offers: table.offers(meals::last(&store, log::Place { day, meal }, ON_FOOD)?),
                meal: meal.into(),
            })
        });
        let (training, training_workout) = table.training(&store)?;
        let week_so_far = if day == today {
            balance::week_so_far(&store, today)?
        } else {
            None
        };
        Ok(FoodScreen {
            is_today: day == today,
            totals: log.totals.into(),
            balance: balance(&table.balance),
            has_goal: plan::has_goal(&store, today)?,
            training,
            training_workout,
            pace: pace::read(&store, today)?.into(),
            week_so_far: week_so_far.map(|week| WeekSoFar {
                over: week.over,
                tomorrow: week.tomorrow,
            }),
            doubt: days::question(&store, today, day)?.map(Into::into),
            mark: days::marked(&store, day)?.map(Into::into),
            open: open.transpose()?,
            is_plate_card: screen.is_plate_card,
            meals: into_all(screen.lines),
            plate: view(&store, table.plate, table.open)?,
        })
    }

    /// For the meal of the time, `at`. It can be of a day that is over, for a sheet left open.
    pub fn food_now(&self, today: Date, at: DateTime) -> Result<FoodNow, BridgeError> {
        let store = self.adapted(today)?;
        let place = log::place_at(at);
        let table = Table::read(&store, place.day, today, at)?;
        let next = meals::next(&store, place, &table.plate)?;
        let offer = next.map(|(offer, leaves)| {
            let when = offer.when(place.day, today);
            meal_offer(offer, when, leaves)
        });
        let (training, training_workout) = table.training(&store)?;
        Ok(FoodNow {
            totals: table.balance.eaten.into(),
            balance: balance(&table.balance),
            training,
            training_workout,
            offer,
            place: place.into(),
            plate: view(&store, table.plate, table.open)?,
        })
    }

    /// None while it is empty.
    pub fn plate_view(&self, today: Date, at: DateTime) -> Result<Option<PlateView>, BridgeError> {
        let store = self.adapted(today)?;
        let plate = plate::read(&store)?;
        view(&store, plate, log::place_at(at))
    }

    /// The kcal left of a day, None without a goal.
    pub fn kcal_left(
        &self,
        day: Date,
        today: Date,
        at: DateTime,
    ) -> Result<Option<i32>, BridgeError> {
        let store = self.adapted(today)?;
        let table = Table::read(&store, day, today, at)?;
        Ok(table.balance.kcal().map(|kcal| kcal.left))
    }

    pub fn add_food_start(
        &self,
        place: FoodPlace,
        today: Date,
        at: DateTime,
    ) -> Result<AddFoodStart, BridgeError> {
        let (store, place) = (self.adapted(today)?, log::Place::from(place));
        let table = Table::read(&store, place.day, today, at)?;
        let offers = meals::last_meals(&store, place, ON_ADD_FOOD)?;
        Ok(AddFoodStart {
            has_more: offers.has_more,
            offers: table.offers(offers),
            foods: into_all(meals::often(&store, place)?),
        })
    }

    /// Every different meal to offer, for "All".
    pub fn all_last_meals(
        &self,
        place: FoodPlace,
        today: Date,
        at: DateTime,
    ) -> Result<Vec<MealOffer>, BridgeError> {
        let (store, place) = (self.adapted(today)?, log::Place::from(place));
        let table = Table::read(&store, place.day, today, at)?;
        Ok(table.offers(meals::last_meals(&store, place, usize::MAX)?))
    }

    /// Meals and foods by a text, which can also name an amount: "150 lachs", "Ei, 2 Stück".
    pub fn search_food(
        &self,
        text: String,
        place: FoodPlace,
        today: Date,
        at: DateTime,
    ) -> Result<FoundMeals, BridgeError> {
        let (store, place) = (self.adapted(today)?, log::Place::from(place));
        let hits = typed::search(&store, place, &text)?;
        let meals = if hits.meals.is_empty() {
            Vec::new()
        } else {
            let table = Table::read(&store, place.day, today, at)?;
            let meals = hits.meals.into_iter();
            meals.map(|meal| table.offer(meal)).collect()
        };
        Ok(FoundMeals {
            meals,
            foods: into_all(hits.foods),
        })
    }

    /// Puts something on the plate for a meal. While the plate waits for another meal it changes
    /// nothing without `first`.
    pub fn add_for_meal(
        &self,
        add: AddToPlate,
        place: FoodPlace,
        first: Option<PlateFirst>,
        today: Date,
    ) -> Result<PlateAnswer, BridgeError> {
        let (store, place) = (self.store(), place.into());
        let first = first.map(Into::into);
        let put =
            |adding: Adding| plate::put(&store, Uuid::now_v7, now(), today, place, &adding, first);
        let answer = match add {
            AddToPlate::Food { food, amount } => put(Adding::Food(&food, &amount.into())),
            AddToPlate::Foods { foods } => put(Adding::Foods(&into_all(foods))),
            AddToPlate::Adjusted {
                recipe,
                amount,
                adjustment,
            } => put(Adding::Adjusted(
                &recipe,
                &amount.into(),
                &adjustment.into(),
            )),
            AddToPlate::Again { entries } => put(Adding::Logged(&entries)),
        };
        match answer? {
            Answer::Done(put) => Ok(PlateAnswer::Done { change: put.into() }),
            Answer::Waits(place) => Ok(PlateAnswer::Waits {
                place: place.into(),
            }),
        }
    }

    pub fn undo_plate_change(&self, change: PlateChange) -> Result<(), BridgeError> {
        let change = change.into();
        Ok(plate::take_back(
            &self.store(),
            Uuid::now_v7,
            now(),
            &change,
        )?)
    }

    /// Changes what the plate is for, by its title.
    pub fn move_plate(&self, to: FoodPlace, today: Date) -> Result<(), BridgeError> {
        Ok(plate::move_to(&self.store(), now(), today, to.into())?)
    }

    /// Moves all of a meal, or only some of its foods by `move_food`.
    pub fn move_meal(
        &self,
        from: FoodPlace,
        to: FoodPlace,
        today: Date,
    ) -> Result<MovedFood, BridgeError> {
        let store = self.store();
        Ok(log::move_meal(&store, now(), today, from.into(), to.into())?.into())
    }

    pub fn move_food(
        &self,
        id: String,
        amount: FoodAmount,
        to: FoodPlace,
        today: Date,
    ) -> Result<MovedFood, BridgeError> {
        let (store, amount) = (self.store(), amount.into());
        Ok(log::move_entry(&store, now(), today, &id, &amount, to.into())?.into())
    }

    pub fn undo_move(&self, moved: MovedFood) -> Result<(), BridgeError> {
        Ok(log::move_back(&self.store(), now(), &moved.into())?)
    }

    /// The days that moving a meal changes, the earlier one first.
    pub fn preview_move(
        &self,
        from: FoodPlace,
        to: FoodPlace,
        today: Date,
    ) -> Result<Vec<MovePreview>, BridgeError> {
        let store = self.adapted(today)?;
        let days = balance::moving(&store, from.into(), to.into())?.into_iter();
        let days = days.map(|day| MovePreview {
            day: day.day,
            target: day.target,
            kcal_now: day.kcal_now,
            kcal_then: day.kcal_then,
        });
        Ok(days.collect())
    }

    pub fn delete_meal(&self, place: FoodPlace) -> Result<(), BridgeError> {
        Ok(log::delete_meal(&self.store(), now(), place.into())?)
    }

    /// `replaces` is the entry of the log or the plate that gets the amount.
    pub fn amount_effect(
        &self,
        food: Food,
        amount: FoodAmount,
        replaces: Option<String>,
        day: Date,
        today: Date,
        at: DateTime,
    ) -> Result<AmountEffect, BridgeError> {
        let store = self.adapted(today)?;
        let plate = plate::read(&store)?;
        let balance = Balance::of(&store, day, &plate, log::place_at(at))?;
        let values = amount_values(food, amount);
        let kcal = values.values.kcal;
        Ok(AmountEffect {
            day: balance::typing(&store, &balance, &plate, kcal, replaces.as_deref())?
                .map(Into::into),
            values,
        })
    }
}

/// What every offer for a day is measured against.
struct Table {
    day: Date,
    today: Date,
    open: log::Place,
    plate: plate::Plate,
    balance: Balance,
}

impl Table {
    fn read(store: &Store, day: Date, today: Date, at: DateTime) -> Result<Self, BridgeError> {
        let (plate, open) = (plate::read(store)?, log::place_at(at));
        Ok(Self {
            balance: Balance::of(store, day, &plate, open)?,
            day,
            today,
            open,
            plate,
        })
    }

    fn offers(&self, offers: meals::Offers) -> Vec<MealOffer> {
        let offers = offers.offers.into_iter();
        offers.map(|offer| self.offer(offer)).collect()
    }

    fn offer(&self, offer: meals::Offer) -> MealOffer {
        let when = offer.when(self.day, self.today);
        let leaves = self.balance.leaves(offer.kcal);
        meal_offer(offer, when, leaves)
    }

    fn training(&self, store: &Store) -> Result<(i32, Option<PlanWorkout>), BridgeError> {
        let training = self.balance.target.map_or(0, |target| target.training);
        let workout = if training == 0 {
            None
        } else {
            training::longest_on(store, self.day)?
        };
        Ok((training, workout.map(Into::into)))
    }
}

fn meal_offer(offer: meals::Offer, when: meals::When, leaves: Option<i32>) -> MealOffer {
    MealOffer {
        is_same: offer.is_same(when),
        when: when.into(),
        leaves,
        is_other_meal: offer.is_other_meal,
        entries: offer.entries,
        names: offer.names.into(),
        single: offer.single.map(Into::into),
        day: offer.place.day,
        meal: offer.place.meal.into(),
        kcal: offer.kcal,
        protein: Some(offer.protein).filter(|protein| protein.round() >= 1.0),
    }
}

/// None for an empty plate. `open` is what one without a meal of its own is for.
fn view(
    store: &Store,
    plate: plate::Plate,
    open: log::Place,
) -> Result<Option<PlateView>, BridgeError> {
    if plate.is_empty() {
        return Ok(None);
    }
    let place = plate.place_or(open);
    let day = Balance::of(store, place.day, &plate, open)?;
    let foods = plate.foods().into_iter();
    let foods = foods.map(|(food, count)| FoodOnPlate { food, count });
    Ok(Some(PlateView {
        day: place.day,
        meal: place.meal.into(),
        count: plate.count(),
        names: plate.names().into(),
        foods: foods.collect(),
        balance: balance(&day),
        can_cook: plate.can_cook(),
        dishes: into_all(plate.dishes),
        totals: plate.totals.into(),
        entries: into_all(plate.entries),
    }))
}

fn balance(day: &Balance) -> Option<FoodBalance> {
    let [protein, carbs, fat] = day.macros()?.map(Into::into);
    Some(FoodBalance {
        kcal: day.kcal()?.into(),
        protein,
        carbs,
        fat,
    })
}

impl From<balance::Part> for FoodPart {
    fn from(part: balance::Part) -> Self {
        Self {
            target: part.target,
            eaten: part.eaten,
            left: part.left,
            left_after: part.left_after,
            bar: part.bar.into(),
        }
    }
}

impl From<balance::Typing> for DayWithAmount {
    fn from(typing: balance::Typing) -> Self {
        Self {
            left: typing.left,
            bar: typing.bar.into(),
        }
    }
}

impl From<balance::Bar> for FoodBar {
    fn from(bar: balance::Bar) -> Self {
        Self {
            eaten: bar.eaten,
            plate: bar.plate,
            over: bar.over,
            plate_over: bar.plate_over,
            target: bar.target,
        }
    }
}

impl From<meals::Names> for FoodNames {
    fn from(names: meals::Names) -> Self {
        Self {
            names: names.names,
            more: names.more,
        }
    }
}

impl From<meals::Line> for MealLine {
    fn from(line: meals::Line) -> Self {
        Self {
            meal: line.log.meal.into(),
            kcal: line.log.totals.kcal,
            names: line.names.into(),
            makes_recipe: line.log.makes_recipe(),
            entries: into_all(line.log.entries),
            is_unfolded: line.is_unfolded,
        }
    }
}

same_variants!(meals::When => OfferDay: SameDay Yesterday DayBefore Weekday Date);
same_variants!(PlateFirst => plate::First: Log Move);
same_variants!(Adjusted => log::Adjusted: Done RecipeKept);

impl From<log::Place> for FoodPlace {
    fn from(place: log::Place) -> Self {
        Self {
            day: place.day,
            meal: place.meal.into(),
        }
    }
}

impl From<FoodPlace> for log::Place {
    fn from(place: FoodPlace) -> Self {
        Self {
            day: place.day,
            meal: place.meal.into(),
        }
    }
}

impl From<plate::Put> for PlateChange {
    fn from(put: plate::Put) -> Self {
        Self {
            entries: put.entries,
            logged: put.logged,
            moved_from: put.moved_from.map(Into::into),
            adjusted: put.adjusted.into(),
        }
    }
}

impl From<PlateChange> for plate::Put {
    fn from(change: PlateChange) -> Self {
        Self {
            entries: change.entries,
            logged: change.logged,
            moved_from: change.moved_from.map(Into::into),
            adjusted: change.adjusted.into(),
        }
    }
}

impl From<log::Moved> for MovedFood {
    fn from(moved: log::Moved) -> Self {
        let entries = moved.entries.into_iter();
        Self {
            to: moved.to.into(),
            entries: entries
                .map(|(id, from)| MovedEntry {
                    id,
                    from: from.into(),
                })
                .collect(),
            amount: moved.amount.map(|amount| MovedAmount {
                from: amount.from.into(),
                to: amount.to.into(),
            }),
        }
    }
}

impl From<MovedFood> for log::Moved {
    fn from(moved: MovedFood) -> Self {
        let entries = moved.entries.into_iter();
        Self {
            to: moved.to.into(),
            entries: entries.map(|e| (e.id, e.from.into())).collect(),
            amount: moved.amount.map(|amount| log::AmountChange {
                from: amount.from.into(),
                to: amount.to.into(),
            }),
        }
    }
}
