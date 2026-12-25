//! One day as it went: the night, the values of the morning and the morning after.

use jiff::civil::Date;

use crate::history::before;
use crate::{Gap, History, Judged, Level, Measure, Night, Side};

/// Beside it is what the check-ins and the training of the day say.
#[derive(Debug, PartialEq)]
pub struct Story {
    pub day: Date,
    pub night: Option<Night>,
    /// Why there is no night.
    pub gap: Option<Gap>,
    /// Beside sleep, which the night has. Empty without the night.
    pub values: Vec<Judged>,
    /// None for today and while the next night is not here.
    pub after: Option<MorningAfter>,
    pub has_after: bool,
}

#[derive(Debug, PartialEq)]
pub struct MorningAfter {
    pub day: Date,
    /// Why there is no night. Then all else is empty.
    pub gap: Option<Gap>,
    pub hrv: Judged,
    pub heart_rate: Judged,
    /// Empty if all is normal, and while nothing is said about it.
    pub outside: Vec<(Measure, Side)>,
    /// Whether its check-in is on offer, so that nothing is said about it yet.
    pub is_open: bool,
    /// None without a finished check-in.
    pub level: Option<Level>,
}

/// `history` holds the day before `day` to the day after it at least.
pub fn story(history: &History, day: Date) -> Story {
    let night = history.night(day).copied();
    let values = [
        Measure::Hrv,
        Measure::RestingHeartRate,
        Measure::BodyBattery,
    ];
    let next = before(day, -1);
    let gap = history.gap(next);
    let is_here = history.has_night(next) || gap == Some(Gap::NotWorn);
    Story {
        day,
        night,
        gap: history.gap(day),
        values: if history.has_night(day) {
            values.map(|measure| history.judged(measure, day)).into()
        } else {
            Vec::new()
        },
        after: is_here.then(|| MorningAfter {
            day: next,
            gap,
            hrv: history.judged(Measure::Hrv, next),
            heart_rate: history.judged(Measure::RestingHeartRate, next),
            outside: history.all_outside(next),
            is_open: history.is_hidden(next),
            level: history.day(next).and_then(|day| day.level),
        }),
        has_after: day < history.known.today,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ago, hrv, night, only};

    #[test]
    fn a_day_knows_how_long_a_value_had_been_outside() {
        let history = only(Measure::Hrv, (0..3).map(|n| (n, hrv(40.0))).collect());
        for (days_ago, days) in [(2, 1), (1, 2), (0, 3)] {
            let story = story(&history, ago(days_ago));
            let streak = story.values[0].streak;
            assert_eq!(streak.map(|s| s.days), Some(days), "{days_ago}");
            let after = story.after.and_then(|after| after.hrv.streak);
            let expected = (days_ago > 0).then_some(days + 1);
            assert_eq!(after.map(|s| s.days), expected, "{days_ago}");
        }
    }

    #[test]
    fn a_day_ends_with_the_morning_after() {
        // Three days ago the watch was not worn, and today the HRV is low.
        let readings = [(5, 60.0), (4, 60.0), (2, 60.0), (1, 60.0), (0, 50.0)];
        let readings = readings.map(|(days, value)| (days, hrv(value)));
        let mut history = only(Measure::Hrv, readings.into());
        history.nights = vec![night(ago(1), 23, 7, 420)];
        let low = vec![(Measure::Hrv, Side::Low)];
        for (days_ago, has_values, gap, after) in [
            (4, true, None, Some((Some(Gap::NotWorn), vec![]))),
            (3, false, Some(Gap::NotWorn), Some((None, vec![]))),
            (1, true, None, Some((None, low))),
            (0, true, None, None),
        ] {
            let story = story(&history, ago(days_ago));
            assert_eq!(!story.values.is_empty(), has_values, "{days_ago}");
            assert_eq!(story.gap, gap, "{days_ago}");
            let found = story.after.map(|after| (after.gap, after.outside));
            assert_eq!(found, after, "{days_ago}");
            assert_eq!(story.has_after, days_ago > 0);
            assert_eq!(story.night.is_some(), days_ago == 1);
        }
        history.known.is_check_in_open = true;
        let after = story(&history, ago(1)).after.unwrap();
        assert!(after.is_open && after.outside.is_empty());
        assert_eq!(after.hrv.value, Some(50.0));
    }
}
