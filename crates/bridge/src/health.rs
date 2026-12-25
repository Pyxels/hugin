//! What Today shows of the health data.

use hugin_garmin as garmin;
use jiff::civil::Date;

use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct HealthCards {
    /// Whether anything was ever imported.
    pub has_data: bool,
    /// Whether no `night` means that there was none.
    pub has_fetched_sleep: bool,
    pub night: Option<Night>,
    pub numbers: HealthNumbers,
}

/// The latest night of the last seven days.
#[derive(uniffi::Record)]
pub struct Night {
    /// The day of waking up.
    pub day: Date,
    /// Without naps.
    pub minutes: u32,
    pub stages: SleepStages,
    pub score: Option<u32>,
}

/// In minutes, None for one Garmin left out.
#[derive(uniffi::Record)]
pub struct SleepStages {
    pub deep: Option<u32>,
    pub light: Option<u32>,
    pub rem: Option<u32>,
    pub awake: Option<u32>,
}

#[derive(uniffi::Record)]
pub struct HealthNumbers {
    /// Against the goal of their day.
    pub steps: Option<LatestNumber>,
    pub resting_heart_rate: HealthTrend,
    /// Out of 100.
    pub body_battery: Option<LatestNumber>,
}

/// The latest value of the last seven days.
#[derive(uniffi::Record)]
pub struct LatestNumber {
    pub day: Date,
    pub value: u32,
    /// What it is measured against, None when that is not known.
    pub whole: Option<u32>,
    /// Of the whole, at most 1.
    pub share: Option<f64>,
}

#[derive(uniffi::Record)]
pub struct HealthTrend {
    pub latest: Option<LatestNumber>,
    /// One for each of the last seven days.
    pub values: Vec<Option<u32>>,
    pub low: f64,
    pub high: f64,
}

/// The kinds of activity that have an icon of their own.
#[derive(uniffi::Enum)]
pub enum Sport {
    Run,
    Walk,
    Ride,
    Swim,
    Strength,
    Other,
}

#[uniffi::export]
impl Hugin {
    pub fn health_cards(&self, today: Date) -> Result<HealthCards, BridgeError> {
        let store = self.store();
        Ok(HealthCards {
            has_data: garmin::has_data(&store)?,
            has_fetched_sleep: garmin::has_fetched_sleep(&store, today)?,
            night: garmin::last_night(&store, today)?.map(Into::into),
            numbers: garmin::numbers(&store, today)?.into(),
        })
    }
}

/// Nothing Garmin measures here is negative or this large.
fn whole(value: i64) -> u32 {
    u32::try_from(value).unwrap_or_default()
}

impl From<garmin::Night> for Night {
    fn from(n: garmin::Night) -> Self {
        Self {
            day: n.day,
            minutes: whole(n.minutes),
            stages: SleepStages {
                deep: n.deep_minutes.map(whole),
                light: n.light_minutes.map(whole),
                rem: n.rem_minutes.map(whole),
                awake: n.awake_minutes.map(whole),
            },
            score: n.score.map(whole),
        }
    }
}

impl From<garmin::Numbers> for HealthNumbers {
    fn from(n: garmin::Numbers) -> Self {
        Self {
            steps: n.steps.map(Into::into),
            resting_heart_rate: n.resting_heart_rate.into(),
            body_battery: n.body_battery.map(Into::into),
        }
    }
}

impl From<garmin::Latest> for LatestNumber {
    fn from(l: garmin::Latest) -> Self {
        Self {
            day: l.day,
            value: whole(l.value),
            whole: l.whole.map(whole),
            share: l.share,
        }
    }
}

impl From<garmin::Trend> for HealthTrend {
    fn from(t: garmin::Trend) -> Self {
        Self {
            latest: t.latest.map(Into::into),
            values: t.values.into_iter().map(|v| v.map(whole)).collect(),
            low: t.low,
            high: t.high,
        }
    }
}

same_variants!(garmin::Sport => Sport: Run Walk Ride Swim Strength Other);
