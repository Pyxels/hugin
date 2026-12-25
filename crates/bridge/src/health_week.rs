//! Training and recovery: a week day by day, and the last four as rows.

use hugin_health as health;
use hugin_training as training;
use jiff::civil::Date;

use crate::checkins::SignalLevel;
use crate::health_history::{
    HealthGap, HealthMeasure, HealthMoment, HealthPoint, HealthRange, HealthScale, HealthShort,
    HealthSide, history, known,
};
use crate::plan::PlanWorkoutKind;
use crate::plan_actual::PlanGrowth;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct HealthWeek {
    pub monday: Date,
    /// From Monday to Sunday.
    pub days: Vec<HealthWeekDay>,
    /// None without any value.
    pub hrv_scale: Option<HealthScale>,
    pub heart_rate_scale: Option<HealthScale>,
    /// The last ones of the week.
    pub hrv_normal: Option<HealthRange>,
    pub heart_rate_normal: Option<HealthRange>,
    /// Garmin's training load of all its activities.
    pub load: Option<f64>,
    /// What all its nights were short of the sleep needed, below 0 for more.
    pub short: Option<i64>,
    /// "Load steady", at its end or today.
    pub growth: Option<PlanGrowth>,
    /// "HRV low on Friday".
    pub outside: Vec<HealthOutsideDays>,
    pub has_before: bool,
    pub has_after: bool,
    /// The last four weeks up to today, whichever week this is.
    pub weeks: Vec<HealthWeekRow>,
}

#[derive(uniffi::Record)]
pub struct HealthWeekDay {
    pub day: Date,
    pub training: HealthDayLoad,
    /// Minutes without naps.
    pub sleep: Option<f64>,
    pub short: Option<HealthShort>,
    pub hrv: HealthPoint,
    pub heart_rate: HealthPoint,
    /// None without a finished check-in or without the night.
    pub signal: Option<SignalLevel>,
    /// Why there is no night. A cross if the watch was not worn.
    pub gap: Option<HealthGap>,
}

/// The shares are of the highest day beside it.
#[derive(uniffi::Record)]
pub struct HealthDayLoad {
    pub day: Date,
    /// From the ground up.
    pub parts: Vec<HealthLoadPart>,
    /// None if Garmin gave none.
    pub load: Option<f64>,
    pub share: f64,
    /// Whether it is known that nothing was done.
    pub is_rest: bool,
}

#[derive(uniffi::Record)]
pub struct HealthLoadPart {
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    pub load: Option<f64>,
    pub share: f64,
}

#[derive(uniffi::Record)]
pub struct HealthOutsideDays {
    pub measure: HealthMeasure,
    pub side: HealthSide,
    pub days: Vec<Date>,
}

#[derive(uniffi::Record)]
pub struct HealthWeekRow {
    pub monday: Date,
    pub load: Option<f64>,
    /// Of the highest of the four.
    pub load_share: f64,
    /// The averages of its nights, sleep in minutes without naps.
    pub sleep: Option<f64>,
    pub hrv: Option<f64>,
    /// "6 of 7": how many of the signals were green.
    pub good: u32,
    pub signals: u32,
}

#[uniffi::export]
impl Hugin {
    /// The week `day` is in.
    pub fn health_week(&self, day: Date, moment: HealthMoment) -> Result<HealthWeek, BridgeError> {
        let store = self.adapted(moment.today)?;
        let past = training::Past::load(&store, moment.today)?;
        let known = known(&store, moment)?;
        let from = health::Week::needs_from(day, moment.today);
        let history = history(&store, &past, known, from, moment.today)?;
        let week = health::week(&history, day);
        let mondays: Vec<_> = week.weeks.iter().map(|row| row.monday).collect();
        let rows = week.weeks.into_iter().zip(past.week_loads(&mondays));
        let days = week.days.into_iter().zip(past.week(day));
        Ok(HealthWeek {
            monday: week.monday,
            days: days
                .map(|(day, training)| HealthWeekDay {
                    day: day.day,
                    training: training.into(),
                    sleep: day.sleep,
                    short: day.short.map(Into::into),
                    hrv: day.hrv.into(),
                    heart_rate: day.heart_rate.into(),
                    signal: day.level.map(Into::into),
                    gap: day.gap.map(Into::into),
                })
                .collect(),
            hrv_scale: week.hrv_scale.map(Into::into),
            heart_rate_scale: week.heart_rate_scale.map(Into::into),
            hrv_normal: week.hrv_normal.map(Into::into),
            heart_rate_normal: week.heart_rate_normal.map(Into::into),
            load: past.week_load(day),
            short: week.short,
            growth: week.growth.map(Into::into),
            outside: week
                .outside
                .into_iter()
                .map(|outside| HealthOutsideDays {
                    measure: outside.measure.into(),
                    side: outside.side.into(),
                    days: outside.days,
                })
                .collect(),
            has_before: week.has_before,
            has_after: week.has_after,
            weeks: rows
                .map(|(row, load)| HealthWeekRow {
                    monday: row.monday,
                    load: load.load,
                    load_share: load.share,
                    sleep: row.sleep,
                    hrv: row.hrv,
                    good: row.good,
                    signals: row.signals,
                })
                .collect(),
        })
    }
}

same_variants!(health::Level => SignalLevel: Green Amber Red);

impl From<training::DayLoad> for HealthDayLoad {
    fn from(day: training::DayLoad) -> Self {
        let parts = day.parts.into_iter();
        Self {
            day: day.day,
            parts: parts
                .map(|part| HealthLoadPart {
                    kind: part.kind.into(),
                    is_hard: part.is_hard,
                    load: part.load,
                    share: part.share,
                })
                .collect(),
            load: day.load,
            share: day.share,
            is_rest: day.is_rest,
        }
    }
}
