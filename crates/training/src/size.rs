//! Whether a week is measured in hours or, where its plan has none, in km. No time is guessed.

use crate::Number;

/// What a week has on foot, in hours or km. `amount` is more than 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnFoot {
    pub number: Number,
    pub amount: u32,
    /// Whether some of it has no value, so that it is at least this.
    pub is_least: bool,
}

/// The same before and after a change, where nothing on either side lacks its value. None on the
/// side that has no such week.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeChange {
    pub number: Number,
    pub before: Option<u32>,
    pub after: Option<u32>,
}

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

impl Size {
    fn of(sum: u32, is_whole: bool) -> Self {
        Self {
            amount: (sum > 0).then_some(sum),
            is_whole,
        }
    }
}

impl Sizes {
    /// `workouts` are the time and distance of those on foot.
    pub fn of(workouts: impl Iterator<Item = (Option<u32>, Option<u32>)>) -> Self {
        let (minutes, distances): (Vec<_>, Vec<_>) = workouts.unzip();
        let size = |planned: Vec<Option<u32>>| {
            let sum = planned.iter().flatten().sum();
            Size::of(sum, planned.iter().all(Option::is_some))
        };
        Self {
            minutes: size(minutes),
            distance: size(distances),
        }
    }

    /// Of what adds up to so many minutes and metres, each with whether something lacks it.
    pub fn of_sums(minutes: (u32, bool), distance: (u32, bool)) -> Self {
        Self {
            minutes: Size::of(minutes.0, !minutes.1),
            distance: Size::of(distance.0, !distance.1),
        }
    }

    /// With a goal for the hours, if there is one, instead of what is planned.
    pub fn or_goal(self, goal: Option<u32>) -> Self {
        let goal = goal.filter(|goal| *goal > 0);
        Self {
            minutes: goal.map_or(self.minutes, |goal| Size::of(goal, true)),
            ..self
        }
    }

    fn size(self, number: Number) -> Size {
        match number {
            Number::WeekDistance => self.distance,
            _ => self.minutes,
        }
    }

    pub fn on_foot(self, number: Number) -> Option<OnFoot> {
        let size = self.size(number);
        size.amount.map(|amount| OnFoot {
            number,
            amount,
            is_least: !size.is_whole,
        })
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
        let some = || both.into_iter().find(|n| self.size(*n).amount.is_some());
        whole.or_else(some).unwrap_or(lead)
    }

    /// What it speaks for as the measure of the season.
    fn vote(self) -> Option<Number> {
        let number = self.number(Number::WeekMinutes);
        self.whole(number).map(|_| number)
    }
}

/// In hours, or in km if some of it has no time. None if some of it has neither.
pub(crate) fn change(before: Option<Sizes>, after: Option<Sizes>) -> Option<SizeChange> {
    let sides = [before, after];
    let mut numbers = [Number::WeekMinutes, Number::WeekDistance].into_iter();
    let number = numbers.find(|number| {
        let mut there = sides.iter().flatten();
        there.all(|sizes| sizes.size(*number).is_whole)
    })?;
    let [before, after] =
        sides.map(|sizes| sizes.map(|sizes| sizes.size(number).amount.unwrap_or(0)));
    Some(SizeChange {
        number,
        before,
        after,
    })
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
        let least = |amount| Some((amount, true));
        let all = |amount| Some((amount, false));
        // The goal, the runs, and the number with its amount and whether it is at least that, when
        // hours lead and when km do.
        let cases: [(_, &[_], _, _); 10] = [
            (None, &[], (HOURS, None), (KM, None)),
            (None, &[none], (HOURS, None), (KM, None)),
            (Some(300), &[km], (HOURS, all(300)), (KM, all(8000))),
            (Some(300), &[none], (HOURS, all(300)), (HOURS, all(300))),
            // No goal.
            (Some(0), &[km], (KM, all(8000)), (KM, all(8000))),
            (None, &[km, km], (KM, all(16_000)), (KM, all(16_000))),
            (None, &[time, time], (HOURS, all(100)), (HOURS, all(100))),
            (None, &[both], (HOURS, all(50)), (KM, all(8000))),
            // One run lacks its time: its km say more.
            (None, &[both, km], (KM, all(16_000)), (KM, all(16_000))),
            // Neither is whole.
            (None, &[time, km], (HOURS, least(50)), (KM, least(8000))),
        ];
        for (goal, workouts, by_hours, by_km) in cases {
            let sizes = Sizes::of(workouts.iter().copied()).or_goal(goal);
            let shown = [HOURS, KM].map(|lead| {
                let number = sizes.number(lead);
                let on_foot = sizes.on_foot(number);
                (number, on_foot.map(|size| (size.amount, size.is_least)))
            });
            assert_eq!(shown, [by_hours, by_km], "{goal:?} {workouts:?}");
        }
    }

    #[test]
    fn a_change_is_only_told_in_what_both_sides_have_as_a_whole() {
        let [time, km, none] = [(Some(60), None), (None, Some(8000)), (None, None)];
        let both = (Some(60), Some(8000));
        let cases: [(&[_], &[_], _); 6] = [
            (&[both, both], &[both], Some((HOURS, 120, 60))),
            (&[both, both], &[both, km], Some((KM, 16_000, 16_000))),
            (&[time, time], &[time, km], None),
            (&[km], &[time], None),
            (&[none], &[both], None),
            (&[time], &[], Some((HOURS, 60, 0))),
        ];
        for (before, after, expected) in cases {
            let [old, new] = [before, after].map(|w| Sizes::of(w.iter().copied()));
            let change = change(Some(old), Some(new));
            let shown = change.map(|c| (c.number, c.before.unwrap(), c.after.unwrap()));
            assert_eq!(shown, expected, "{before:?} {after:?}");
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
