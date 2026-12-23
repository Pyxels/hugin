//! The Health screen, its list of activities, and what Today shows of it.

use hugin_garmin as garmin;
use jiff::civil::{Date, Time};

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

#[derive(uniffi::Record)]
pub struct HealthScreen {
    pub cards: HealthCards,
    /// The last seven days.
    pub week: Vec<WeekNight>,
    pub more_numbers: MoreHealthNumbers,
    /// The latest ten.
    pub activities: Vec<Activity>,
    /// Whether no `activities` means that there are none.
    pub has_fetched_activities: bool,
}

/// The latest night of the last seven days.
#[derive(uniffi::Record)]
pub struct Night {
    /// The day of waking up.
    pub day: Date,
    pub times: Option<NightTimes>,
    /// Without naps.
    pub minutes: u32,
    pub nap_minutes: Option<u32>,
    pub stages: SleepStages,
    pub score: Option<u32>,
}

#[derive(uniffi::Record)]
pub struct NightTimes {
    pub started: Time,
    pub ended: Time,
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
pub struct WeekNight {
    pub day: Date,
    pub asleep: Option<SleepLength>,
    /// The sleep Garmin says was needed.
    pub needed: Option<SleepLength>,
}

#[derive(uniffi::Record)]
pub struct SleepLength {
    pub minutes: u32,
    /// Of the longest in the week.
    pub share: f64,
}

#[derive(uniffi::Record)]
pub struct HealthNumbers {
    /// Against the goal of their day.
    pub steps: Option<LatestNumber>,
    pub resting_heart_rate: HealthTrend,
    /// Out of 100.
    pub body_battery: Option<LatestNumber>,
}

#[derive(uniffi::Record)]
pub struct MoreHealthNumbers {
    pub hrv: HealthTrend,
    /// Out of 100.
    pub stress: Option<LatestNumber>,
    /// Against their average of the 30 days before.
    pub active_kcal: Option<LatestNumber>,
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

#[derive(uniffi::Record)]
pub struct Activity {
    pub id: i64,
    pub day: Option<Date>,
    pub sport: Sport,
    /// Garmin's type in words, such as "Trail running".
    pub name: Option<String>,
    pub minutes: Option<u32>,
    /// None for one without a distance.
    pub metres: Option<f64>,
    pub kcal: Option<u32>,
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

const LATEST_ACTIVITIES: u32 = 10;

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

    pub fn health_screen(&self, today: Date) -> Result<HealthScreen, BridgeError> {
        let cards = self.health_cards(today)?;
        let store = self.store();
        let week = garmin::week(&store, today)?;
        let activities = garmin::activities(&store, Some(LATEST_ACTIVITIES))?;
        Ok(HealthScreen {
            cards,
            week: week.into_iter().map(Into::into).collect(),
            more_numbers: garmin::more_numbers(&store, today)?.into(),
            activities: activities.into_iter().map(Into::into).collect(),
            has_fetched_activities: garmin::has_fetched_activities(&store, today)?,
        })
    }

    /// All of them, newest first.
    pub fn activities(&self) -> Result<Vec<Activity>, BridgeError> {
        let activities = garmin::activities(&self.store(), None)?;
        Ok(activities.into_iter().map(Into::into).collect())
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
            times: n.times.map(|(started, ended)| NightTimes {
                started: started.time(),
                ended: ended.time(),
            }),
            minutes: whole(n.minutes),
            nap_minutes: n.nap_minutes.map(whole),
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

impl From<garmin::WeekNight> for WeekNight {
    fn from(n: garmin::WeekNight) -> Self {
        let length = |l: garmin::Length| SleepLength {
            minutes: whole(l.minutes),
            share: l.share,
        };
        Self {
            day: n.day,
            asleep: n.asleep.map(length),
            needed: n.needed.map(length),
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

impl From<garmin::MoreNumbers> for MoreHealthNumbers {
    fn from(n: garmin::MoreNumbers) -> Self {
        Self {
            hrv: n.hrv.into(),
            stress: n.stress.map(Into::into),
            active_kcal: n.active_kcal.map(Into::into),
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

impl From<garmin::Activity> for Activity {
    fn from(a: garmin::Activity) -> Self {
        Self {
            id: a.id,
            day: a.day,
            sport: a.sport.into(),
            name: a.name,
            minutes: a.minutes.map(whole),
            metres: a.metres,
            kcal: a.kcal.map(whole),
        }
    }
}

impl From<garmin::Sport> for Sport {
    fn from(sport: garmin::Sport) -> Self {
        match sport {
            garmin::Sport::Run => Self::Run,
            garmin::Sport::Walk => Self::Walk,
            garmin::Sport::Ride => Self::Ride,
            garmin::Sport::Swim => Self::Swim,
            garmin::Sport::Strength => Self::Strength,
            garmin::Sport::Other => Self::Other,
        }
    }
}
