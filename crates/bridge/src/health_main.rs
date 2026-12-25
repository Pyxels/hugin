//! The main screen of Health: this morning against the user's normal.

use hugin_checkins as checkins;
use hugin_garmin as garmin;
use hugin_health as health;
use hugin_training as training;
use jiff::civil::{Date, DateTime};

use crate::health_activity::{HealthDone, done_on};
use crate::health_history::{
    HealthGap, HealthJudged, HealthMoment, HealthOutside, HealthPoint, HealthScale,
    HealthSleepNeeded, history, known,
};
use crate::plan_actual::PlanGrowth;
use crate::{BridgeError, Hugin};

/// Below the training card, from top to bottom.
#[derive(uniffi::Record)]
pub struct HealthNormal {
    /// Whether anything was ever imported.
    pub has_data: bool,
    /// Until when the watch has sent its data.
    pub watch_until: Option<DateTime>,
    /// "How do you feel?", which is only asked with data. What is missing comes first.
    pub is_check_in_open: bool,
    /// Whether the signal shows after it. Not without last night.
    pub signal_follows: bool,
    /// None before the first night.
    pub main: Option<HealthMain>,
    /// What was done today, in its order.
    pub done: Vec<HealthDone>,
    /// None before noon without a workout.
    pub body_battery: Option<HealthBodyBattery>,
    pub activities: Option<HealthLatestActivity>,
}

#[derive(uniffi::Record)]
pub struct HealthMain {
    /// The day the values are of: today, or the last one with a night.
    pub day: Date,
    /// Why there is no last night. None without a key.
    pub missing: Option<HealthGap>,
    pub values: HealthValues,
    /// None without a night in the last seven.
    pub sleep_needed: Option<HealthSleepNeeded>,
    /// None in the first 28 days, and when it is one of the rows outside.
    pub load: Option<HealthRow>,
    pub growth: Option<PlanGrowth>,
}

#[derive(uniffi::Enum)]
pub enum HealthValues {
    /// The same four, while the check-in is on offer. Nothing says how they are.
    Open { rows: Vec<HealthJudged> },
    /// "5 of 14 nights", with dots and no ranges.
    Learning {
        nights: u32,
        of: u32,
        rows: Vec<HealthDots>,
    },
    /// Four without a value.
    NotWorn {
        rows: Vec<HealthJudged>,
        /// "Up to Wednesday". None before the check-in and without a night before.
        before: Option<HealthBefore>,
    },
    Judged {
        /// In the order they are shown.
        outside: Vec<HealthRow>,
        inside: Vec<HealthJudged>,
        /// The day of the dotted line, one of those of the rows.
        began: Option<Date>,
    },
}

/// A value with where those of the last 14 days lie, from 0 to 1.
#[derive(uniffi::Record)]
pub struct HealthDots {
    pub judged: HealthJudged,
    pub dots: Vec<f64>,
}

/// A value with its last 14 days.
#[derive(uniffi::Record)]
pub struct HealthRow {
    pub judged: HealthJudged,
    pub points: Vec<HealthPoint>,
    /// None without any value.
    pub scale: Option<HealthScale>,
}

#[derive(uniffi::Record)]
pub struct HealthBefore {
    pub day: Date,
    /// Empty for "all in your normal".
    pub outside: Vec<HealthOutside>,
}

#[derive(uniffi::Record)]
pub struct HealthBodyBattery {
    /// Out of 100.
    pub value: u32,
    /// When the watch sent it.
    pub at: Option<DateTime>,
}

/// "Tuesday, 57 min".
#[derive(uniffi::Record)]
pub struct HealthLatestActivity {
    pub day: Date,
    pub minutes: Option<u32>,
    /// Of all there are.
    pub count: u32,
}

#[uniffi::export]
impl Hugin {
    pub fn health_normal(&self, moment: HealthMoment) -> Result<HealthNormal, BridgeError> {
        let HealthMoment { today, now, .. } = moment;
        let store = self.adapted(today)?;
        let past = training::Past::load(&store, today)?;
        let known = known(&store, moment)?;
        let from = health::main_needs_from(&known);
        let history = history(&store, &past, known, from, today)?;
        let done = done_on(&store, &past, today)?;
        let body_battery = garmin::body_battery(&store, today)?;
        let shows = health::body_battery_shows(now, today, !done.is_empty());
        let has_data = garmin::has_data(&store)?;
        Ok(HealthNormal {
            has_data,
            watch_until: known.watch_until,
            is_check_in_open: known.is_check_in_open && has_data,
            signal_follows: checkins::signal(&store, today)?.is_some(),
            main: health::main_screen(&history).map(Into::into),
            done,
            body_battery: body_battery
                .filter(|_| shows)
                .map(|value| HealthBodyBattery {
                    value: u32::try_from(value).unwrap_or_default(),
                    at: known.watch_until,
                }),
            activities: past.latest().map(|(count, latest)| HealthLatestActivity {
                day: latest.day,
                minutes: latest.minutes(),
                count,
            }),
        })
    }
}

impl From<health::Main> for HealthMain {
    fn from(main: health::Main) -> Self {
        Self {
            day: main.day,
            missing: main.missing.map(Into::into),
            values: main.values.into(),
            sleep_needed: main.sleep_needed.map(Into::into),
            load: main.load.map(Into::into),
            growth: main.growth.map(Into::into),
        }
    }
}

impl From<health::Values> for HealthValues {
    fn from(values: health::Values) -> Self {
        let judged = |rows: Vec<health::Judged>| rows.into_iter().map(Into::into).collect();
        let drawn = |rows: Vec<health::Row>| rows.into_iter().map(Into::into).collect();
        match values {
            health::Values::Open(rows) => Self::Open { rows: judged(rows) },
            health::Values::Learning { nights, of, rows } => Self::Learning {
                nights,
                of,
                rows: rows
                    .into_iter()
                    .map(|row| HealthDots {
                        judged: row.judged.into(),
                        dots: row.dots,
                    })
                    .collect(),
            },
            health::Values::NotWorn { rows, before } => Self::NotWorn {
                rows: judged(rows),
                before: before.map(|before| HealthBefore {
                    day: before.day,
                    outside: before.outside.into_iter().map(Into::into).collect(),
                }),
            },
            health::Values::Judged {
                outside,
                inside,
                began,
            } => Self::Judged {
                outside: drawn(outside),
                inside: judged(inside),
                began,
            },
        }
    }
}

impl From<health::Row> for HealthRow {
    fn from(row: health::Row) -> Self {
        Self {
            judged: row.judged.into(),
            points: row.points.into_iter().map(Into::into).collect(),
            scale: row.scale.map(Into::into),
        }
    }
}

same_variants!(health::Growth => PlanGrowth: Steady Rising TooFast);
