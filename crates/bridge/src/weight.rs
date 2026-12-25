//! Body weight on Today, the weight screen and the entry sheet.

use hugin_nutrition::pace;
use hugin_nutrition::weight::{self, WeightError};
use jiff::civil::Date;
use uuid::Uuid;

use crate::food_and_weight::WeightPace;
use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct WeightCard {
    pub trend_kg: f64,
    pub weekly_change_kg: Option<f64>,
    pub pace: WeightPace,
    pub sparkline: ChartLine,
}

#[derive(uniffi::Record)]
pub struct WeightScreen {
    pub trend_kg: f64,
    pub weekly_change_kg: Option<f64>,
    pub chart: WeightChart,
    /// Newest first.
    pub entries: Vec<WeightEntry>,
}

#[derive(uniffi::Record)]
pub struct WeightForm {
    pub kg: Option<f64>,
    pub logged: bool,
}

#[derive(uniffi::Record)]
pub struct WeightEntry {
    pub day: Date,
    pub kg: f64,
}

#[derive(uniffi::Record)]
pub struct WeightChart {
    pub start: Date,
    pub end: Date,
    pub trend: ChartLine,
    pub entries: Vec<ChartDot>,
}

/// Evenly spaced values, and the ends of their scale.
#[derive(uniffi::Record)]
pub struct ChartLine {
    pub values: Vec<f64>,
    pub low: f64,
    pub high: f64,
}

/// A single value at a position of a [`ChartLine`].
#[derive(uniffi::Record)]
pub struct ChartDot {
    pub index: u32,
    pub value: f64,
}

#[derive(uniffi::Enum)]
pub enum WeightRange {
    Month,
    ThreeMonths,
    Year,
    All,
}

/// The next weight 0.1 kg up or down, None past the limits. Reads no data, so the entry sheet
/// calls it directly.
#[uniffi::export]
pub fn step_weight(kg: f64, up: bool) -> Option<f64> {
    weight::step(kg, up)
}

#[uniffi::export]
impl Hugin {
    /// None without entries.
    pub fn weight_card(&self, today: Date) -> Result<Option<WeightCard>, BridgeError> {
        let store = self.store();
        let Some(s) = weight::summary(&store, today)? else {
            return Ok(None);
        };
        Ok(Some(WeightCard {
            trend_kg: s.trend_kg,
            weekly_change_kg: s.pace.kg(),
            pace: pace::read(&store, today)?.into(),
            sparkline: s.sparkline.into(),
        }))
    }

    /// None without entries.
    pub fn weight_screen(
        &self,
        range: WeightRange,
        today: Date,
    ) -> Result<Option<WeightScreen>, BridgeError> {
        let history = weight::history(&self.store(), range.into(), today)?;
        Ok(history.map(|h| WeightScreen {
            trend_kg: h.trend_kg,
            weekly_change_kg: h.pace.kg(),
            chart: h.chart.into(),
            entries: h.entries.into_iter().map(Into::into).collect(),
        }))
    }

    pub fn weight_form(&self, day: Date) -> Result<WeightForm, BridgeError> {
        Ok(weight::form(&self.store(), day)?.into())
    }

    pub fn save_weight(&self, day: Date, kg: f64, today: Date) -> Result<(), BridgeError> {
        Ok(weight::save(
            &self.store(),
            Uuid::now_v7(),
            now(),
            today,
            day,
            kg,
        )?)
    }

    /// Changes the entry of the day `from` and moves it to `day`. Fails with `WeightDayTaken` when
    /// that has another, unless it `replaces` it.
    pub fn change_weight(
        &self,
        from: Date,
        day: Date,
        kg: f64,
        replaces: bool,
        today: Date,
    ) -> Result<(), BridgeError> {
        let (store, id) = (self.store(), Uuid::now_v7());
        let entry = weight::Entry { day, kg };
        Ok(weight::change(
            &store,
            id,
            now(),
            today,
            from,
            entry,
            replaces,
        )?)
    }

    pub fn delete_weight(&self, day: Date) -> Result<(), BridgeError> {
        Ok(weight::delete(&self.store(), now(), day)?)
    }
}

impl From<WeightError> for BridgeError {
    fn from(e: WeightError) -> Self {
        match e {
            WeightError::Sqlite(e) => Self::Store(e.to_string()),
            WeightError::OutOfRange => Self::WeightOutOfRange,
            WeightError::FutureDay => Self::FutureDay,
            WeightError::DayTaken { kg } => Self::WeightDayTaken { kg },
        }
    }
}

same_variants!(WeightRange => weight::Range: Month ThreeMonths Year All);

impl From<weight::Form> for WeightForm {
    fn from(form: weight::Form) -> Self {
        Self {
            kg: form.kg,
            logged: form.logged,
        }
    }
}

impl From<weight::Entry> for WeightEntry {
    fn from(entry: weight::Entry) -> Self {
        Self {
            day: entry.day,
            kg: entry.kg,
        }
    }
}

impl From<weight::Chart> for WeightChart {
    fn from(chart: weight::Chart) -> Self {
        let dot = |d: weight::Dot| ChartDot {
            index: d.index,
            value: d.kg,
        };
        Self {
            start: chart.start,
            end: chart.end,
            trend: chart.trend.into(),
            entries: chart.dots.into_iter().map(dot).collect(),
        }
    }
}

impl From<weight::Line> for ChartLine {
    fn from(line: weight::Line) -> Self {
        Self {
            values: line.values,
            low: line.low,
            high: line.high,
        }
    }
}
