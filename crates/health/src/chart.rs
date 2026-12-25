//! Where values are drawn.

use crate::{Measure, Point, Range};

/// A short bar with the normal range and the value on it, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gauge {
    pub from: f64,
    pub to: f64,
    /// None without a value.
    pub at: Option<f64>,
}

/// Where a range with two ends has them.
const LOW_AT: f64 = 0.25;
const HIGH_AT: f64 = 0.75;

impl Gauge {
    /// None without a range.
    pub(crate) fn new(measure: Measure, value: Option<f64>, normal: Option<Range>) -> Option<Self> {
        let normal = normal?;
        let (from, to, at): (f64, f64, Box<dyn Fn(f64) -> f64>) = match (normal.low, normal.high) {
            (Some(low), Some(high)) => return Some(Self::between(value, low, high)),
            (Some(low), None) => {
                // From its lower end to what is about the best there is.
                let reach = match measure {
                    Measure::Sleep => 240.0,
                    _ => 100.0 - low,
                };
                let at = move |value: f64| LOW_AT + (1.0 - LOW_AT) * (value - low) / reach;
                (LOW_AT, 1.0, Box::new(at))
            }
            (None, Some(high)) => {
                let reach = match measure {
                    Measure::Load => high,
                    _ => 20.0,
                };
                let at = move |value: f64| HIGH_AT - HIGH_AT * (high - value) / reach;
                (0.0, HIGH_AT, Box::new(at))
            }
            (None, None) => return None,
        };
        Some(Self {
            from,
            to,
            at: value.map(|value| at(value).clamp(0.0, 1.0)),
        })
    }

    pub(crate) fn between(value: Option<f64>, low: f64, high: f64) -> Self {
        let width = (high - low).max(1.0);
        let at = |value: f64| LOW_AT + (HIGH_AT - LOW_AT) * (value - low) / width;
        Self {
            from: LOW_AT,
            to: HIGH_AT,
            at: value.map(|value| at(value).clamp(0.0, 1.0)),
        }
    }
}

/// What a chart spans: every value and every end of a range. An open end of a range goes to the
/// edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub low: f64,
    pub high: f64,
}

impl Scale {
    /// None without any value.
    pub(crate) fn of(values: impl IntoIterator<Item = f64>) -> Option<Self> {
        values.into_iter().fold(None, |scale, value| {
            let scale = scale.unwrap_or(Self {
                low: value,
                high: value,
            });
            Some(Self {
                low: scale.low.min(value),
                high: scale.high.max(value),
            })
        })
    }

    pub(crate) fn of_points(points: &[Point]) -> Option<Self> {
        points.iter().find(|point| point.value.is_some())?;
        Self::of(points.iter().flat_map(|p| ends(p.value, p.normal)))
    }

    /// Where a value lies, from 0 to 1.
    pub(crate) fn share(&self, value: f64) -> f64 {
        (value - self.low) / (self.high - self.low).max(1.0)
    }
}

pub(crate) fn ends(value: Option<f64>, normal: Option<Range>) -> impl Iterator<Item = f64> {
    let normal = normal.into_iter().flat_map(|range| [range.low, range.high]);
    value.into_iter().chain(normal.flatten())
}
