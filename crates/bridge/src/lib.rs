//! The bridge between the app and the Rust core: one [`Hugin`] object with records shaped for
//! the screens. The only crate Kotlin sees, and the only one that knows every module.

// The UniFFI scaffolding is generated unsafe code.
#![allow(unsafe_code)]

/// Maps an enum to one with the same plain variants.
macro_rules! same_variants {
    ($from:ty => $to:ty: $($variant:ident)*) => {
        impl From<$from> for $to {
            fn from(value: $from) -> Self {
                match value {
                    $(<$from>::$variant => Self::$variant,)*
                }
            }
        }
    };
}

mod backup;
mod checkins;
mod claude;
mod coach;
mod coach_cards;
mod coach_facts;
mod day;
mod describe;
mod dish;
mod food;
mod food_and_weight;
mod garmin;
mod habit_timer;
mod habits;
mod health;
mod health_activity;
mod health_day;
mod health_history;
mod health_main;
mod health_night;
mod health_value;
mod health_week;
mod label;
mod meals;
mod plan;
mod plan_actual;
mod plan_adapting;
mod plan_changes;
mod plan_column;
mod plan_month;
mod plan_training;
mod plate;
mod product;
mod recipe;
mod settings;
mod target;
mod training_calories;
mod weight;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hugin_backup::Files;
use hugin_store::{Migrations, Store, StoreError, activity, metric, setting};
use jiff::Timestamp;
use jiff::civil::{Date, DateTime, Time, Weekday};

use crate::plan::{PlanFileProblem, PlanNumber};
use crate::settings::Settings;

uniffi::setup_scaffolding!();

// A day is a `java.time.LocalDate` in Kotlin (uniffi.toml).
uniffi::custom_type!(Date, String, {
    remote,
    lower: |day| day.to_string(),
    try_lift: |day| Ok(day.parse()?),
});

// A time of day is a `java.time.LocalTime` in Kotlin.
uniffi::custom_type!(Time, String, {
    remote,
    lower: |time| time.to_string(),
    try_lift: |time| Ok(time.parse()?),
});

// A local date and time is a `java.time.LocalDateTime` in Kotlin.
uniffi::custom_type!(DateTime, String, {
    remote,
    lower: |at| at.to_string(),
    try_lift: |at| Ok(at.parse()?),
});

// A weekday is a `java.time.DayOfWeek` in Kotlin, numbered the same way.
uniffi::custom_type!(Weekday, i8, {
    remote,
    lower: |day| day.to_monday_one_offset(),
    try_lift: |day| Ok(Weekday::from_monday_one_offset(day)?),
});

const MODULES: [Migrations; 10] = [
    metric::MIGRATIONS,
    activity::MIGRATIONS,
    setting::MIGRATIONS,
    hugin_backup::MIGRATIONS,
    hugin_garmin::MIGRATIONS,
    hugin_nutrition::MIGRATIONS,
    hugin_habits::MIGRATIONS,
    hugin_checkins::MIGRATIONS,
    hugin_training::MIGRATIONS,
    hugin_coach::MIGRATIONS,
];

/// What went wrong, for the screen to say in its own words.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BridgeError {
    #[error("{0}")]
    Store(String),
    /// What was to change was deleted before, as by the tap just before this one.
    #[error("what was to change is gone")]
    Gone,
    #[error("the weight is out of range")]
    WeightOutOfRange,
    #[error("the day is in the future")]
    FutureDay,
    #[error("the day has a weight already")]
    WeightDayTaken { kg: f64 },
    #[error("the habit has no name")]
    HabitNameMissing,
    #[error("the habit has no unit")]
    HabitUnitMissing,
    #[error("the habit has no weekday")]
    HabitNoWeekday,
    #[error("the number is not between {low} and {high}")]
    HabitNumberOutOfRange { low: u32, high: u32 },
    #[error("the number of the schedule is not between {low} and {high}")]
    HabitScheduleOutOfRange { low: u32, high: u32 },
    #[error("a target needs a weight")]
    TargetWithoutWeight,
    #[error("a target needs an expenditure")]
    TargetWithoutExpenditure,
    #[error("the expenditure is not between {low} and {high} kcal")]
    ExpenditureOutOfRange { low: f64, high: f64 },
    #[error("the food was deleted")]
    UnknownFood,
    #[error("the food or portion has no name")]
    FoodNameMissing,
    #[error("the portion has the name of the grams of a recipe")]
    PortionNameTaken,
    #[error("another tag has this name")]
    TagNameTaken,
    #[error("the recipe has no ingredients")]
    RecipeNoIngredients,
    #[error("a recipe cannot hold a recipe")]
    RecipeInside,
    #[error("a value is not between 0 and {kcal} kcal or {grams} g")]
    FoodValueOutOfRange { kcal: f64, grams: f64 },
    #[error("the amount is out of range")]
    AmountOutOfRange,
    #[error("the text is not a barcode")]
    BarcodeInvalid,
    #[error("no connection to Open Food Facts")]
    ProductsOffline,
    #[error("too many requests to Open Food Facts")]
    ProductsTooManyRequests,
    #[error("Open Food Facts does not answer as expected")]
    ProductsNotAnswering,
    #[error("the phone has no space left")]
    NoSpace,
    #[error("the data is damaged")]
    DataDamaged,
    #[error("the export did not arrive whole")]
    ExportNotWritten,
    #[error("the file has a password")]
    ImportPasswordNeeded,
    #[error("the password is wrong")]
    ImportWrongPassword,
    #[error("the file is damaged")]
    ImportDamaged,
    #[error("the file is not a Hugin export")]
    ImportForeign,
    #[error("the file is from a newer version")]
    ImportNewer,
    #[error("there is no import to undo")]
    NothingToUndo,
    #[error("a sync is running")]
    GarminBusy,
    #[error("no connection to Garmin")]
    GarminOffline,
    #[error("Garmin rejects the key")]
    GarminKeyRejected,
    #[error("Garmin does not answer as expected")]
    GarminNotAnswering,
    /// Nothing is asked before `until`, in UTC milliseconds.
    #[error("too many requests to Garmin")]
    GarminTooManyRequests { until: i64 },
    #[error("no connection to Claude")]
    ClaudeOffline,
    #[error("Claude rejects the key")]
    ClaudeKeyRejected,
    #[error("no credit at Claude")]
    ClaudeNoCredit,
    #[error("too many requests to Claude")]
    ClaudeTooManyRequests,
    #[error("the key cannot use this model")]
    ClaudeModelUnavailable,
    #[error("the model needs a workspace that lets Anthropic keep data for 30 days")]
    ClaudeRetentionNeeded,
    #[error("Claude does not answer as expected")]
    ClaudeNotAnswering,
    /// `cost` is in dollars, here and below.
    #[error("the answer of Claude is unusable")]
    ClaudeUnusable { cost: f64 },
    #[error("the user did not agree to send this to Claude")]
    ClaudeNotAgreed,
    #[error("Claude finds nothing")]
    ClaudeNothingFound { cost: f64 },
    #[error("Claude refuses to answer the question")]
    CoachRefused,
    #[error("the answer of Claude was cut off")]
    CoachCutOff,
    #[error("the question is empty")]
    CoachQuestionEmpty,
    #[error("the conversation was deleted")]
    CoachConversationDeleted,
    #[error("the page about you is longer than {high} characters")]
    CoachAboutTooLong { high: u32 },
    #[error("the page no longer has the line")]
    CoachProposalOutdated,
    #[error("what the card changes is different now")]
    CoachCardOutdated,
    #[error("the card would do something else by now")]
    CoachCardChanged,
    #[error("no week of the plan has the day")]
    PlanDayOutside,
    #[error("the workout, key date or typical week was deleted")]
    PlanEntryDeleted,
    #[error("the key date has no name")]
    PlanDateNameMissing,
    #[error("the typical week has no name")]
    PlanTypicalWeekNameMissing,
    #[error("the typical week has several long workouts")]
    PlanSeveralLongWorkouts,
    #[error("the key date ends before it begins")]
    PlanDateReversed,
    #[error("what was typed is not a number")]
    PlanNumberInvalid { number: PlanNumber },
    /// `high` is in what the number is entered in: hours for a week, minutes for a workout, km, and
    /// metres of climbing.
    #[error("the number is over {high}")]
    PlanNumberOutOfRange { number: PlanNumber, high: u32 },
    #[error("the incline is over {high} %")]
    PlanInclineOutOfRange { high: u32 },
    /// `place` names where in the file, such as "line 12" or "workouts 4, day".
    #[error("the plan file is wrong at {place}")]
    PlanFileInvalid {
        place: String,
        problem: PlanFileProblem,
    },
}

impl From<StoreError> for BridgeError {
    fn from(e: StoreError) -> Self {
        Self::Store(e.to_string())
    }
}

/// The core. Its methods are in one file per feature.
#[derive(uniffi::Object)]
pub struct Hugin {
    store: Mutex<Store>,
    files: Files,
    /// Held while Garmin is asked, for only one may do that at a time.
    garmin: Mutex<()>,
}

#[uniffi::export]
impl Hugin {
    /// Opens the database at `db_path`, creating and migrating it as needed. One that has no
    /// settings yet gets these.
    #[uniffi::constructor]
    pub fn open(
        db_path: String,
        today: Date,
        settings: Settings,
    ) -> Result<Arc<Self>, BridgeError> {
        let path = Path::new(&db_path);
        let store = Store::open(path, &MODULES)?;
        settings::take_over(&store, settings)?;
        let files = Files::beside(path);
        // Files that cannot be deleted are no reason not to open. The next start tries again.
        let _ = files.tidy(&store, today);
        Ok(Arc::new(Self {
            store: Mutex::new(store),
            files,
            garmin: Mutex::new(()),
        }))
    }
}

impl Hugin {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// UTC milliseconds.
fn now() -> i64 {
    Timestamp::now().as_millisecond()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude::ClaudeModel;
    use crate::settings::ReminderSettings;

    /// For `just try-seed`: a database as the app creates it, without an emulator.
    #[test]
    #[ignore = "creates the file it is given"]
    fn new_database() {
        let settings = Settings {
            reminders: ReminderSettings {
                is_morning_on: false,
                minutes: 30,
                morning_time: Time::constant(9, 30, 0, 0),
                is_evening_on: false,
                evening_time: Time::constant(21, 30, 0, 0),
            },
            sync_interval: 3,
            claude_model: ClaudeModel::Sonnet,
        };
        let path = std::env::var("HUGIN_DB").unwrap();
        Hugin::open(path, Date::constant(2026, 1, 1), settings).unwrap();
    }
}
