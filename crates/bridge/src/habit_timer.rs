//! The timer of a timed habit, on its row, its sheet and in the notification.

use hugin_habits as habits;
use jiff::civil::Date;
use uuid::Uuid;

use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct RunningTimer {
    /// Of the timer, not of its habit.
    pub id: String,
    pub habit_id: String,
    pub name: String,
    /// The day it was started on, which gets the minutes.
    pub day: Date,
    /// Milliseconds, with what the day already has.
    pub total: i64,
    /// Minutes.
    pub target: u32,
    /// The length of the progress bar, 0 to 1.
    pub share: f64,
    pub done: bool,
    /// The instant at which `total` was 0, for a clock that counts by itself. None while paused.
    pub counts_from: Option<i64>,
    /// When to call `catch_up_timer`: at once if it is past, never if it is None.
    pub reaches_at: Option<i64>,
}

/// All but the start do nothing once their timer is gone.
#[uniffi::export]
impl Hugin {
    /// None without a timer. It is read again for each second shown.
    pub fn running_timer(&self) -> Result<Option<RunningTimer>, BridgeError> {
        let running = habits::running(&self.store(), now())?;
        Ok(running.map(|r| RunningTimer {
            id: r.id,
            habit_id: r.habit_id,
            name: r.name,
            day: r.day,
            total: r.total,
            target: r.target,
            share: r.share,
            done: r.done,
            counts_from: r.counts_from,
            reaches_at: r.reaches_at,
        }))
    }

    /// Stops and logs any other timer.
    pub fn start_timer(&self, habit_id: String, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::start(
            &store,
            Uuid::now_v7,
            now(),
            today,
            &habit_id,
        )?)
    }

    pub fn pause_timer(&self, id: String) -> Result<(), BridgeError> {
        Ok(habits::pause(&self.store(), now(), &id)?)
    }

    pub fn resume_timer(&self, id: String) -> Result<(), BridgeError> {
        Ok(habits::resume(&self.store(), now(), &id)?)
    }

    /// Ends the timer and logs its time.
    pub fn stop_timer(&self, id: String) -> Result<(), BridgeError> {
        Ok(habits::stop(&self.store(), Uuid::now_v7, now(), &id)?)
    }

    /// Ends the timer without logging.
    pub fn discard_timer(&self, id: String) -> Result<(), BridgeError> {
        Ok(habits::discard(&self.store(), &id)?)
    }

    /// To be called at `reaches_at`, when the app opens and when the clock was changed. Returns
    /// whether to signal now that the target is reached.
    pub fn catch_up_timer(&self) -> Result<bool, BridgeError> {
        Ok(habits::catch_up(&self.store(), now())?)
    }
}
