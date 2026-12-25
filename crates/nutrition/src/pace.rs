//! How fast the weight changes, beside the goal.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::plan::{self, TargetError};
use crate::target::Goal;
use crate::weight::{self, Entry, Trend, days_between};

/// Over so many days up to the last weigh-in, or since the first one.
const WINDOW_DAYS: i32 = 28;

/// The days with a weigh-in that it needs.
pub const LEAST_DAYS: u32 = 14;

/// How far from the goal it is still as planned, in kg a week.
const PLANNED: f64 = 0.1;

/// A smaller change of kg a week holds the weight.
const HOLDS: f64 = 0.05;

/// Where the goal is on the scale of the bar: there is room beyond it.
const GOAL_AT: f64 = 2.0 / 3.0;

/// The change of the trend in kg a week.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pace {
    /// To 0.01 kg and below 0 for a loss.
    Known(f64),
    /// `days` have a weigh-in, too few.
    Early { days: u32 },
    /// The last weigh-in is four weeks ago or more.
    Paused,
}

impl Pace {
    /// `entries` are oldest first.
    pub(crate) fn of(entries: &[Entry], trend: Option<&Trend>, today: Date) -> Self {
        let days = entries.len() as u32;
        let (Some(first), Some(last), Some(trend)) = (entries.first(), entries.last(), trend)
        else {
            return Self::Early { days };
        };
        if days < LEAST_DAYS {
            return Self::Early { days };
        }
        if days_between(last.day, today) >= WINDOW_DAYS {
            return Self::Paused;
        }
        let start = last.day.saturating_sub(WINDOW_DAYS.days()).max(first.day);
        let weeks = f64::from(days_between(start, last.day)) / 7.0;
        Self::Known(hundredths(trend.change_since(start) / weeks))
    }

    pub fn kg(self) -> Option<f64> {
        match self {
            Self::Known(kg) => Some(kg),
            Self::Early { .. } | Self::Paused => None,
        }
    }
}

/// To 0.01 kg. Adding 0 makes 0 of -0.
pub(crate) fn hundredths(kg: f64) -> f64 {
    (kg * 100.0).round() / 100.0 + 0.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Losing,
    Holding,
    Gaining,
}

/// How the pace is beside the goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    AsPlanned,
    Slower,
    Faster,
    /// The other way, or any way when the weight should hold.
    Away,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Course {
    pub pace: Pace,
    /// None without a pace.
    pub direction: Option<Direction>,
    /// What Hugin aims for, in kg a week at the weight of today, below 0 for a loss. None without a
    /// goal.
    pub goal_kg: Option<f64>,
    /// None without a pace or a goal.
    pub verdict: Option<Verdict>,
    /// How far the bar to the goal is filled, and where the goal is on it. None without a pace or a
    /// goal to lose or gain.
    pub bar: Option<(f64, f64)>,
}

pub fn read(store: &Store, today: Date) -> Result<Course, TargetError> {
    let entries = weight::entries(store)?;
    let trend = Trend::of(&entries);
    let pace = Pace::of(&entries, trend.as_ref(), today);
    let goal = plan::basis(store.conn(), today)?.map(|basis| {
        let kg = trend.as_ref().map_or(basis.kg, Trend::current);
        basis.choice.goal.aimed_kg(kg)
    });
    let kg = pace.kg();
    let direction = kg.map(|kg| {
        if kg.abs() < HOLDS {
            Direction::Holding
        } else if kg < 0.0 {
            Direction::Losing
        } else {
            Direction::Gaining
        }
    });
    let goal_kg = goal.map(hundredths);
    Ok(Course {
        pace,
        direction,
        goal_kg,
        verdict: kg.zip(goal_kg).map(|(kg, goal)| verdict(kg, goal)),
        bar: kg
            .zip(goal_kg)
            .filter(|(_, goal)| *goal != 0.0)
            .map(|(kg, goal)| {
                let share = (kg / goal * GOAL_AT).clamp(0.0, 1.0);
                (share, GOAL_AT)
            }),
    })
}

/// Of two rates to 0.01 kg.
fn verdict(kg: f64, goal: f64) -> Verdict {
    // Without the tiny addition 0.3 - 0.4 would be more than 0.1.
    if (kg - goal).abs() <= PLANNED + 1e-9 {
        Verdict::AsPlanned
    } else if kg * goal <= 0.0 && kg.abs() >= HOLDS {
        Verdict::Away
    } else if kg.abs() < goal.abs() {
        Verdict::Slower
    } else {
        Verdict::Faster
    }
}

/// What a goal aims for at a weight of `kg`, in kg a week, as it is shown.
pub(crate) fn goal_kg(goal: Goal, kg: f64) -> f64 {
    hundredths(goal.aimed_kg(kg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day};
    use crate::target::Choice;

    fn pace(f: &Fixture, today: i32) -> Pace {
        read(&f.store, day(today)).unwrap().pace
    }

    #[test]
    fn it_needs_fourteen_days_with_a_weigh_in() {
        let f = Fixture::empty_store();
        assert_eq!(pace(&f, 0), Pace::Early { days: 0 });
        // Every second day: 13 of them span 24 days.
        for n in 0..13 {
            f.weigh(n * 2, 80.0);
        }
        assert_eq!(pace(&f, 24), Pace::Early { days: 13 });
        f.weigh(26, 80.0);
        assert_eq!(pace(&f, 26), Pace::Known(0.0));
    }

    #[test]
    fn it_is_the_trend_of_four_weeks() {
        let f = Fixture::empty_store();
        // Losing 0.1 kg a day the trend follows 0.9 kg behind, so it loses as much after a while.
        for n in 0..=100 {
            f.weigh(n, 90.0 - f64::from(n) * 0.1);
        }
        assert_eq!(pace(&f, 100), Pace::Known(-0.7));
        // It ends at the last weigh-in and rests after four weeks without one.
        assert_eq!(pace(&f, 127), Pace::Known(-0.7));
        assert_eq!(pace(&f, 128), Pace::Paused);
        // A gap follows the straight line, here 6 kg up in 60 days. The trend lags a little.
        let f = Fixture::empty_store();
        f.weigh_daily(0..14, 80.0);
        f.weigh(73, 86.0);
        assert_eq!(pace(&f, 73), Pace::Known(0.69));
    }

    #[test]
    fn the_first_weeks_count_from_the_first_weigh_in() {
        let f = Fixture::empty_store();
        f.weigh_daily(0..14, 80.0);
        f.weigh(14, 70.0);
        // The trend loses 1 kg in 14 days.
        assert_eq!(pace(&f, 14), Pace::Known(-0.5));
    }

    #[test]
    fn a_verdict_leaves_room_of_a_tenth() {
        use Verdict::{AsPlanned, Away, Faster, Slower};
        let cases = [
            (-0.4, -0.4, AsPlanned),
            (-0.3, -0.4, AsPlanned),
            (-0.5, -0.4, AsPlanned),
            (-0.29, -0.4, Slower),
            (-0.51, -0.4, Faster),
            (0.0, -0.4, Slower),
            (0.04, -0.4, Slower),
            (0.05, -0.4, Away),
            (0.1, 0.0, AsPlanned),
            (-0.11, 0.0, Away),
            (0.09, 0.2, Slower),
            (0.31, 0.2, Faster),
            (-0.2, 0.2, Away),
        ];
        for (kg, goal, expected) in cases {
            assert_eq!(verdict(kg, goal), expected, "{kg} for {goal}");
        }
    }

    #[test]
    fn it_is_shown_beside_the_goal() {
        let f = Fixture::new(2400.0);
        f.weigh_daily(0..14, 80.0);
        f.weigh(14, 70.0);
        let course = || read(&f.store, day(14)).unwrap();
        assert_eq!((course().goal_kg, course().verdict), (None, None));
        assert_eq!(course().direction, Some(Direction::Losing));
        f.choose(14, Choice::new(Goal::Lose(1.0)));
        assert_eq!(course().goal_kg, Some(-0.79));
        assert_eq!(course().verdict, Some(Verdict::Slower));
        let (share, goal) = course().bar.unwrap();
        assert!((share - 0.5 / 0.79 * goal).abs() < 1e-9);
        f.choose(14, Choice::new(Goal::Hold));
        assert_eq!(
            (course().verdict, course().bar),
            (Some(Verdict::Away), None)
        );
    }

    #[test]
    fn the_goal_is_what_the_target_aims_for() {
        let f = Fixture::new(3000.0);
        f.weigh_daily(0..15, 120.0);
        f.choose(14, Choice::new(Goal::Lose(1.0)));
        assert_eq!(read(&f.store, day(14)).unwrap().goal_kg, Some(-1.0));
        assert_eq!(goal_kg(Goal::Lose(1.0), 120.0), -1.0);
        assert_eq!(goal_kg(Goal::Gain(0.5), 120.0), 0.6);
    }
}
