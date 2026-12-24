//! Habits to avoid: their weekly goal, what it leaves, and how long they have not happened.

use jiff::ToSpan;
use jiff::civil::Date;

use crate::HabitError;
use crate::history::{Habit, monday, week};
use crate::rule::{Kind, Number};
use crate::streak::{Streak, Streaks};

/// What a week, Monday to Sunday, has to keep to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    /// At least this many days on which it does not happen.
    FreeDays(u32),
    /// At most this many times.
    AtMost(u32),
}

impl Goal {
    pub(crate) fn checked(self) -> Result<Self, HabitError> {
        Ok(match self {
            Self::FreeDays(days) => Self::FreeDays(Number::FreeDays.check(days)?),
            Self::AtMost(times) => Self::AtMost(Number::AtMost.check(times)?),
        })
    }
}

/// How a week stands. Days without a mark up to today are free.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AvoidWeek {
    /// `spare` days can still go. None when the week is over or does not have to reach the goal.
    Free { days: u32, spare: Option<u32> },
    /// The goal is out of reach: only `days` of its `goal` free days were or are still possible.
    Short { days: u32, goal: u32, over: bool },
    /// It can be more than the limit.
    Times { times: u32, limit: u32 },
}

/// A habit to avoid on one day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Avoided {
    pub goal: Goal,
    /// How often it happened that day.
    pub times: u32,
    /// The week of the day.
    pub week: AvoidWeek,
    /// The days since it last happened, whatever the day. None if it never did.
    pub days_since: Option<u32>,
}

impl Habit {
    pub(crate) fn is_avoided(&self) -> bool {
        self.goal(self.created).is_some()
    }

    /// The goal of the week `day` is in. None for a habit to do.
    fn goal(&self, day: Date) -> Option<Goal> {
        match self.rule(*week(day).end()).kind {
            Kind::Avoid(goal) => Some(goal),
            _ => None,
        }
    }

    /// None for a habit to do.
    pub(crate) fn avoided(&self, day: Date, today: Date) -> Option<Avoided> {
        let goal = self.goal(day)?;
        let mut marked = self.amounts.range(..=today).rev();
        let last = marked.find(|(_, times)| **times > 0);
        Some(Avoided {
            goal,
            times: self.amount(day),
            week: self.avoid_week(goal, day, today),
            days_since: last.map(|(last, _)| (today - *last).get_days().unsigned_abs()),
        })
    }

    /// Whether `day` counts for the goal of its week, in either way.
    pub(crate) fn counts_for_goal(&self, day: Date) -> bool {
        day >= self.created && !self.skips.contains(&day) && !self.rule(day).archived
    }

    fn counting_days(&self, day: Date) -> Vec<Date> {
        let days = monday(day).series(1.day()).take(7);
        days.filter(|day| self.counts_for_goal(*day)).collect()
    }

    fn free_days(&self, days: &[Date]) -> u32 {
        days.iter().filter(|day| self.amount(**day) == 0).count() as u32
    }

    fn times(&self, days: &[Date]) -> u32 {
        days.iter().map(|day| self.amount(*day)).sum()
    }

    fn avoid_week(&self, goal: Goal, day: Date, today: Date) -> AvoidWeek {
        let is_over = *week(day).end() < today;
        let days = self.counting_days(day);
        let goal = match goal {
            Goal::AtMost(limit) => {
                let times = self.times(&days);
                return AvoidWeek::Times { times, limit };
            }
            Goal::FreeDays(goal) => goal,
        };
        // Days to come have no marks yet.
        let possible = self.free_days(&days);
        let to_come = days.iter().filter(|day| **day > today).count() as u32;
        match possible.checked_sub(goal) {
            None if days.len() == 7 => AvoidWeek::Short {
                days: possible,
                goal,
                over: is_over,
            },
            spare => AvoidWeek::Free {
                days: possible - to_come,
                spare: spare.filter(|_| !is_over),
            },
        }
    }

    /// The weeks in a row that reached the goal, without the one of `today`. One that falls short
    /// but has days that do not count neither counts nor ends the streak.
    pub(crate) fn avoid_streaks(&self, today: Date) -> Streaks {
        let (mut run, mut best) = (0, 0);
        let this_week = monday(today);
        let weeks = monday(self.created).series(7.days());
        for monday in weeks.take_while(|monday| *monday < this_week) {
            let days = self.counting_days(monday);
            let reached = match self.goal(monday) {
                Some(Goal::FreeDays(goal)) => self.free_days(&days) >= goal,
                Some(Goal::AtMost(limit)) => !days.is_empty() && self.times(&days) <= limit,
                None => false,
            };
            if reached {
                run += 1;
            } else if days.len() == 7 {
                run = 0;
            }
            best = best.max(run);
        }
        Streaks {
            current: Streak::Weeks(run),
            best: Streak::Weeks(best),
        }
    }
}

/// All in March 2026, whose Mondays are 2, 9, 16, 23 and 30.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, draft};
    use crate::streak::DayState;
    use crate::{
        Dot, Draft, Schedule, add_one, archive, card, create, day, detail, month, order, restore,
        skip, streaks, take_one, unskip, update,
    };
    use jiff::civil::date;
    use uuid::Uuid;

    fn march(day: i32) -> Date {
        date(2026, 3, 1).saturating_add((day - 1).days())
    }

    /// Created on the 2nd, a Monday.
    fn habit(goal: Goal) -> Fixture {
        Fixture::new(march, 2, Kind::Avoid(goal), Schedule::Daily)
    }

    impl Fixture {
        fn state(&self, n: i32, today: i32) -> Avoided {
            let detail = detail(&self.store, &self.id, march(n), march(today));
            detail.unwrap().unwrap().avoided.unwrap()
        }

        /// The current and the best streak.
        fn weeks(&self, today: i32) -> (u32, u32) {
            let streaks = streaks(&self.store, &self.id, march(today)).unwrap();
            match streaks.unwrap() {
                Streaks {
                    current: Streak::Weeks(current),
                    best: Streak::Weeks(best),
                } => (current, best),
                other => panic!("{other:?}"),
            }
        }

        fn leave_out(&self, n: i32) {
            skip(&self.store, Uuid::now_v7, 1, march(n), &self.id, march(n)).unwrap();
        }

        fn new_goal(&self, today: i32, goal: Goal) {
            self.change(today, Kind::Avoid(goal), Schedule::Daily);
        }
    }

    fn free(days: u32, spare: u32) -> AvoidWeek {
        let spare = Some(spare);
        AvoidWeek::Free { days, spare }
    }

    fn only_free(days: u32) -> AvoidWeek {
        AvoidWeek::Free { days, spare: None }
    }

    fn times(times: u32, limit: u32) -> AvoidWeek {
        AvoidWeek::Times { times, limit }
    }

    #[test]
    fn free_days_leave_as_many_as_the_week_has_to_spare() {
        let habit = habit(Goal::FreeDays(5));
        assert_eq!(habit.state(2, 2).week, free(1, 2));
        habit.tick(&[2]);
        assert_eq!(habit.state(2, 2).week, free(0, 1));
        assert_eq!(habit.state(5, 5).week, free(3, 1));
        habit.tick(&[5]);
        assert_eq!(habit.state(5, 5).week, free(2, 0));
        habit.tick(&[6]);
        let short = |over| AvoidWeek::Short {
            days: 4,
            goal: 5,
            over,
        };
        assert_eq!(habit.state(6, 6).week, short(false));
        assert_eq!(habit.state(8, 8).week, short(false));
        assert_eq!(habit.state(8, 9).week, short(true));
        // Taken back it is in reach again, also afterwards.
        habit.clear(6);
        assert_eq!(habit.state(6, 6).week, free(3, 0));
        assert_eq!(habit.state(6, 9).week, only_free(5));
        // Sunday is the last day of its week, Monday the first.
        assert_eq!(habit.state(9, 9).week, free(1, 2));
    }

    #[test]
    fn times_add_up_over_the_week() {
        let habit = habit(Goal::AtMost(3));
        let add = |n: i32| {
            let id = &habit.id;
            add_one(&habit.store, Uuid::now_v7, 1, march(20), id, march(n)).unwrap();
        };
        assert_eq!(habit.state(2, 2).week, times(0, 3));
        add(2);
        add(2);
        add(8);
        assert_eq!(habit.state(2, 8).times, 2);
        assert_eq!(habit.state(8, 8).week, times(3, 3));
        assert_eq!(habit.weeks(9), (1, 1));
        add(8);
        assert_eq!(habit.state(8, 8).week, times(4, 3));
        assert_eq!(habit.weeks(9), (0, 0));
        habit.amount(2, 1).unwrap();
        assert_eq!(habit.weeks(9), (1, 1));

        // A limit of 0 holds until the first time.
        habit.new_goal(9, Goal::AtMost(0));
        assert_eq!(habit.weeks(16), (2, 2));
        add(10);
        assert_eq!(habit.weeks(16), (0, 1));
    }

    #[test]
    fn the_streak_counts_the_weeks_that_are_over() {
        let habit = habit(Goal::FreeDays(6));
        assert_eq!(habit.weeks(8), (0, 0));
        assert_eq!(habit.weeks(9), (1, 1));
        habit.tick(&[9]);
        assert_eq!(habit.weeks(16), (2, 2));
        // Out of reach in the current week changes nothing yet.
        habit.tick(&[16, 17]);
        assert_eq!(habit.weeks(22), (2, 2));
        assert_eq!(habit.weeks(23), (0, 2));
        assert_eq!(habit.weeks(30), (1, 2));
        habit.clear(17);
        assert_eq!(habit.weeks(30), (4, 4));
    }

    #[test]
    fn the_first_week_and_days_before_it_are_never_missed() {
        // Friday to Sunday, so the goal is just in reach.
        let goal = Kind::Avoid(Goal::FreeDays(3));
        let habit = Fixture::new(march, 13, goal, Schedule::Daily);
        assert_eq!(habit.state(13, 13).week, free(1, 0));
        habit.tick(&[10, 13]);
        assert_eq!(habit.state(14, 14).week, only_free(1));
        assert_eq!(habit.weeks(16), (0, 0));
        assert_eq!(habit.weeks(23), (1, 1));
        habit.clear(13);
        // The mark from before the creation counts neither way, but it did happen.
        assert_eq!(habit.weeks(16), (1, 1));
        assert_eq!(habit.state(14, 14).days_since, Some(4));
    }

    #[test]
    fn skipped_days_count_neither_way() {
        let habit = habit(Goal::FreeDays(6));
        habit.tick(&[9]);
        habit.leave_out(10);
        // Five are left, which is no miss but does not count either.
        assert_eq!(habit.state(11, 11).week, only_free(1));
        assert_eq!(habit.state(11, 16).week, only_free(5));
        assert_eq!(habit.weeks(16), (1, 1));
        assert_eq!(habit.weeks(23), (2, 2));
        unskip(&habit.store, 1, &habit.id, march(10)).unwrap();
        habit.tick(&[10]);
        assert_eq!(habit.weeks(23), (1, 1));

        // A mark takes the place of a skip, and taking it back brings the skip back.
        habit.leave_out(11);
        habit.tick(&[11]);
        assert_eq!(habit.state(11, 11).times, 1);
        assert_eq!(habit.weeks(16), (0, 1));
        habit.clear(11);
        assert_eq!(habit.state(11, 11).times, 0);
        assert_eq!(habit.weeks(16), (1, 1));

        // With times the marks can go one by one.
        let habit = Fixture::new(march, 2, Kind::Avoid(Goal::AtMost(1)), Schedule::Daily);
        let one = |adds: bool| {
            let change = if adds { add_one } else { take_one };
            let (store, day) = (&habit.store, march(3));
            change(store, Uuid::now_v7, 1, day, &habit.id, day).unwrap();
        };
        let state = || {
            let detail = detail(&habit.store, &habit.id, march(3), march(3));
            let detail = detail.unwrap().unwrap();
            (detail.amount, detail.skipped)
        };
        habit.leave_out(3);
        one(true);
        one(true);
        assert_eq!(state(), (2, false));
        one(false);
        assert_eq!(state(), (1, false));
        one(false);
        one(false);
        assert_eq!(state(), (0, true));
        unskip(&habit.store, 1, &habit.id, march(3)).unwrap();
        one(true);
        one(false);
        assert_eq!(state(), (0, false));

        // A week that is skipped as a whole reaches no limit.
        let habit = Fixture::new(march, 2, Kind::Avoid(Goal::AtMost(1)), Schedule::Daily);
        for n in 9..=15 {
            habit.leave_out(n);
        }
        assert_eq!(habit.weeks(16), (1, 1));
    }

    #[test]
    fn a_new_goal_holds_from_monday_on() {
        let habit = habit(Goal::FreeDays(5));
        habit.tick(&[2, 3, 9, 10, 16]);
        habit.new_goal(12, Goal::FreeDays(6));
        assert_eq!(habit.weeks(9), (1, 1));
        let short = AvoidWeek::Short {
            days: 5,
            goal: 6,
            over: false,
        };
        assert_eq!(habit.state(9, 12).week, short);
        // Changed again, and from days to times, which keeps the marks.
        habit.new_goal(13, Goal::AtMost(2));
        assert_eq!(habit.state(9, 13).week, times(2, 2));
        assert_eq!(habit.state(2, 13).week, only_free(5));
        assert_eq!(habit.weeks(16), (2, 2));

        // The archived days of the week stay archived: the 17th and 18th.
        archive(&habit.store, Uuid::now_v7, 1, march(17), &habit.id).unwrap();
        restore(&habit.store, Uuid::now_v7, 1, march(19), &habit.id).unwrap();
        habit.new_goal(20, Goal::FreeDays(5));
        assert_eq!(habit.state(20, 20).week, only_free(2));
        assert_eq!(habit.weeks(23), (2, 2));

        // In the week of the creation there is no rule on Monday.
        let goal = Kind::Avoid(Goal::FreeDays(5));
        let habit = Fixture::new(march, 4, goal, Schedule::Daily);
        habit.new_goal(6, Goal::FreeDays(4));
        assert_eq!(habit.state(4, 6).week, free(3, 1));
    }

    #[test]
    fn the_type_is_fixed_and_the_goal_has_limits() {
        let habit = habit(Goal::FreeDays(5));
        let change = |habit: &Fixture, kind| {
            let draft = draft(kind, Schedule::Daily);
            update(&habit.store, Uuid::now_v7, 1, march(3), &habit.id, draft)
        };
        let to_do = Fixture::new(march, 2, Kind::YesNo, Schedule::Daily);
        for error in [
            change(&habit, Kind::YesNo),
            change(&to_do, Kind::Avoid(Goal::FreeDays(5))),
        ] {
            assert!(matches!(error, Err(HabitError::TypeFixed)));
        }
        for goal in [Goal::FreeDays(0), Goal::FreeDays(8)] {
            let error = change(&habit, Kind::Avoid(goal)).unwrap_err();
            assert!(matches!(error, HabitError::OutOfRange { low: 1, high: 7 }));
        }
        change(&habit, Kind::Avoid(Goal::AtMost(0))).unwrap();
    }

    #[test]
    fn days_since_count_from_the_last_mark() {
        let habit = habit(Goal::FreeDays(1));
        assert_eq!(habit.state(9, 9).days_since, None);
        habit.tick(&[3, 5]);
        assert_eq!(habit.state(5, 5).days_since, Some(0));
        assert_eq!(habit.state(3, 45).days_since, Some(40));
        habit.clear(5);
        assert_eq!(habit.state(9, 9).days_since, Some(6));
    }

    #[test]
    fn before_its_creation_it_is_only_listed_when_marked() {
        let habit = habit(Goal::FreeDays(5));
        let shown = |n: i32| {
            let day = day(&habit.store, march(n), march(3)).unwrap();
            (day.avoid.len(), day.any, day.none_due)
        };
        assert_eq!(shown(1), (0, true, false));
        habit.tick(&[1]);
        assert_eq!(shown(1), (1, true, false));
        assert_eq!(shown(2), (1, true, false));
        assert!(!card(&habit.store, march(3)).unwrap().none_due);

        // With one to do that is done, nothing is due.
        let weekly = draft(Kind::YesNo, Schedule::EveryDays(5));
        create(&habit.store, Uuid::now_v7, 1, march(2), weekly, false).unwrap();
        assert!(!card(&habit.store, march(3)).unwrap().none_due);
        let id = order(&habit.store, march(3)).unwrap().remove(1).id;
        let (store, today) = (&habit.store, march(3));
        crate::complete(store, Uuid::now_v7, 1, today, &id, march(2)).unwrap();
        assert!(card(store, today).unwrap().none_due);
    }

    #[test]
    fn it_stands_apart_from_the_habits_to_do() {
        let habit = habit(Goal::FreeDays(5));
        let store = &habit.store;
        let to_do = Draft {
            name: "To do".to_owned(),
            ..draft(Kind::YesNo, Schedule::Daily)
        };
        create(store, Uuid::now_v7, 1, march(2), to_do, false).unwrap();
        habit.tick(&[3]);
        habit.leave_out(4);

        let shown = day(store, march(3), march(5)).unwrap();
        assert_eq!((shown.due.len(), shown.not_due.len()), (1, 0));
        assert_eq!(shown.avoid.len(), 1);
        assert_eq!(shown.avoid[0].avoided.times, 1);
        let card = card(store, march(3)).unwrap();
        assert_eq!((card.done, card.total, card.avoid.len()), (0, 1, 1));
        let week = crate::week(store, march(3), march(3)).unwrap();
        assert_eq!((week[1].done, week[1].total), (0, 1));
        assert_eq!(order(store, march(3)).unwrap().len(), 2);

        let states = month(store, &habit.id, march(1), march(5)).unwrap();
        let states = states.unwrap().into_iter().take(6).map(|day| day.state);
        let expected = [
            DayState::NotCounted,
            DayState::Free,
            DayState::Happened,
            DayState::Skipped,
            DayState::Free,
            DayState::Future,
        ];
        assert_eq!(states.collect::<Vec<_>>(), expected);
        let dots = &day(store, march(5), march(5)).unwrap().avoid[0].dots;
        let happened: Vec<_> = dots.iter().map(|dot| *dot == Dot::Happened).collect();
        assert_eq!(happened, [false, false, false, false, true, false, false]);
    }

    #[test]
    fn looking_back_counts_the_days_of_the_goal() {
        let habit = Fixture::new(march, 3, Kind::Avoid(Goal::AtMost(5)), Schedule::Daily);
        habit.amount(4, 2).unwrap();
        crate::skip(
            &habit.store,
            uuid::Uuid::now_v7,
            1,
            march(9),
            &habit.id,
            march(5),
        )
        .unwrap();
        let days = crate::marks(&habit.store, march(1)..=march(8), march(7)).unwrap();
        let times = days.iter().map(|(_, marks)| marks.first().map(|m| m.times));
        let expected = [None, None, Some(0), Some(2), None, Some(0), Some(0), None];
        assert_eq!(times.collect::<Vec<_>>(), expected);
    }
}
