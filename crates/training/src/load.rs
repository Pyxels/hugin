//! Whether the training grows too fast, and how much of it is easy.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::TrainingError;
use crate::activity::{Activity, activities, whole_minutes};

/// The load of the last 7 days against the weekly average of the last 28.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    /// Rounded to two decimals, as it is judged.
    pub ratio: f64,
    pub growth: Growth,
    /// Where it lies on a scale of 0 to 1.
    pub position: f64,
    /// Up to where on that scale a load is steady, and from there on rising.
    pub steady_until: f64,
    pub rising_until: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Growth {
    Steady,
    Rising,
    TooFast,
}

const DAYS: i32 = 28;
/// Up to which ratio, included, a load is steady.
pub const STEADY_UP_TO: f64 = 1.3;
const RISING_UP_TO: f64 = 1.5;

/// Up to which part of the scale a load is steady and rising. It ends at a ratio of 2.
const STEADY_PART: f64 = 0.6;
const RISING_PART: f64 = 0.75;
const SCALE_UP_TO: f64 = 2.0;

/// The least share of the time on foot that should be easy.
const EASY_GOAL: f64 = 0.8;

/// The time on foot by heart rate zones. The shares add up to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EasyShare {
    /// Zones 1 and 2.
    pub easy: Part,
    /// Zone 3.
    pub medium: Part,
    /// Zones 4 and 5.
    pub hard: Part,
    /// Where the bar has its mark.
    pub goal: f64,
    pub is_mostly_easy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub minutes: u32,
    pub share: f64,
}

/// None in the first 28 days since the first activity, and when Garmin gave no load.
pub fn load(store: &Store, today: Date) -> Result<Option<Load>, TrainingError> {
    Ok(load_of(&activities(store.conn())?, today))
}

pub(crate) fn load_of(activities: &[Activity], today: Date) -> Option<Load> {
    let first = activities.iter().map(|a| a.day).min()?;
    if first.saturating_add(DAYS.days()) > today {
        return None;
    }
    // Both with today.
    let of_last = |days: i32| {
        let from = today.saturating_sub((days - 1).days());
        let recent = activities
            .iter()
            .filter(|a| (from..=today).contains(&a.day));
        recent.filter_map(|a| a.load).sum::<f64>()
    };
    let average = of_last(DAYS) / 4.0;
    if average <= 0.0 {
        return None;
    }
    let ratio = (of_last(7) / average * 100.0).round() / 100.0;
    let growth = if ratio <= STEADY_UP_TO {
        Growth::Steady
    } else if ratio <= RISING_UP_TO {
        Growth::Rising
    } else {
        Growth::TooFast
    };
    Some(Load {
        ratio,
        growth,
        position: position(ratio),
        steady_until: STEADY_PART,
        rising_until: RISING_PART,
    })
}

fn position(ratio: f64) -> f64 {
    let within = |from: f64, to: f64| (ratio.min(to) - from) / (to - from);
    if ratio <= STEADY_UP_TO {
        STEADY_PART * within(0.0, STEADY_UP_TO)
    } else if ratio <= RISING_UP_TO {
        STEADY_PART + (RISING_PART - STEADY_PART) * within(STEADY_UP_TO, RISING_UP_TO)
    } else {
        RISING_PART + (1.0 - RISING_PART) * within(RISING_UP_TO, SCALE_UP_TO)
    }
}

/// None without any heart rate.
pub(crate) fn easy_share<'a>(on_foot: impl Iterator<Item = &'a Activity>) -> Option<EasyShare> {
    let zones = on_foot.filter_map(|activity| activity.zones);
    let zones = zones.fold([0.0; 5], |sum: [f64; 5], zones| {
        std::array::from_fn(|zone| sum[zone] + zones[zone])
    });
    let all: f64 = zones.iter().sum();
    let part = |zones: &[f64]| {
        let seconds: f64 = zones.iter().sum();
        Part {
            minutes: whole_minutes(seconds),
            share: seconds / all,
        }
    };
    let easy = part(&zones[..2]);
    (all > 0.0).then(|| EasyShare {
        is_mostly_easy: easy.share >= EASY_GOAL,
        easy,
        medium: part(&zones[2..3]),
        hard: part(&zones[3..]),
        goal: EASY_GOAL,
    })
}

/// Whether more than half of the time was above zone 2, or of that with a heart rate if there is no
/// other.
pub(crate) fn is_mostly_above_easy(activity: &Activity) -> bool {
    activity.zones.is_some_and(|zones| {
        let above: f64 = zones[2..].iter().sum();
        let all = activity.seconds.unwrap_or_else(|| zones.iter().sum());
        2.0 * above > all
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{done, publish, store};

    const TODAY: Date = date(2027, 1, 10);

    /// Runs with a load, each some days before today.
    fn load_of(runs: &[(i32, Option<f64>)]) -> Option<(f64, Growth)> {
        let store = store();
        for (id, (days, load)) in (1..).zip(runs) {
            let day = TODAY.saturating_sub(days.days());
            let mut run = done(id, day, "running", 60, 10_000);
            run.load = *load;
            publish(&store, &run);
        }
        let load = load(&store, TODAY).unwrap()?;
        Some((load.ratio, load.growth))
    }

    #[test]
    fn the_load_is_judged_at_its_limits() {
        // 28 days hold 400, so a week has 100 on average.
        let of_week = |week: f64| load_of(&[(28, None), (0, Some(week)), (7, Some(400.0 - week))]);
        assert_eq!(of_week(100.0), Some((1.0, Growth::Steady)));
        assert_eq!(of_week(130.0), Some((1.3, Growth::Steady)));
        assert_eq!(of_week(131.0), Some((1.31, Growth::Rising)));
        assert_eq!(of_week(150.0), Some((1.5, Growth::Rising)));
        assert_eq!(of_week(151.0), Some((1.51, Growth::TooFast)));
        // What is shown as 1.50 is no more than 1.5.
        assert_eq!(of_week(150.4), Some((1.5, Growth::Rising)));
    }

    #[test]
    fn the_load_counts_seven_and_twenty_eight_days() {
        // Of these only the first and the second are of this week, and the last is too old.
        let runs = [(0, 60.0), (6, 40.0), (7, 100.0), (27, 200.0), (28, 900.0)];
        let runs = runs.map(|(days, load)| (days, Some(load)));
        assert_eq!(load_of(&runs), Some((1.0, Growth::Steady)));
    }

    #[test]
    fn the_load_needs_twenty_eight_days_and_some_load() {
        assert_eq!(load_of(&[]), None);
        assert_eq!(load_of(&[(27, Some(100.0)), (0, Some(100.0))]), None);
        assert!(load_of(&[(28, Some(100.0)), (0, Some(100.0))]).is_some());
        assert_eq!(load_of(&[(40, None), (2, None)]), None);
        assert_eq!(load_of(&[(40, Some(50.0)), (30, Some(50.0))]), None);
    }
}
