//! The plan follows real life: what makes up for missed workouts this week, and an easier day after
//! a bad morning. Times are in minutes, climbing in metres.

use std::sync::MutexGuard;

use hugin_checkins as checkins;
use hugin_nutrition as nutrition;
use hugin_store::Store;
use hugin_training as training;
use jiff::civil::Date;
use uuid::Uuid;

use crate::plan::PlanWorkout;
use crate::{BridgeError, Hugin, now};

/// What the page of this week says about its missed workouts.
#[derive(uniffi::Record)]
pub struct PlanAdapting {
    /// The days of those that are made up for. Hard ones, the long one and races never are.
    pub missed_on: Vec<Date>,
    /// What all workouts together got for them, which have their new size everywhere.
    pub added: Option<PlanShare>,
    /// What does not fit in the week. Nothing while it is held back or put back.
    pub left_out: PlanAmount,
    /// Why nothing more is spread right now. Empty if nothing is missing or nothing can take it.
    pub held_back: Vec<PlanHoldBack>,
    /// The week stays as it was planned.
    pub is_put_back: bool,
    pub can_be_put_back: bool,
}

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

#[derive(uniffi::Enum)]
pub enum PlanHoldBack {
    /// The last signal, of the day `on`.
    Amber {
        on: Date,
    },
    Red {
        on: Date,
    },
    /// Noticeable, in the last morning check-in.
    Pain,
    /// See [`crate::plan_actual::PlanLoad`].
    LoadTooFast,
}

/// What a bad morning offers for today, in the result of the check-in and on the plan card.
#[derive(uniffi::Record)]
pub struct PlanEasierDay {
    /// Those not done yet that can be made easier or were. Empty on a good morning.
    pub workouts: Vec<PlanEasierWorkout>,
    /// A race is still to come today: a line to take care.
    pub is_race_at_risk: bool,
}

#[derive(uniffi::Record)]
pub struct PlanEasierWorkout {
    pub workout: PlanWorkout,
    /// Empty once one is chosen.
    pub offers: Vec<PlanRelief>,
    /// It can be taken back, also when the morning is good after all.
    pub chosen: Option<PlanRelief>,
}

#[derive(uniffi::Enum)]
pub enum PlanRelief {
    /// "Make it easy".
    Easy,
    /// "Rest instead".
    Rest,
}

#[uniffi::export]
impl Hugin {
    /// None if the plan does not have this week.
    pub fn plan_adapting(&self, today: Date) -> Result<Option<PlanAdapting>, BridgeError> {
        let store = self.store();
        let last = checkins::last_condition(&store, today)?;
        let adapting = training::adapt(&store, today, of_body(last))?;
        follow(&store, today)?;
        Ok(adapting.map(|adapting| PlanAdapting::new(adapting, last.level_on.unwrap_or(today))))
    }

    /// Gives this week its planned workouts back, which it then keeps.
    pub fn put_back_plan_week(&self, today: Date) -> Result<(), BridgeError> {
        Ok(training::put_back(&self.store(), now(), today)?)
    }

    /// `today` is the real one, also in a check-in of another day, which offers nothing: this week is
    /// worked out as of it.
    pub fn plan_easier_day(&self, today: Date) -> Result<PlanEasierDay, BridgeError> {
        let store = self.adapted(today)?;
        let morning = checkins::condition(&store, today)?;
        let day = training::easier_day(&store, today, of_body(morning))?;
        Ok(PlanEasierDay {
            workouts: day.workouts.into_iter().map(Into::into).collect(),
            is_race_at_risk: day.is_race_at_risk,
        })
    }

    /// Makes a workout easier. None takes it back.
    pub fn make_plan_workout_easier(
        &self,
        id: String,
        relief: Option<PlanRelief>,
    ) -> Result<(), BridgeError> {
        let relief = relief.map(Into::into);
        let new_id = Uuid::now_v7();
        Ok(training::make_easier(
            &self.store(),
            new_id,
            now(),
            &id,
            relief,
        )?)
    }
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

same_variants!(training::Relief => PlanRelief: Easy Rest);
same_variants!(PlanRelief => training::Relief: Easy Rest);

impl PlanAdapting {
    /// `signal_on` is the day of the last signal.
    fn new(adapting: training::Adapting, signal_on: Date) -> Self {
        let missed = adapting.missed.into_iter();
        let mut missed_on: Vec<_> = missed.map(|m| m.workout.draft.day).collect();
        missed_on.dedup();
        let changes = adapting.changes.into_iter();
        let mut from: Vec<_> = changes.flat_map(|change| change.from).collect();
        from.sort_unstable();
        from.dedup();
        let reasons = adapting.held_back.into_iter();
        Self {
            missed_on,
            added: (adapting.added != training::Amount::default()).then(|| PlanShare {
                amount: adapting.added.into(),
                from,
            }),
            left_out: adapting.left_out.into(),
            held_back: reasons
                .map(|reason| match reason {
                    training::HoldBack::Amber => PlanHoldBack::Amber { on: signal_on },
                    training::HoldBack::Red => PlanHoldBack::Red { on: signal_on },
                    training::HoldBack::Pain => PlanHoldBack::Pain,
                    training::HoldBack::TooFast(_) => PlanHoldBack::LoadTooFast,
                })
                .collect(),
            is_put_back: adapting.is_put_back,
            can_be_put_back: adapting.can_be_put_back,
        }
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

impl From<training::EasierWorkout> for PlanEasierWorkout {
    fn from(easier: training::EasierWorkout) -> Self {
        Self {
            workout: easier.workout.into(),
            offers: easier.offers.into_iter().map(Into::into).collect(),
            chosen: easier.chosen.map(Into::into),
        }
    }
}
