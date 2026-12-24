//! More or fewer calories for the training of this week: the question whether they should follow it,
//! and the week once they do.

use hugin_nutrition::training;
use hugin_store::Store;
use jiff::civil::Date;

use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct TrainingDay {
    pub day: Date,
    /// Never 0.
    pub kcal: i32,
}

#[uniffi::export]
impl Hugin {
    /// Answers whether calories should follow training, for good, and is the switch on the targets
    /// screen. Targets change from `today` on.
    pub fn set_calories_follow_training(
        &self,
        follows: bool,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.adapted(today)?;
        Ok(training::set_follows(&store, follows, today)?)
    }
}

/// The rest of this week, by day, with the question whether calories should follow training. Empty
/// once that is answered.
pub(crate) fn suggestion(store: &Store, today: Date) -> Result<Vec<TrainingDay>, BridgeError> {
    Ok(listed(training::suggestion(store, today)?))
}

/// The days of the week of `day` that have other calories for training.
pub(crate) fn week(store: &Store, day: Date) -> Result<Vec<TrainingDay>, BridgeError> {
    Ok(listed(training::week(store, day)?))
}

fn listed(days: Vec<(Date, i32)>) -> Vec<TrainingDay> {
    let days = days.into_iter();
    days.map(|(day, kcal)| TrainingDay { day, kcal }).collect()
}
