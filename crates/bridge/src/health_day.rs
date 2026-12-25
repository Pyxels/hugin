//! One day as a story: the night, both check-ins, what was done and the morning after.

use hugin_checkins as checkins;
use hugin_health as health;
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::checkins::{CheckIn, MorningSignal, SignalLevel};
use crate::health_activity::{HealthDone, done_on};
use crate::health_history::{HealthGap, HealthJudged, HealthMoment, HealthOutside, history, known};
use crate::health_night::HealthNight;
use crate::plan::PlanWorkout;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct HealthDay {
    pub day: Date,
    pub night: Option<HealthNight>,
    /// Why there is no night.
    pub gap: Option<HealthGap>,
    /// None offers to add it.
    pub morning: Option<CheckIn>,
    /// None without a finished morning or without the night.
    pub signal: Option<MorningSignal>,
    /// HRV, resting heart rate and Body Battery with the ranges they had. Empty without the night.
    pub values: Vec<HealthJudged>,
    /// In the order they were started.
    pub done: Vec<HealthDone>,
    /// Workouts that are only marked as done.
    pub marked: Vec<PlanWorkout>,
    pub evening: Option<CheckIn>,
    /// None for today and while the next night is not here.
    pub after: Option<HealthMorningAfter>,
    pub has_after: bool,
}

#[derive(uniffi::Record)]
pub struct HealthMorningAfter {
    pub day: Date,
    /// Why there is no night. Then there are no values.
    pub gap: Option<HealthGap>,
    pub hrv: HealthJudged,
    pub heart_rate: HealthJudged,
    /// Empty for "all in your normal", unless its check-in is on offer.
    pub outside: Vec<HealthOutside>,
    /// Whether that is on offer, so that nothing is said about the values yet.
    pub is_check_in_open: bool,
    /// None without a finished check-in.
    pub signal: Option<SignalLevel>,
}

/// Enough days before for "Low for 3 days".
pub(crate) const RUN_UP: i32 = 90;

#[uniffi::export]
impl Hugin {
    pub fn health_day(&self, day: Date, moment: HealthMoment) -> Result<HealthDay, BridgeError> {
        let store = self.adapted(moment.today)?;
        let past = training::Past::load(&store, moment.today)?;
        let known = known(&store, moment)?;
        let from = day.saturating_sub(RUN_UP.days());
        let to = day.saturating_add(1.day()).min(moment.today);
        let history = history(&store, &past, known, from, to)?;
        let story = health::story(&history, day);
        let check_ins = checkins::day(&store, day)?;
        Ok(HealthDay {
            day,
            night: story.night.map(Into::into),
            gap: story.gap.map(Into::into),
            morning: check_ins.morning.map(Into::into),
            signal: check_ins.signal.map(Into::into),
            values: story.values.into_iter().map(Into::into).collect(),
            done: done_on(&store, &past, day)?,
            marked: past.marked_on(day).into_iter().map(Into::into).collect(),
            evening: check_ins.evening.map(Into::into),
            after: story.after.map(Into::into),
            has_after: story.has_after,
        })
    }
}

impl From<health::MorningAfter> for HealthMorningAfter {
    fn from(after: health::MorningAfter) -> Self {
        Self {
            day: after.day,
            gap: after.gap.map(Into::into),
            hrv: after.hrv.into(),
            heart_rate: after.heart_rate.into(),
            outside: after.outside.into_iter().map(Into::into).collect(),
            is_check_in_open: after.is_open,
            signal: after.level.map(Into::into),
        }
    }
}
