//! How consistent a habit is: its streaks and the state of each day.

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

use crate::history::{Habit, monday, week};
use crate::rule::Schedule;

/// Weeks for a habit due n times a week and for one to avoid, days for every other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Streak {
    Days(u32),
    Weeks(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Streaks {
    pub current: Streak,
    /// The longest one counted as the current one is, in days or in weeks.
    pub best: Streak,
}

/// A day in the calendar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DayState {
    Done,
    /// Due or not.
    PartlyDone,
    /// Due and still to be done, or past and not completed by a sync yet.
    Open,
    Missed,
    Skipped,
    NotDue,
    Future,
    /// What is to be avoided happened. Such a habit has only this, the next two, skipped and future.
    Happened,
    Free,
    /// Before it was created or while it was archived.
    NotCounted,
}

/// A day in the row of dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dot {
    Done,
    /// Due and not done: missed or still open.
    Ring,
    /// Not due, skipped, or free of what is to be avoided.
    Track,
    /// What is to be avoided happened.
    Happened,
}

impl Habit {
    /// The streak up to `today` and the best one so far.
    pub fn streaks(&self, today: Date) -> Streaks {
        if self.is_avoided() {
            return self.avoid_streaks(today);
        }
        let weekly = self.rule(today).schedule.is_weekly();
        let (mut run, mut best) = (0, 0);
        let mut run_is_weekly = weekly;
        let mut week_counted = false;
        // No streak begins before the first done day.
        let first = self.done.first().copied().unwrap_or(today);
        for day in first.series(1.day()).take_while(|day| *day <= today) {
            let schedule = self.rule(day).schedule;
            if schedule.is_weekly() != run_is_weekly {
                run_is_weekly = schedule.is_weekly();
                run = 0;
                week_counted = false;
            }
            if let Schedule::TimesAWeek(n) = schedule {
                week_counted &= day.weekday() != Weekday::Monday;
                // Once a week has reached the number, a higher one set later does not undo it.
                if !week_counted && self.done.range(monday(day)..=day).count() as u32 >= n {
                    week_counted = true;
                    run += 1;
                }
                let over = day.weekday() == Weekday::Sunday && day < today;
                if over && !week_counted && !self.may_fall_short(day) {
                    run = 0;
                }
            } else if self.is_done(day) {
                run += 1;
            } else if day < today && self.asks(day, today) && !self.is_pending(day) {
                run = 0;
            }
            if run_is_weekly == weekly {
                best = best.max(run);
            }
        }
        let unit = if weekly { Streak::Weeks } else { Streak::Days };
        Streaks {
            current: unit(run),
            best: unit(best),
        }
    }

    /// Whether the week `day` is in did not ask for all its days: one was skipped or archived,
    /// or the habit was created in it. Or whether Garmin may still fill one.
    fn may_fall_short(&self, day: Date) -> bool {
        let week = week(day);
        week.contains(&self.created)
            || self.skips.range(week.clone()).next().is_some()
            || week
                .start()
                .series(1.day())
                .take(7)
                .any(|day| self.rule(day).archived || self.is_pending(day))
    }

    pub fn state(&self, day: Date, today: Date) -> DayState {
        if day > today {
            DayState::Future
        } else if self.is_done(day) {
            DayState::Done
        } else if self.is_ticked(day) {
            DayState::Happened
        } else if self.amount(day) > 0 {
            DayState::PartlyDone
        } else if self.skips.contains(&day) {
            DayState::Skipped
        } else if self.is_avoided() {
            if self.counts_for_goal(day) {
                DayState::Free
            } else {
                DayState::NotCounted
            }
        } else if !self.is_due(day, today) {
            DayState::NotDue
        } else if day < today && !self.is_pending(day) {
            DayState::Missed
        } else {
            DayState::Open
        }
    }

    /// The last seven days, `today` last.
    pub fn dots(&self, today: Date) -> Vec<Dot> {
        let days = today.saturating_sub(6.days()).series(1.day()).take(7);
        days.map(|day| {
            if self.is_done(day) {
                Dot::Done
            } else if self.is_ticked(day) {
                Dot::Happened
            } else if self.is_due(day, today) {
                Dot::Ring
            } else {
                Dot::Track
            }
        })
        .collect()
    }
}

/// All in March 2026, whose Mondays are 2, 9, 16, 23 and 30.
#[cfg(test)]
mod tests {
    use super::Streak::{Days, Weeks};
    use super::*;
    use crate::fixture::{Fixture, pages};
    use crate::rule::{Kind, Weekdays};
    use crate::view::{CalendarDay, Progress};
    use crate::{HabitError, archive, day, detail, month, restore, skip, streaks, week};
    use jiff::civil::date;
    use rusqlite::Connection;
    use uuid::Uuid;

    fn march(day: i32) -> Date {
        date(2026, 3, 1).saturating_add((day - 1).days())
    }

    impl Fixture {
        fn skip(&self, n: i32) {
            skip(&self.store, Uuid::now_v7, 1, march(n), &self.id, march(n)).unwrap();
        }

        /// The current and the best streak.
        fn streaks(&self, today: i32) -> (Streak, Streak) {
            let streaks = streaks(&self.store, &self.id, march(today))
                .unwrap()
                .unwrap();
            (streaks.current, streaks.best)
        }

        /// March up to `last`, one mark per day: `x` done, `/` partly done, `o` open, `!` missed,
        /// `s` skipped, `.` not due, ` ` future.
        fn calendar(&self, last: usize, today: i32) -> String {
            let month = month(&self.store, &self.id, march(15), march(today));
            let mark = |day: CalendarDay| match day.state {
                DayState::Done => 'x',
                DayState::PartlyDone => '/',
                DayState::Open => 'o',
                DayState::Missed => '!',
                DayState::Skipped => 's',
                DayState::NotDue => '.',
                DayState::Future => ' ',
                other => panic!("{other:?}"),
            };
            let days = month.unwrap().unwrap().into_iter();
            days.map(mark).take(last).collect()
        }

        /// `x` done, `o` ring, `.` track.
        fn dots(&self, today: i32) -> String {
            let mark = |dot: &Dot| match dot {
                Dot::Done => 'x',
                Dot::Ring => 'o',
                Dot::Track => '.',
                Dot::Happened => 'h',
            };
            self.row(today, today).dots.iter().map(mark).collect()
        }
    }

    #[test]
    fn a_daily_streak_counts_done_days_since_the_last_miss() {
        let habit = Fixture::new(march, 2, pages(10), Schedule::Daily);
        assert_eq!(habit.streaks(2), (Days(0), Days(0)));
        habit.tick(&[2, 3, 4, 6, 7]);
        // The 5th is a miss. Today, the 8th, is not, and counts once it is done.
        assert_eq!(habit.calendar(9, 8), ".xxx!xxo ");
        assert_eq!(habit.streaks(8), (Days(2), Days(3)));
        habit.amount(8, 9).unwrap();
        assert_eq!(habit.streaks(8), (Days(2), Days(3)));
        // Partly done is a miss the day after.
        assert_eq!(habit.calendar(9, 9), ".xxx!xx/o");
        assert_eq!(habit.streaks(9), (Days(0), Days(3)));
        // Correcting past days joins the two.
        habit.tick(&[5, 8]);
        assert_eq!(habit.streaks(9), (Days(7), Days(7)));
        habit.clear(3);
        assert_eq!(habit.streaks(9), (Days(5), Days(5)));
    }

    #[test]
    fn a_weekday_streak_passes_over_the_other_days() {
        let days = [Weekday::Monday, Weekday::Wednesday, Weekday::Friday];
        let habit = Fixture::new(march, 2, pages(10), Schedule::Weekdays(Weekdays::of(&days)));
        habit.tick(&[2, 4, 6]);
        assert_eq!(habit.streaks(8), (Days(3), Days(3)));
        // Done on a Saturday it did not ask for: one more. Begun on a Sunday: no miss.
        habit.tick(&[7]);
        habit.amount(8, 5).unwrap();
        assert_eq!(habit.calendar(9, 9), ".x.x.xx/o");
        assert_eq!(habit.dots(9), ".x.xx.o");
        assert_eq!(habit.streaks(9), (Days(4), Days(4)));
        assert_eq!(habit.streaks(10), (Days(0), Days(4)));
    }

    #[test]
    fn every_overdue_day_of_every_n_days_is_a_miss() {
        let habit = Fixture::new(march, 2, Kind::YesNo, Schedule::EveryDays(3));
        habit.tick(&[2, 5, 7, 10]);
        assert_eq!(habit.streaks(12), (Days(4), Days(4)));
        // Due on the 13th, done late on the 15th.
        assert_eq!(habit.streaks(13), (Days(4), Days(4)));
        habit.tick(&[15]);
        assert_eq!(habit.calendar(16, 16), ".x..x.x..x..!!x.");
        assert_eq!(habit.streaks(16), (Days(1), Days(4)));
        // Filling in the 13th leaves nothing overdue.
        habit.tick(&[13]);
        assert_eq!(habit.streaks(16), (Days(6), Days(6)));
    }

    #[test]
    fn a_weekly_streak_counts_weeks_that_reach_the_number() {
        let habit = Fixture::new(march, 2, Kind::YesNo, Schedule::TimesAWeek(2));
        habit.tick(&[2, 8, 9, 10, 11]);
        assert_eq!(habit.streaks(15), (Weeks(2), Weeks(2)));
        // The current week counts once it has two, and does not break the streak before.
        habit.tick(&[17]);
        assert_eq!(habit.streaks(22), (Weeks(2), Weeks(2)));
        habit.tick(&[22]);
        assert_eq!(habit.streaks(22), (Weeks(3), Weeks(3)));
        // Left with one it breaks the streak from Monday on.
        habit.clear(22);
        assert_eq!(habit.streaks(23), (Weeks(0), Weeks(2)));
        habit.tick(&[23, 24]);
        assert_eq!(habit.streaks(24), (Weeks(1), Weeks(2)));
        // A past day of it is never missed.
        assert_eq!(habit.calendar(25, 25), ".x.....xxxx.....x.....xx.");
    }

    #[test]
    fn the_week_of_creation_may_fall_short() {
        // Created on a Saturday, with two weeks filled in before it.
        let habit = Fixture::new(march, 21, Kind::YesNo, Schedule::TimesAWeek(3));
        habit.tick(&[9, 10, 11, 21, 23, 24, 25]);
        // The week from the 16th, that of the creation, has one.
        assert_eq!(habit.streaks(25), (Weeks(2), Weeks(2)));
        // The week from the 9th has two: a week before the creation has to reach it.
        habit.tick(&[2, 3, 4]);
        assert_eq!(habit.streaks(25), (Weeks(3), Weeks(3)));
        habit.clear(11);
        assert_eq!(habit.streaks(25), (Weeks(1), Weeks(1)));
    }

    #[test]
    fn a_skipped_day_is_not_due() {
        let habit = Fixture::new(march, 2, pages(10), Schedule::Daily);
        habit.tick(&[2, 3, 5]);
        habit.skip(4);
        assert_eq!(habit.calendar(6, 6), ".xxsxo");
        assert_eq!(habit.dots(6), "..xx.xo");
        assert_eq!(habit.streaks(6), (Days(3), Days(3)));
        // It leaves the lists and rings of its day.
        let four = day(&habit.store, march(4), march(6)).unwrap();
        assert_eq!((four.due.len(), four.not_due.len()), (0, 1));
        let week = week(&habit.store, march(4), march(6)).unwrap();
        assert_eq!((week[2].done, week[2].total), (0, 0));

        // Taken back, the day is missed again.
        crate::unskip(&habit.store, 1, &habit.id, march(4)).unwrap();
        assert_eq!(habit.streaks(6), (Days(1), Days(2)));
        // Skipping a done day clears its amount, ticking a skipped one clears the skip, an
        // amount of 0 leaves it.
        habit.skip(5);
        let detail = |n| {
            detail(&habit.store, &habit.id, march(n), march(n))
                .unwrap()
                .unwrap()
        };
        assert_eq!((detail(5).skipped, detail(5).amount), (true, 0));
        habit.amount(5, 0).unwrap();
        assert!(detail(5).skipped);
        habit.tick(&[5]);
        assert_eq!((detail(5).skipped, detail(5).amount), (false, 10));

        let future = skip(&habit.store, Uuid::now_v7, 1, march(6), &habit.id, march(7));
        assert!(matches!(future, Err(HabitError::FutureDay)));
    }

    #[test]
    fn a_skip_covers_its_day_of_every_n_days_and_its_whole_week() {
        let habit = Fixture::new(march, 2, Kind::YesNo, Schedule::EveryDays(3));
        habit.tick(&[2]);
        habit.skip(5);
        // Not done, so it is due again the day after.
        habit.tick(&[6]);
        assert_eq!(habit.calendar(7, 7), ".x..sx.");
        assert_eq!(habit.streaks(7), (Days(2), Days(2)));
        habit.clear(6);
        assert_eq!(habit.calendar(7, 7), ".x..s!o");

        let weekly = Fixture::new(march, 2, Kind::YesNo, Schedule::TimesAWeek(2));
        weekly.tick(&[2, 3, 9, 16, 17]);
        assert_eq!(weekly.streaks(17), (Weeks(1), Weeks(1)));
        weekly.skip(12);
        assert_eq!(weekly.streaks(17), (Weeks(2), Weeks(2)));
        // A skipped week that reaches the number counts.
        weekly.tick(&[10]);
        assert_eq!(weekly.streaks(17), (Weeks(3), Weeks(3)));
    }

    #[test]
    fn days_before_creation_count_and_break_but_are_not_missed() {
        let habit = Fixture::new(march, 10, Kind::YesNo, Schedule::Daily);
        habit.tick(&[5, 6, 8, 9, 10]);
        assert_eq!(habit.calendar(11, 11), "....xx.xxxo");
        assert_eq!(habit.streaks(11), (Days(3), Days(3)));
        habit.tick(&[7]);
        assert_eq!(habit.streaks(11), (Days(6), Days(6)));

        // The first schedule asks for Mondays only, a later one for every day.
        let mondays = Schedule::Weekdays(Weekdays::of(&[Weekday::Monday]));
        let habit = Fixture::new(march, 16, Kind::YesNo, mondays);
        habit.tick(&[2, 9, 16]);
        habit.change(17, Kind::YesNo, Schedule::Daily);
        assert_eq!(habit.streaks(17), (Days(3), Days(3)));
        habit.clear(9);
        assert_eq!(habit.streaks(17), (Days(1), Days(1)));

        // Every 3 days: the 5th to the 7th were overdue.
        let habit = Fixture::new(march, 10, Kind::YesNo, Schedule::EveryDays(3));
        habit.tick(&[2, 8, 10]);
        assert_eq!(habit.calendar(10, 10), ".x.....x.x");
        assert_eq!(habit.streaks(10), (Days(2), Days(2)));
    }

    #[test]
    fn a_changed_target_or_schedule_keeps_the_streak() {
        let habit = Fixture::new(march, 2, pages(10), Schedule::Daily);
        habit.tick(&[2, 3, 4]);
        habit.change(5, pages(50), Schedule::EveryDays(4));
        assert_eq!(habit.streaks(5), (Days(3), Days(3)));
        // Done with 10 on the 4th, so due on the 8th.
        habit.change(7, Kind::YesNo, Schedule::EveryDays(4));
        assert_eq!(habit.streaks(8), (Days(3), Days(3)));
        assert_eq!(habit.streaks(9), (Days(0), Days(3)));
    }

    #[test]
    fn a_changed_number_a_week_keeps_the_weeks_that_reached_theirs() {
        let habit = Fixture::new(march, 2, Kind::YesNo, Schedule::TimesAWeek(2));
        habit.tick(&[2, 3, 9, 10]);
        // The week from the 9th had its two when the number rose.
        habit.change(12, Kind::YesNo, Schedule::TimesAWeek(4));
        assert_eq!(habit.streaks(12), (Weeks(2), Weeks(2)));
        habit.tick(&[16, 17, 18]);
        assert_eq!(habit.streaks(22), (Weeks(2), Weeks(2)));
        assert_eq!(habit.streaks(23), (Weeks(0), Weeks(2)));
        // Lowered on the Sunday, three are enough.
        habit.change(22, Kind::YesNo, Schedule::TimesAWeek(3));
        assert_eq!(habit.streaks(23), (Weeks(3), Weeks(3)));
    }

    #[test]
    fn a_change_to_or_from_times_a_week_starts_again() {
        let habit = Fixture::new(march, 2, Kind::YesNo, Schedule::Daily);
        habit.tick(&[2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(habit.streaks(10), (Days(8), Days(8)));
        habit.change(10, Kind::YesNo, Schedule::TimesAWeek(2));
        assert_eq!(habit.streaks(10), (Weeks(0), Weeks(0)));
        // The week of the change has the 9th already.
        habit.tick(&[11, 16, 17]);
        assert_eq!(habit.streaks(17), (Weeks(2), Weeks(2)));
        // Back in days, the best is that of the days before.
        habit.change(18, Kind::YesNo, Schedule::Daily);
        assert_eq!(habit.streaks(18), (Days(0), Days(8)));
        habit.tick(&[18]);
        assert_eq!(habit.streaks(18), (Days(1), Days(8)));
    }

    #[test]
    fn an_archived_time_breaks_no_streak() {
        for (schedule, before, after) in [
            (Schedule::Daily, Days(3), Days(4)),
            (Schedule::TimesAWeek(2), Weeks(1), Weeks(2)),
        ] {
            let habit = Fixture::new(march, 2, Kind::YesNo, schedule);
            habit.tick(&[2, 3, 4]);
            archive(&habit.store, Uuid::now_v7, 1, march(5), &habit.id).unwrap();
            assert_eq!(habit.streaks(20).0, before);
            restore(&habit.store, Uuid::now_v7, 1, march(24), &habit.id).unwrap();
            habit.tick(&[24]);
            if schedule.is_weekly() {
                habit.tick(&[25]);
            }
            assert_eq!(habit.streaks(25).0, after);
        }
    }

    #[test]
    fn a_changed_type_keeps_a_skip() {
        let habit = Fixture::new(march, 2, pages(10), Schedule::Daily);
        habit.skip(2);
        habit.change(2, Kind::YesNo, Schedule::Daily);
        assert_eq!(habit.calendar(2, 2), ".s");
    }

    #[test]
    fn a_row_shows_the_streak_the_share_or_the_week() {
        let habit = Fixture::new(march, 2, pages(8000), Schedule::Daily);
        habit.tick(&[2, 3]);
        assert_eq!(habit.row(4, 4).progress, Progress::Streak(Days(2)));
        habit.amount(4, 6240).unwrap();
        assert_eq!(habit.row(4, 4).progress, Progress::Percent(78));
        habit.amount(4, 7999).unwrap();
        assert_eq!(habit.row(4, 4).progress, Progress::Percent(99));
        // On an earlier day the streak and the dots are still those of today.
        assert_eq!(habit.row(2, 5).progress, Progress::Streak(Days(0)));
        assert_eq!(habit.row(2, 5).dots, habit.row(5, 5).dots);
        assert_eq!(habit.dots(5), "...xxoo");

        let weekly = Fixture::new(march, 2, pages(10), Schedule::TimesAWeek(3));
        weekly.tick(&[2, 3, 4, 10, 12]);
        let week = |done| Progress::Week { done, times: 3 };
        assert_eq!(weekly.row(15, 15).progress, week(2));
        assert_eq!(weekly.dots(15), ".x.x..o");
        weekly.amount(15, 5).unwrap();
        assert_eq!(weekly.row(15, 15).progress, Progress::Percent(50));
        weekly.tick(&[15]);
        assert_eq!(weekly.row(15, 15).progress, Progress::Streak(Weeks(2)));
        assert_eq!(weekly.row(16, 16).progress, week(0));
    }

    #[test]
    fn days_from_before_skips_keep_their_amount() {
        let conn = Connection::open_in_memory().unwrap();
        let (first, later) = crate::MIGRATIONS.steps.split_first().unwrap();
        conn.execute_batch(first).unwrap();
        conn.execute_batch(
            "INSERT INTO habit VALUES ('h', 'Read', 'book', '2026-03-02', 1, NULL);
             INSERT INTO habit_rule VALUES
                ('r', 'h', '2026-03-02', 'count', 10, 'pages', 'daily', 0, 0, 1, NULL);
             INSERT INTO habit_day VALUES
                ('a', 'h', '2026-03-02', 10, 1, NULL),
                ('b', 'h', '2026-03-03', 4, 1, NULL),
                ('c', 'h', '2026-03-04', 10, 1, 2);",
        )
        .unwrap();
        for step in later {
            conn.execute_batch(step).unwrap();
        }
        let habit = crate::history::find(&conn, "h").unwrap().unwrap();
        let states: Vec<_> = (2..=4).map(|n| habit.state(march(n), march(4))).collect();
        let expected = [DayState::Done, DayState::PartlyDone, DayState::Open];
        assert_eq!(states, expected);
    }
}
