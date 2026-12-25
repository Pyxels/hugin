//! Health: the mornings against what is normal for the user. It has no tables: `bridge` passes in
//! what the modules know, with the ranges of `checkins` and `training`, for it has no limits of its
//! own.

mod after;
mod chart;
#[cfg(test)]
mod fixture;
mod history;
mod main_screen;
mod needed;
mod night;
mod story;
mod value;
mod week;

pub use after::After;
pub use chart::{Gauge, Scale};
pub use history::{Day, Gap, History, Judged, Known, Point, Streak};
pub use main_screen::{
    Before, Dots, Main, Row, Values, body_battery_shows, main_needs_from, main_screen,
};
pub use needed::{NeedBar, Short, SleepNeeded};
pub use night::{BedBar, BedTimes, Middle, Night, NightBar, NightPage, Stage, StageRow, night};
pub use story::{MorningAfter, Story, story};
pub use value::{Chart, Span, TimeOutside, ValuePage, WeekPoint, value};
pub use week::{OutsideInWeek, RecoveryDay, Week, WeekRow, week};

/// In the order of the rows on Health.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// The last 7 days as a factor of the usual week.
    Load,
    /// In milliseconds.
    Hrv,
    RestingHeartRate,
    /// Minutes without naps.
    Sleep,
    SleepScore,
    /// The highest of the day.
    BodyBattery,
}

impl Measure {
    pub const ALL: [Self; 6] = [
        Self::Load,
        Self::Hrv,
        Self::RestingHeartRate,
        Self::Sleep,
        Self::SleepScore,
        Self::BodyBattery,
    ];

    /// As it is shown.
    fn round(self, value: f64) -> f64 {
        match self {
            Self::Load => (value * 100.0).round() / 100.0,
            _ => value.round(),
        }
    }
}

/// Both ends belong to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub low: Option<f64>,
    pub high: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Low,
    High,
}

/// A value of a day with the range it had then.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub value: Option<f64>,
    /// None while it is not known.
    pub normal: Option<Range>,
    /// The median of the days before. None with too few of them, and for the load, which is a
    /// factor of the usual already.
    pub usual: Option<f64>,
}

impl Reading {
    fn outside(&self) -> Option<Side> {
        let (value, normal) = (self.value?, self.normal?);
        if normal.low.is_some_and(|low| value < low) {
            Some(Side::Low)
        } else if normal.high.is_some_and(|high| value > high) {
            Some(Side::High)
        } else {
            None
        }
    }
}

/// The signal of a morning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Green,
    Amber,
    Red,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Growth {
    Steady,
    Rising,
    TooFast,
}

/// The hardest workout of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Rest,
    Easy,
    Hard,
    Long,
}

/// The median. None without values.
fn median(values: &[f64]) -> Option<f64> {
    quantile(values, 0.5)
}

/// Between the two values next to it, by its distance to them.
fn quantile(values: &[f64], share: f64) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = share * sorted.len().checked_sub(1)? as f64;
    let (below, above) = (sorted[at.floor() as usize], sorted[at.ceil() as usize]);
    Some(below + (above - below) * at.fract())
}

fn average(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values
        .into_iter()
        .fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    (count > 0).then(|| sum / f64::from(count))
}
