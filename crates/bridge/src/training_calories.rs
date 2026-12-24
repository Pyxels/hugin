//! More or fewer calories for the training of this week: the card that suggests them, and the week
//! once it is accepted.

use hugin_nutrition::training;
use hugin_store::Store;
use jiff::civil::{Date, Weekday};
use uuid::Uuid;

use crate::{BridgeError, Hugin, now};

/// "Hard week: 900 kcal more, Sat +600, Wed +300".
#[derive(uniffi::Record)]
pub struct TrainingSuggestion {
    /// The Monday of its week, by which it is answered.
    pub week: Date,
    /// Of all sports, in the whole week.
    pub planned_minutes: u32,
    pub usual_minutes: u32,
    /// The sum of the days. Below 0 in a lighter week, for fewer.
    pub kcal: i32,
    /// Those that change, from today on. The largest change first.
    pub days: Vec<TrainingDay>,
}

#[derive(uniffi::Record)]
pub struct TrainingDay {
    pub day: Date,
    /// Never 0.
    pub kcal: i32,
}

/// This week on the targets screen, once a day of it has calories for training.
#[derive(uniffi::Record)]
pub struct TrainingWeek {
    /// Its Monday, by which it is taken back.
    pub week: Date,
    /// The sum of all days, below 0 for fewer.
    pub kcal: i32,
    /// The bars from Monday on, instead of those of the outlook.
    pub days: Vec<TrainingBar>,
    /// Whether today or a day to come has any. Past days keep theirs.
    pub can_be_taken_back: bool,
}

/// The target of a day as a bar. The shares are of the highest one.
#[derive(uniffi::Record)]
pub struct TrainingBar {
    pub day: Weekday,
    pub kcal: u32,
    /// How many of the kcal are for training. Below 0 for fewer, 0 for none.
    pub training: i32,
    /// What the day has with and without training alike.
    pub share: f64,
    /// What training adds on top, or takes away there.
    pub training_share: f64,
}

#[uniffi::export]
impl Hugin {
    /// Changes the targets from `today` on, which then follow the plan. `week` is that of the
    /// suggestion, `is_more` whether it was for more. One that turned meanwhile stays unanswered.
    pub fn accept_training_calories(
        &self,
        week: Date,
        is_more: bool,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.adapted(today)?;
        let id = Uuid::now_v7();
        Ok(training::accept(&store, id, now(), week, is_more, today)?)
    }

    /// Declines the suggestion until next Monday, or takes back an accepted one from `today` on.
    pub fn decline_training_calories(&self, week: Date, today: Date) -> Result<(), BridgeError> {
        let id = Uuid::now_v7();
        Ok(training::decline(&self.store(), id, now(), week, today)?)
    }
}

pub(crate) fn suggestion(
    store: &Store,
    today: Date,
) -> Result<Option<TrainingSuggestion>, BridgeError> {
    let suggestion = training::suggestion(store, today)?;
    Ok(suggestion.map(|suggestion| TrainingSuggestion {
        week: suggestion.week,
        planned_minutes: suggestion.planned_minutes,
        usual_minutes: suggestion.usual_minutes,
        kcal: suggestion.kcal,
        days: suggestion
            .days
            .into_iter()
            .map(|(day, kcal)| TrainingDay { day, kcal })
            .collect(),
    }))
}

pub(crate) fn week(store: &Store, today: Date) -> Result<Option<TrainingWeek>, BridgeError> {
    let week = training::week(store, today)?;
    Ok(week.map(|week| TrainingWeek {
        week: week.monday,
        kcal: week.kcal,
        days: week.days.into_iter().map(Into::into).collect(),
        can_be_taken_back: week.can_be_taken_back,
    }))
}

impl From<training::Bar> for TrainingBar {
    fn from(bar: training::Bar) -> Self {
        Self {
            day: bar.day,
            kcal: bar.target.kcal,
            training: bar.target.training,
            share: bar.share,
            training_share: bar.training_share,
        }
    }
}
