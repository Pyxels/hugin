//! What to fetch next, and whether to.

use hugin_store::metric;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::{Failure, Status};

/// Fetched again by every sync, because past days change.
const SYNC_DAYS: i32 = 14;

/// How far the import looks beyond the oldest data.
const YEARS_WITHOUT_DATA: i32 = 2;

const HOUR: i64 = 3_600_000;
const HALF_HOUR: i64 = HOUR / 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Daily,
    Sleep,
    Hrv,
    Activities,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Daily, Self::Sleep, Self::Hrv, Self::Activities];

    /// How it is stored.
    pub fn name(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Sleep => "sleep",
            Self::Hrv => "hrv",
            Self::Activities => "activities",
        }
    }

    /// The keys it publishes.
    pub fn metrics(self) -> &'static [&'static str] {
        match self {
            Self::Daily => &[
                metric::STEPS,
                metric::FLOORS,
                metric::RESTING_HEART_RATE,
                metric::STRESS,
                metric::BODY_BATTERY,
                metric::BODY_BATTERY_HIGHEST,
                metric::ACTIVE_KCAL,
                metric::TOTAL_KCAL,
                metric::INTENSITY_MINUTES,
            ],
            Self::Sleep => &[metric::SLEEP_MINUTES, metric::SLEEP_SCORE],
            Self::Hrv => &[metric::HRV, metric::HRV_LOW, metric::HRV_HIGH],
            Self::Activities => &[metric::WORKOUT],
        }
    }

    /// The most days one request may ask for. Activities have no limit, but come in pages.
    fn max_days(self) -> i32 {
        match self {
            Self::Sleep => 31,
            // A whole year can be more than the 1 MiB Garmin manages to answer.
            Self::Daily => 180,
            Self::Hrv | Self::Activities => 365,
        }
    }
}

/// Days, both ends included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Range {
    pub from: Date,
    pub to: Date,
}

impl Range {
    fn back_from(to: Date, days: i32) -> Self {
        let from = to.saturating_sub((days - 1).days());
        Self { from, to }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trigger {
    Button,
    /// The user was in the Garmin Connect app, which may have synced with the watch.
    BackFromConnect,
    AppOpened,
    /// The schedule, which keeps the chosen interval itself.
    Background,
}

/// Fails when Garmin did not answer within the last hour, so that opening the app or coming back to
/// it does not ask again, not even for the import.
pub(crate) fn is_due(status: &Status, trigger: Trigger, now: i64) -> Result<bool, Failure> {
    if trigger == Trigger::Button {
        return Ok(true);
    }
    if status.key_rejected {
        return Ok(false);
    }
    // The schedule can come early, and starts anew when the interval is changed.
    if trigger == Trigger::Background {
        return Ok(!is_recent(status.synced_at, HALF_HOUR, now));
    }
    if is_recent(status.unanswered_at, HOUR, now) {
        return Err(Failure::NotAnswering);
    }
    Ok(trigger == Trigger::BackFromConnect || !is_recent(status.synced_at, HOUR, now))
}

/// An instant in the future means the phone's clock was changed.
fn is_recent(at: Option<i64>, limit: i64, now: i64) -> bool {
    at.is_some_and(|at| (0..=limit).contains(&(now - at)))
}

/// The last two weeks, or after a longer break everything that may have changed since.
pub(crate) fn sync_range(today: Date, synced: Option<Date>) -> Range {
    let recent = Range::back_from(today, SYNC_DAYS);
    match synced {
        Some(day) if day < recent.from => Range {
            from: Range::back_from(day, SYNC_DAYS).from,
            to: today,
        },
        _ => recent,
    }
}

/// The requests that fetch a range, newest first. Activities stay whole, because only a whole
/// range shows which ones are gone.
pub(crate) fn requests(kind: Kind, range: Range) -> Vec<Range> {
    if kind == Kind::Activities {
        return vec![range];
    }
    let mut parts = Vec::new();
    let mut to = range.to;
    while to >= range.from {
        let part = Range::back_from(to, kind.max_days());
        parts.push(Range {
            from: part.from.max(range.from),
            to,
        });
        to = part.from.saturating_sub(1.day());
    }
    parts
}

/// The next step of the import, given the oldest day `reached` of each kind and the oldest day
/// with data of any. The kind that is furthest behind comes first, so that all go back together.
/// None when the import has not begun or is done.
pub(crate) fn next_import(
    reached: &[(Kind, Date)],
    oldest_data: Option<Date>,
    today: Date,
) -> Option<(Kind, Range)> {
    let end = oldest_data
        .unwrap_or(today)
        .saturating_sub(YEARS_WITHOUT_DATA.years());
    let (kind, day) = reached
        .iter()
        .copied()
        .filter(|(_, day)| *day > end)
        .min_by_key(|(_, day)| std::cmp::Reverse(*day))?;
    let to = day.saturating_sub(1.day());
    Some((kind, Range::back_from(to, kind.max_days())))
}
