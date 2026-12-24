//! The plan follows real life: the workouts and calories of this week are worked out anew before they
//! are read.

use std::sync::MutexGuard;

use hugin_checkins as checkins;
use hugin_nutrition as nutrition;
use hugin_store::Store;
use hugin_training as training;
use jiff::civil::Date;

use crate::{BridgeError, Hugin};

/// More than planned: "35 min from Tuesday added".
#[derive(uniffi::Record)]
pub struct PlanShare {
    pub amount: PlanAmount,
    /// The days of the missed workouts. Empty once these were done after all.
    pub from: Vec<Date>,
}

#[derive(uniffi::Record)]
pub struct PlanAmount {
    pub minutes: u32,
    pub climb: u32,
}

impl Hugin {
    /// The store with this week worked out anew. Everything that shows the plan or a target reads
    /// from it.
    pub(crate) fn adapted(&self, today: Date) -> Result<MutexGuard<'_, Store>, BridgeError> {
        let store = self.store();
        let last = checkins::last_condition(&store, today)?;
        training::adapt(&store, today, of_body(last))?;
        follow(&store, today)?;
        Ok(store)
    }
}

/// Works out from the adapted week what it changes about the calories. Follows every
/// [`training::adapt`].
pub(crate) fn follow(store: &Store, today: Date) -> Result<(), BridgeError> {
    let kg = nutrition::plan::target_kg(store, today)?;
    training::publish_burn(store, today, kg)?;
    Ok(nutrition::training::follow(store, today)?)
}

pub(crate) fn of_body(condition: checkins::Condition) -> training::Condition {
    training::Condition {
        signal: condition.level.map(|level| match level {
            checkins::Level::Green => training::Signal::Green,
            checkins::Level::Amber => training::Signal::Amber,
            checkins::Level::Red => training::Signal::Red,
        }),
        hurts: condition.pain == Some(checkins::Pain::Noticeable),
    }
}

impl From<training::Share> for PlanShare {
    fn from(share: training::Share) -> Self {
        Self {
            amount: share.amount.into(),
            from: share.from,
        }
    }
}

impl From<training::Amount> for PlanAmount {
    fn from(amount: training::Amount) -> Self {
        Self {
            minutes: amount.minutes,
            climb: amount.climb,
        }
    }
}
