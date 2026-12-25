//! What the last nights were short of the sleep Garmin says was needed.

use jiff::civil::Date;

use crate::history::{before, days};
use crate::{Gap, History};

const NIGHTS: u32 = 7;

/// How much less than needed, below 0 for more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Short {
    pub minutes: i64,
    /// Of the longest bar it is drawn with, below 0 as well.
    pub share: f64,
}

/// Over 7 nights, more sleep counts against less.
#[derive(Debug, Clone, PartialEq)]
pub struct SleepNeeded {
    /// Below 0 it was more than needed.
    pub minutes: i64,
    /// "6 of 7 nights".
    pub nights: u32,
    pub of: u32,
    /// Whether the first night of all is one of them: "5 nights so far".
    pub is_beginning: bool,
    /// Whether a nap is part of its nights.
    pub has_nap: bool,
    /// One for each night.
    pub bars: Vec<NeedBar>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeedBar {
    pub day: Date,
    /// None without the night or its need.
    pub short: Option<Short>,
    pub gap: Option<Gap>,
}

/// The 7 nights up to `until`. None without any of them.
pub(crate) fn sleep_needed(history: &History, until: Date) -> Option<SleepNeeded> {
    let first = before(until, NIGHTS as i32 - 1);
    let bars = need_bars(history, first, until);
    let short: Vec<_> = bars.iter().filter_map(|bar| bar.short).collect();
    if short.is_empty() {
        return None;
    }
    let counted = bars.iter().filter(|bar| bar.short.is_some());
    let mut nights = counted.filter_map(|bar| history.night(bar.day));
    Some(SleepNeeded {
        minutes: short.iter().map(|short| short.minutes).sum(),
        nights: short.len() as u32,
        of: NIGHTS,
        is_beginning: history.known.first_night > Some(first),
        has_nap: nights.any(|night| night.nap.is_some()),
        bars,
    })
}

pub(crate) fn need_bars(history: &History, from: Date, to: Date) -> Vec<NeedBar> {
    let bar = |day| NeedBar {
        day,
        short: history.night(day).and_then(|night| {
            let minutes = night.short()?;
            Some(Short {
                minutes,
                share: 0.0,
            })
        }),
        gap: history.gap(day),
    };
    let mut bars: Vec<_> = days(from, to).map(bar).collect();
    scale(bars.iter_mut().filter_map(|bar| bar.short.as_mut()));
    bars
}

pub(crate) fn scale<'a>(shorts: impl Iterator<Item = &'a mut Short>) {
    let shorts: Vec<_> = shorts.collect();
    let most = shorts.iter().map(|short| short.minutes.abs()).max();
    let most = most.unwrap_or(0).max(1) as f64;
    for short in shorts {
        short.share = short.minutes as f64 / most;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, ago, from, night, only};
    use crate::{Measure, Night};

    /// Nights some days ago with their minutes, naps and need.
    fn needed(nights: &[(i32, i64, i64, Option<i64>)]) -> Option<SleepNeeded> {
        let readings = nights
            .iter()
            .map(|(days, asleep, ..)| (*days, from(360.0, *asleep as f64)));
        let mut history = only(Measure::Sleep, readings.collect());
        let nights = nights.iter().map(|(days, asleep, nap, needed)| Night {
            nap: Some(*nap).filter(|nap| *nap > 0),
            needed: *needed,
            ..night(ago(*days), 23, 7, *asleep)
        });
        history.nights = nights.collect();
        history.nights.sort_by_key(|night| night.day);
        sleep_needed(&history, TODAY)
    }

    #[test]
    fn sleep_needed_leaves_out_missing_nights() {
        let need = Some(480);
        // Each night: days ago, asleep, nap, need. Then minutes, nights, has a nap.
        for (nights, expected) in [
            (vec![(0, 420, 0, need)], Some((60, 1, false))),
            (
                vec![(1, 420, 0, need), (0, 510, 0, need)],
                Some((30, 2, false)),
            ),
            (
                vec![(1, 500, 0, need), (0, 510, 0, need)],
                Some((-50, 2, false)),
            ),
            (
                vec![(1, 420, 25, need), (0, 480, 0, need)],
                Some((35, 2, true)),
            ),
            // Garmin gave no need for the first, and the eighth is too old.
            (
                vec![(1, 300, 0, None), (0, 420, 0, need)],
                Some((60, 1, false)),
            ),
            (
                vec![(1, 300, 25, None), (0, 420, 0, need)],
                Some((60, 1, false)),
            ),
            (
                vec![(7, 60, 0, need), (6, 420, 0, need)],
                Some((60, 1, false)),
            ),
            (vec![(7, 60, 0, need)], None),
            (vec![(0, 60, 0, None)], None),
            (vec![], None),
        ] {
            let found = needed(&nights).map(|n| (n.minutes, n.nights, n.has_nap));
            assert_eq!(found, expected, "{nights:?}");
        }
    }

    #[test]
    fn each_night_has_its_bar_and_the_first_ones_say_so() {
        let found = needed(&[(3, 420, 0, Some(480)), (0, 510, 0, Some(480))]).unwrap();
        assert!(found.is_beginning);
        let shares: Vec<_> = found
            .bars
            .iter()
            .map(|b| b.short.map(|s| s.share))
            .collect();
        let (short, more) = (Some(1.0), Some(-0.5));
        assert_eq!(shares, [None, None, None, short, None, None, more]);
        let gaps: Vec<_> = found.bars.iter().map(|b| b.gap).collect();
        let off = Some(Gap::NotWorn);
        assert_eq!(gaps, [None, None, None, None, off, off, None]);
        let week = (0..8).map(|n| (n, 480, 0, Some(480))).collect::<Vec<_>>();
        let found = needed(&week).unwrap();
        assert_eq!(
            (found.is_beginning, found.nights, found.minutes),
            (false, 7, 0)
        );
    }
}
