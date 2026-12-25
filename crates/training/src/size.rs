//! Whether a week is measured in hours or, where its plan has none, in km. No time is guessed.

use crate::Number;

/// What a week has on foot, by both.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sizes {
    minutes: Size,
    distance: Size,
}

#[derive(Debug, Clone, Copy)]
struct Size {
    /// The goal, or what is planned without one. None if there is neither.
    amount: Option<u32>,
    /// Whether it is a goal, or no run or hike lacks it.
    is_whole: bool,
}

impl Sizes {
    /// `workouts` are the time and distance of those on foot.
    pub fn of(workouts: impl Iterator<Item = (Option<u32>, Option<u32>)>) -> Self {
        let (minutes, distances): (Vec<_>, Vec<_>) = workouts.unzip();
        let size = |planned: Vec<Option<u32>>| {
            let sum: u32 = planned.iter().flatten().sum();
            Size {
                amount: (sum > 0).then_some(sum),
                is_whole: planned.iter().all(Option::is_some),
            }
        };
        Self {
            minutes: size(minutes),
            distance: size(distances),
        }
    }

    /// With a goal for the hours, if there is one, instead of what is planned.
    pub fn or_goal(self, goal: Option<u32>) -> Self {
        let whole = |goal| Size {
            amount: Some(goal),
            is_whole: true,
        };
        Self {
            minutes: goal.map_or(self.minutes, whole),
            ..self
        }
    }

    fn size(self, number: Number) -> Size {
        match number {
            Number::WeekDistance => self.distance,
            _ => self.minutes,
        }
    }

    pub fn amount(self, number: Number) -> Option<u32> {
        self.size(number).amount
    }

    /// The amount if nothing lacks it.
    pub fn whole(self, number: Number) -> Option<u32> {
        let size = self.size(number);
        size.amount.filter(|_| size.is_whole)
    }

    /// What it is measured in: `lead` if it has that, else the other one if it has that. One that
    /// some of its runs lack comes last.
    pub fn number(self, lead: Number) -> Number {
        let other = match lead {
            Number::WeekDistance => Number::WeekMinutes,
            _ => Number::WeekDistance,
        };
        let both = [lead, other];
        let whole = both.into_iter().find(|n| self.whole(*n).is_some());
        let some = || both.into_iter().find(|n| self.amount(*n).is_some());
        whole.or_else(some).unwrap_or(lead)
    }

    /// What it speaks for as the measure of the season.
    fn vote(self) -> Option<Number> {
        let number = self.number(Number::WeekMinutes);
        self.whole(number).map(|_| number)
    }
}

/// What most of `weeks` are measured in, hours if there are as many. None if no week has either.
pub(crate) fn lead(weeks: impl Iterator<Item = Sizes>) -> Option<Number> {
    let votes: Vec<_> = weeks.filter_map(Sizes::vote).collect();
    let hours = votes.iter().filter(|n| **n == Number::WeekMinutes).count();
    match votes.len() {
        0 => None,
        all if 2 * hours >= all => Some(Number::WeekMinutes),
        _ => Some(Number::WeekDistance),
    }
}

#[cfg(test)]
mod tests {
    use std::iter;

    use super::*;

    const HOURS: Number = Number::WeekMinutes;
    const KM: Number = Number::WeekDistance;

    #[test]
    fn a_week_is_measured_in_what_its_plan_says() {
        let time = (Some(50), None);
        let km = (None, Some(8000));
        let both = (Some(50), Some(8000));
        let none = (None, None);
        // The goal, the runs, and the number with its amount when hours lead and when km do.
        let cases: [(_, &[_], _, _); 9] = [
            (None, &[], (HOURS, None), (KM, None)),
            (None, &[none], (HOURS, None), (KM, None)),
            (Some(300), &[km], (HOURS, Some(300)), (KM, Some(8000))),
            (Some(300), &[none], (HOURS, Some(300)), (HOURS, Some(300))),
            (None, &[km, km], (KM, Some(16_000)), (KM, Some(16_000))),
            (None, &[time, time], (HOURS, Some(100)), (HOURS, Some(100))),
            (None, &[both], (HOURS, Some(50)), (KM, Some(8000))),
            // One run lacks its time: its km say more.
            (None, &[both, km], (KM, Some(16_000)), (KM, Some(16_000))),
            // Neither is whole.
            (None, &[time, km], (HOURS, Some(50)), (KM, Some(8000))),
        ];
        for (goal, workouts, by_hours, by_km) in cases {
            let sizes = Sizes::of(workouts.iter().copied()).or_goal(goal);
            let shown = [HOURS, KM].map(|lead| {
                let number = sizes.number(lead);
                (number, sizes.amount(number))
            });
            assert_eq!(shown, [by_hours, by_km], "{goal:?} {workouts:?}");
        }
    }

    #[test]
    fn the_season_is_measured_in_what_most_weeks_have() {
        let hours = Sizes::of(iter::empty()).or_goal(Some(300));
        let km = Sizes::of(iter::once((None, Some(8000))));
        let none = Sizes::of(iter::once((None, None)));
        let cases: [(&[_], _); 5] = [
            (&[], None),
            (&[none], None),
            (&[hours, km], Some(HOURS)),
            (&[hours, km, km], Some(KM)),
            (&[none, none, km], Some(KM)),
        ];
        for (weeks, expected) in cases {
            assert_eq!(lead(weeks.iter().copied()), expected, "{weeks:?}");
        }
    }
}
