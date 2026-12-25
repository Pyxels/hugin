//! A value over four weeks, three months or a year.

use hugin_health as health;
use hugin_training as training;
use jiff::civil::Date;

use crate::health_history::{
    HealthGauge, HealthJudged, HealthMeasure, HealthMoment, HealthPoint, HealthRange, HealthScale,
    HealthShort, HealthSide, HealthSleepNeeded, history, known,
};
use crate::plan_actual::PlanGrowth;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Enum)]
pub enum HealthSpan {
    FourWeeks,
    ThreeMonths,
    Year,
}

#[derive(uniffi::Record)]
pub struct HealthValuePage {
    /// The last value, with what is usual and normal then. None without any in the span.
    pub latest: Option<HealthJudged>,
    pub chart: HealthChart,
    /// None without any value.
    pub scale: Option<HealthScale>,
    /// From the lowest to the highest value shown.
    pub reach: Option<HealthScale>,
    /// Of the days shown, over a year of the last four weeks.
    pub average: Option<f64>,
    /// Over a year: of the same four weeks a year ago.
    pub year_ago: Option<f64>,
    /// How much more than a year ago, less below 0.
    pub change: Option<f64>,
    /// For sleep: the average need, of the same days as `average`.
    pub needed: Option<f64>,
    /// For sleep: of the last 7 nights.
    pub sleep_needed: Option<HealthSleepNeeded>,
    /// The newest first.
    pub outside: Vec<HealthTimeOutside>,
    pub days_outside: u32,
    /// Over the last three months. Empty for the load, and before there are enough mornings.
    pub after: Vec<HealthAfter>,
}

#[derive(uniffi::Enum)]
pub enum HealthChart {
    /// Every day.
    Days { points: Vec<HealthPoint> },
    /// The average of each week.
    Weeks {
        weeks: Vec<HealthWeekPoint>,
        /// Those of the year before, one for each week. Empty if there is none.
        year_before: Vec<Option<f64>>,
    },
}

#[derive(uniffi::Record)]
pub struct HealthWeekPoint {
    pub monday: Date,
    pub value: Option<f64>,
    pub normal: Option<HealthRange>,
    /// For sleep: what a night was short on average.
    pub short: Option<HealthShort>,
}

/// "1 to 4 March: load too fast, 3 short nights".
#[derive(uniffi::Record)]
pub struct HealthTimeOutside {
    /// The day it opens.
    pub first: Date,
    pub last: Date,
    /// Those with a value.
    pub days: u32,
    pub side: HealthSide,
    /// Also of the evening before it.
    pub tags: Vec<String>,
    /// None if it was steady, and on the page of the load.
    pub load: Option<PlanGrowth>,
    /// 0 on the page of sleep.
    pub short_nights: u32,
}

/// The average of the mornings after a day with this as its hardest workout.
#[derive(uniffi::Record)]
pub struct HealthAfter {
    pub effort: HealthEffort,
    pub mornings: u32,
    pub average: f64,
    /// Against what is normal now.
    pub gauge: Option<HealthGauge>,
}

#[derive(uniffi::Enum)]
pub enum HealthEffort {
    Rest,
    Easy,
    Hard,
    Long,
}

#[uniffi::export]
impl Hugin {
    pub fn health_value(
        &self,
        measure: HealthMeasure,
        span: HealthSpan,
        moment: HealthMoment,
    ) -> Result<HealthValuePage, BridgeError> {
        let store = self.adapted(moment.today)?;
        let past = training::Past::load(&store, moment.today)?;
        let known = known(&store, moment)?;
        let span = health::Span::from(span);
        let from = span.needs_from(known.until());
        let history = history(&store, &past, known, from, moment.today)?;
        Ok(health::value(&history, measure.into(), span).into())
    }
}

same_variants!(HealthSpan => health::Span: FourWeeks ThreeMonths Year);
same_variants!(health::Effort => HealthEffort: Rest Easy Hard Long);

impl From<health::ValuePage> for HealthValuePage {
    fn from(page: health::ValuePage) -> Self {
        Self {
            latest: page.latest.map(Into::into),
            chart: page.chart.into(),
            scale: page.scale.map(Into::into),
            reach: page.reach.map(Into::into),
            average: page.average,
            year_ago: page.year_ago,
            change: page.change,
            needed: page.needed,
            sleep_needed: page.sleep_needed.map(Into::into),
            outside: page.outside.into_iter().map(Into::into).collect(),
            days_outside: page.days_outside,
            after: page.after.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<health::Chart> for HealthChart {
    fn from(chart: health::Chart) -> Self {
        match chart {
            health::Chart::Days(points) => Self::Days {
                points: points.into_iter().map(Into::into).collect(),
            },
            health::Chart::Weeks { weeks, year_before } => Self::Weeks {
                weeks: weeks
                    .into_iter()
                    .map(|week| HealthWeekPoint {
                        monday: week.monday,
                        value: week.value,
                        normal: week.normal.map(Into::into),
                        short: week.short.map(Into::into),
                    })
                    .collect(),
                year_before,
            },
        }
    }
}

impl From<health::TimeOutside> for HealthTimeOutside {
    fn from(time: health::TimeOutside) -> Self {
        Self {
            first: time.first,
            last: time.last,
            days: time.days,
            side: time.side.into(),
            tags: time.tags,
            load: time.load.map(Into::into),
            short_nights: time.short_nights,
        }
    }
}

impl From<health::After> for HealthAfter {
    fn from(after: health::After) -> Self {
        Self {
            effort: after.effort.into(),
            mornings: after.mornings,
            average: after.average,
            gauge: after.gauge.map(Into::into),
        }
    }
}
