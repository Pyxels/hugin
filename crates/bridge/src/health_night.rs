//! One night against the nights before.

use hugin_health as health;
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::{Date, Time};

use crate::health_history::{HealthGauge, HealthMoment, HealthSleepNeeded, history, known};
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct HealthNightPage {
    pub night: HealthNight,
    /// Those Garmin gave.
    pub stages: Vec<HealthStageRow>,
    /// None without the times of this night.
    pub bed_times: Option<HealthBedTimes>,
    /// Of the 7 nights up to this one.
    pub sleep_needed: Option<HealthSleepNeeded>,
    /// The nights beside it, over the days that have none.
    pub before: Option<Date>,
    pub after: Option<Date>,
}

/// In minutes.
#[derive(uniffi::Record)]
pub struct HealthNight {
    /// Of waking up.
    pub day: Date,
    pub started: Option<Time>,
    pub ended: Option<Time>,
    /// Without naps.
    pub asleep: i64,
    pub nap: Option<i64>,
    /// The sleep Garmin says was needed.
    pub needed: Option<i64>,
    /// Less than needed with the nap, below 0 for more.
    pub short: Option<i64>,
    pub score: Option<i64>,
    pub bar: HealthNightBar,
}

/// The parts of the bar from 0 to 1. A nap comes after the night, `needed` is a mark.
#[derive(uniffi::Record)]
pub struct HealthNightBar {
    pub asleep: f64,
    pub deep: Option<f64>,
    pub light: Option<f64>,
    pub rem: Option<f64>,
    pub nap: Option<f64>,
    pub needed: Option<f64>,
}

#[derive(uniffi::Enum)]
pub enum HealthStage {
    Deep,
    Light,
    Rem,
    Awake,
}

#[derive(uniffi::Record)]
pub struct HealthStageRow {
    pub stage: HealthStage,
    pub minutes: i64,
    /// None with fewer than 14 nights before.
    pub gauge: Option<HealthGauge>,
}

/// The last 14 nights from the earliest time, 0, to the latest, 1.
#[derive(uniffi::Record)]
pub struct HealthBedTimes {
    /// How many minutes later to bed than usual, below 0 for earlier. None with fewer than 14
    /// nights before, like the two bands.
    pub later: Option<i64>,
    pub bed: Option<HealthMiddle>,
    pub wake: Option<HealthMiddle>,
    pub bars: Vec<HealthBedBar>,
}

/// Where 80 % of the nights before lie.
#[derive(uniffi::Record)]
pub struct HealthMiddle {
    pub from: Time,
    pub to: Time,
    pub from_share: f64,
    pub to_share: f64,
}

/// Both shares are None without the night.
#[derive(uniffi::Record)]
pub struct HealthBedBar {
    pub day: Date,
    pub from: Option<f64>,
    pub to: Option<f64>,
}

/// Before the night of a page enough for the one before it, over a holiday without the watch.
const RUN_UP: i32 = 60;

#[uniffi::export]
impl Hugin {
    /// The night to `day`. None if there is none.
    pub fn health_night(
        &self,
        day: Date,
        moment: HealthMoment,
    ) -> Result<Option<HealthNightPage>, BridgeError> {
        let store = self.store();
        let past = training::Past::load(&store, moment.today)?;
        let known = known(&store, moment)?;
        let from = day.saturating_sub(RUN_UP.days());
        let to = day.saturating_add(RUN_UP.days()).min(moment.today);
        let history = history(&store, &past, known, from, to)?;
        Ok(health::night(&history, day).map(Into::into))
    }
}

same_variants!(health::Stage => HealthStage: Deep Light Rem Awake);

impl From<health::NightPage> for HealthNightPage {
    fn from(page: health::NightPage) -> Self {
        Self {
            night: page.night.into(),
            stages: page
                .stages
                .into_iter()
                .map(|row| HealthStageRow {
                    stage: row.stage.into(),
                    minutes: row.minutes,
                    gauge: row.gauge.map(Into::into),
                })
                .collect(),
            bed_times: page.bed_times.map(Into::into),
            sleep_needed: page.sleep_needed.map(Into::into),
            before: page.before,
            after: page.after,
        }
    }
}

impl From<health::Night> for HealthNight {
    fn from(night: health::Night) -> Self {
        let bar = night.bar();
        Self {
            day: night.day,
            started: night.times.map(|(started, _)| started.time()),
            ended: night.times.map(|(_, ended)| ended.time()),
            asleep: night.asleep,
            nap: night.nap,
            needed: night.needed,
            short: night.short(),
            score: night.score,
            bar: HealthNightBar {
                asleep: bar.asleep,
                deep: bar.deep,
                light: bar.light,
                rem: bar.rem,
                nap: bar.nap,
                needed: bar.needed,
            },
        }
    }
}

impl From<health::BedTimes> for HealthBedTimes {
    fn from(times: health::BedTimes) -> Self {
        let middle = |middle: health::Middle| HealthMiddle {
            from: middle.from,
            to: middle.to,
            from_share: middle.from_share,
            to_share: middle.to_share,
        };
        Self {
            later: times.later,
            bed: times.bed.map(middle),
            wake: times.wake.map(middle),
            bars: times
                .bars
                .into_iter()
                .map(|bar| HealthBedBar {
                    day: bar.day,
                    from: bar.shares.map(|(from, _)| from),
                    to: bar.shares.map(|(_, to)| to),
                })
                .collect(),
        }
    }
}
