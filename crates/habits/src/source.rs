//! Habits that complete themselves from the daily numbers Garmin publishes.

use hugin_store::metric;

use crate::HabitError;
use crate::rule::{Kind, Number};

/// What fills a habit's days.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Steps,
    /// The night's, without naps.
    Sleep,
    /// Vigorous ones count twice.
    IntensityMinutes,
    Floors,
    Workout {
        /// One of [`workout_types`](crate::workout_types), None for any.
        kind: Option<String>,
        /// How long one workout has to be.
        minutes: Option<u32>,
    },
}

/// Where the amount of a day comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    /// Garmin has no part in this day.
    Hand,
    /// By hand, in place of what Garmin says.
    HandOverGarmin,
    /// `so_far` until a sync after the day has completed it.
    Garmin { so_far: bool },
}

impl Source {
    /// The type of habit it makes.
    pub(crate) fn kind(&self, target: u32) -> Kind {
        let count = |unit: &str| Kind::Count {
            target,
            unit: unit.to_owned(),
        };
        match self {
            Self::Steps => count("steps"),
            Self::Floors => count("floors"),
            Self::IntensityMinutes => count("min"),
            Self::Sleep => Kind::Timed { minutes: target },
            Self::Workout { .. } => Kind::YesNo,
        }
    }

    pub(crate) fn check(&self) -> Result<(), HabitError> {
        if let Self::Workout {
            minutes: Some(minutes),
            ..
        } = self
        {
            Number::MinutesTarget.check(*minutes)?;
        }
        Ok(())
    }

    /// The `daily_metric` key of its values.
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Workout {
                kind: Some(kind), ..
            } => metric::workout(kind),
            _ => self.complete_key().to_owned(),
        }
    }

    /// The key that says which days are complete.
    pub(crate) fn complete_key(&self) -> &'static str {
        match self {
            Self::Steps => metric::STEPS,
            Self::Sleep => metric::SLEEP_MINUTES,
            Self::IntensityMinutes => metric::INTENSITY_MINUTES,
            Self::Floors => metric::FLOORS,
            Self::Workout { .. } => metric::WORKOUT,
        }
    }

    /// What a published value gives the day.
    pub(crate) fn amount(&self, value: f64) -> u32 {
        match self {
            Self::Workout { minutes, .. } => (value >= f64::from(minutes.unwrap_or(0))).into(),
            _ => value as u32,
        }
    }
}

/// All in March 2026, whose Mondays are 2, 9, 16, 23 and 30.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, draft, pages};
    use crate::streak::Streak::{Days, Weeks};
    use crate::{
        DayState, Draft, Schedule, archive, detail, month, restore, skip, start, streaks, unskip,
        update, use_garmin,
    };
    use jiff::ToSpan;
    use jiff::civil::{Date, date};
    use uuid::Uuid;

    fn march(day: i32) -> Date {
        date(2026, 3, 1).saturating_add((day - 1).days())
    }

    fn from(source: Source, target: u32, schedule: Schedule) -> Draft {
        Draft {
            source: Some(source),
            ..draft(pages(target), schedule)
        }
    }

    /// 8,000 steps a day, created on the 10th.
    fn steps(count_earlier: bool) -> Fixture {
        let draft = from(Source::Steps, 8000, Schedule::Daily);
        Fixture::with(march, 10, draft, count_earlier)
    }

    impl Fixture {
        fn publish(&self, key: &str, days: &[(i32, u32)]) {
            for (n, value) in days {
                let value = Some(f64::from(*value));
                metric::publish(self.store.conn(), march(*n), key, value).unwrap();
            }
        }

        /// The days from `first` on are there, as of a sync on `last`.
        fn synced(&self, key: &str, first: i32, last: i32) {
            metric::set_complete(self.store.conn(), key, march(first)..march(last)).unwrap();
        }

        /// The first days of March: `x` done, `/` partly done, `o` open, `!` missed, `s` skipped,
        /// `.` not due.
        fn marks(&self, today: i32) -> String {
            let month = month(&self.store, &self.id, march(1), march(today));
            let days = month.unwrap().unwrap().into_iter();
            let marks = days.map(|day| match day.state {
                DayState::Done => 'x',
                DayState::PartlyDone => '/',
                DayState::Open => 'o',
                DayState::Missed => '!',
                DayState::Skipped => 's',
                DayState::NotDue => '.',
                DayState::Future => ' ',
                other => panic!("{other:?}"),
            });
            marks.take(today as usize).collect()
        }

        fn current(&self, today: i32) -> crate::Streak {
            let streaks = streaks(&self.store, &self.id, march(today)).unwrap();
            streaks.unwrap().current
        }

        fn on(&self, n: i32) -> (u32, Origin) {
            let detail = detail(&self.store, &self.id, march(n), march(n))
                .unwrap()
                .unwrap();
            (detail.amount, detail.origin)
        }

        fn change_to(&self, today: i32, draft: Draft) {
            let store = &self.store;
            update(store, Uuid::now_v7, 1, march(today), &self.id, draft).unwrap();
        }
    }

    const GARMIN: Origin = Origin::Garmin { so_far: false };
    const SO_FAR: Origin = Origin::Garmin { so_far: true };

    #[test]
    fn each_source_sets_the_type_and_completes_a_day() {
        let count = |target, unit: &str| Kind::Count {
            target,
            unit: unit.to_owned(),
        };
        for (source, key, target, kind) in [
            (Source::Steps, metric::STEPS, 8000, count(8000, "steps")),
            (Source::Floors, metric::FLOORS, 10, count(10, "floors")),
            (
                Source::IntensityMinutes,
                metric::INTENSITY_MINUTES,
                30,
                count(30, "min"),
            ),
            (
                Source::Sleep,
                metric::SLEEP_MINUTES,
                450,
                Kind::Timed { minutes: 450 },
            ),
        ] {
            let draft = from(source.clone(), target, Schedule::Daily);
            let habit = Fixture::with(march, 2, draft, false);
            habit.publish(key, &[(2, target), (3, target - 1)]);
            assert_eq!(habit.marks(4), ".x/o", "{source:?}");
            assert_eq!(habit.on(3), (target - 1, SO_FAR));
            let form = crate::form(&habit.store, &habit.id, march(4)).unwrap();
            let draft = form.unwrap().draft;
            assert_eq!((draft.kind, draft.source), (kind, Some(source)));
            // It takes no timer.
            let timer = start(&habit.store, Uuid::now_v7, 1, march(4), &habit.id);
            assert!(timer.is_err());
        }
    }

    #[test]
    fn a_workout_counts_by_type_and_length() {
        let running = metric::workout("running");
        for (kind, minutes, marks) in [
            (None, None, ".xxxo"),
            (None, Some(30), ".x!xo"),
            (Some("running"), None, ".xx!o"),
            (Some("running"), Some(30), ".x!!o"),
        ] {
            let source = Source::Workout {
                kind: kind.map(str::to_owned),
                minutes,
            };
            let habit = Fixture::with(march, 2, from(source, 1, Schedule::Daily), false);
            habit.publish(metric::WORKOUT, &[(2, 30), (3, 0), (4, 90)]);
            habit.publish(&running, &[(2, 30), (3, 0)]);
            habit.synced(metric::WORKOUT, 1, 5);
            assert_eq!(habit.marks(5), marks);
        }
        let source = Source::Workout {
            kind: None,
            minutes: Some(0),
        };
        let rule = crate::rule::Rule::new(Kind::YesNo, Schedule::Daily, Some(source));
        assert!(matches!(rule, Err(HabitError::OutOfRange { .. })));
    }

    #[test]
    fn a_correction_takes_the_tick_back_but_not_one_by_hand() {
        let habit = steps(false);
        habit.publish(metric::STEPS, &[(10, 9000), (11, 9000), (12, 9000)]);
        habit.synced(metric::STEPS, 1, 13);
        habit.tick(&[11]);
        assert_eq!(habit.current(13), Days(3));
        for n in [10, 11] {
            metric::publish(habit.store.conn(), march(n), metric::STEPS, None).unwrap();
        }
        assert_eq!(habit.marks(13), ".........!xxo");
        assert_eq!(habit.current(13), Days(2));
    }

    #[test]
    fn what_is_entered_by_hand_wins_until_garmin_is_used_again() {
        let habit = steps(false);
        habit.publish(
            metric::STEPS,
            &[(10, 9000), (11, 9000), (12, 9000), (13, 10)],
        );
        habit.synced(metric::STEPS, 1, 14);
        habit.clear(10);
        skip(
            &habit.store,
            Uuid::now_v7,
            1,
            march(14),
            &habit.id,
            march(11),
        )
        .unwrap();
        habit.amount(12, 7000).unwrap();
        habit.tick(&[13]);
        assert_eq!(habit.marks(14), ".........!s/xo");
        for (n, amount) in [(10, 0), (11, 0), (12, 7000), (13, 8000)] {
            assert_eq!(habit.on(n), (amount, Origin::HandOverGarmin));
        }
        // An amount of 0 is one, too.
        habit.amount(13, 0).unwrap();
        assert_eq!(habit.on(13), (0, Origin::HandOverGarmin));

        for n in 10..=13 {
            use_garmin(&habit.store, 1, &habit.id, march(n)).unwrap();
        }
        assert_eq!(habit.marks(14), ".........xxx/o");
        assert_eq!(habit.on(13), (10, GARMIN));
        // A skip that is taken back leaves the day to Garmin.
        skip(
            &habit.store,
            Uuid::now_v7,
            1,
            march(14),
            &habit.id,
            march(11),
        )
        .unwrap();
        unskip(&habit.store, 1, &habit.id, march(11)).unwrap();
        assert_eq!(habit.on(11), (9000, GARMIN));
    }

    #[test]
    fn a_second_tap_on_the_circle_leaves_the_day_to_garmin_again() {
        let habit = steps(false);
        habit.publish(metric::STEPS, &[(10, 6000), (11, 9000)]);
        habit.tick(&[10]);
        assert_eq!(habit.on(10), (8000, Origin::HandOverGarmin));
        habit.clear(10);
        assert_eq!(habit.on(10), (6000, SO_FAR));
        // A third quick tap changes nothing.
        habit.clear(10);
        assert_eq!(habit.on(10), (6000, SO_FAR));
        // What Garmin made done is cleared by hand.
        habit.clear(11);
        assert_eq!(habit.on(11), (0, Origin::HandOverGarmin));
        // An amount by hand in its place comes back too.
        habit.amount(10, 7000).unwrap();
        habit.tick(&[10]);
        habit.clear(10);
        assert_eq!(habit.on(10), (7000, Origin::HandOverGarmin));
    }

    #[test]
    fn a_past_day_is_open_until_a_later_sync() {
        let habit = steps(false);
        habit.publish(metric::STEPS, &[(10, 9000), (11, 3000)]);
        habit.synced(metric::STEPS, 1, 11);
        // The 11th was synced before it was over.
        assert_eq!(habit.marks(13), ".........x/oo");
        assert_eq!(habit.current(13), Days(1));
        assert_eq!(
            (habit.on(10), habit.on(11)),
            ((9000, GARMIN), (3000, SO_FAR))
        );
        // Cleared by hand it is missed at once.
        habit.amount(12, 0).unwrap();
        assert_eq!(habit.marks(13), ".........x/!o");
        use_garmin(&habit.store, 1, &habit.id, march(12)).unwrap();

        habit.publish(metric::STEPS, &[(11, 8000)]);
        habit.synced(metric::STEPS, 1, 13);
        assert_eq!(habit.marks(13), ".........xx!o");
        assert_eq!(habit.current(13), Days(0));
    }

    #[test]
    fn an_open_day_breaks_no_other_schedule_either() {
        let every = from(Source::Steps, 8000, Schedule::EveryDays(2));
        let habit = Fixture::with(march, 2, every, false);
        habit.publish(metric::STEPS, &[(2, 8000)]);
        habit.synced(metric::STEPS, 1, 4);
        assert_eq!(habit.marks(6), ".x.ooo");
        assert_eq!(habit.current(6), Days(1));
        habit.synced(metric::STEPS, 1, 5);
        assert_eq!(habit.current(6), Days(0));

        let weekly = from(Source::Steps, 8000, Schedule::TimesAWeek(2));
        let habit = Fixture::with(march, 2, weekly, false);
        habit.publish(metric::STEPS, &[(2, 8000), (3, 8000), (9, 8000)]);
        habit.synced(metric::STEPS, 1, 15);
        assert_eq!(habit.current(17), Weeks(1));
        habit.synced(metric::STEPS, 1, 16);
        assert_eq!(habit.current(17), Weeks(0));
    }

    #[test]
    fn only_the_days_a_habit_was_due_on_follow_it() {
        // The 9th is a Monday. `x` done, `o` not done.
        let looks = |schedule| {
            let habit = Fixture::with(march, 9, from(Source::Steps, 8000, schedule), false);
            habit.publish(
                metric::STEPS,
                &[(9, 8000), (11, 8000), (12, 8000), (14, 8000)],
            );
            habit.synced(metric::STEPS, 1, 15);
            let days = march(8)..=march(18);
            let mut followed = crate::followed(&habit.store, days, march(17)).unwrap();
            let days = followed.remove(0).days;
            let mark = |n| match days.iter().find(|(day, _)| *day == march(n)) {
                Some((_, done)) => {
                    if *done {
                        'x'
                    } else {
                        'o'
                    }
                }
                None => '.',
            };
            (8..=18).map(mark).collect::<String>()
        };
        assert_eq!(looks(Schedule::Daily), ".xoxxox....");
        // Done twice by the 11th, the week asks for no more.
        assert_eq!(looks(Schedule::TimesAWeek(2)), ".xox.......");
        assert_eq!(looks(Schedule::EveryDays(2)), ".x.x..x....");
    }

    #[test]
    fn looking_back_leaves_out_the_days_that_say_nothing() {
        // `x` done, `o` not done.
        let looks = |habit: &Fixture, today| {
            let days = march(1)..=march(9);
            let days = crate::records(&habit.store, days, march(today)).unwrap();
            let marks = days.iter().map(|(_, records)| match records.first() {
                Some(record) if record.done => 'x',
                Some(_) => 'o',
                None => '.',
            });
            marks.collect::<String>()
        };
        for (schedule, expected) in [
            // Created on the 3rd, skipped on the 5th, up to the 6th on the phone.
            (Schedule::Daily, "..xo.o..."),
            (Schedule::TimesAWeek(3), "..xo.o..."),
            (Schedule::EveryDays(3), "..x..o..."),
        ] {
            let habit = Fixture::with(march, 3, from(Source::Steps, 8000, schedule), true);
            habit.publish(metric::STEPS, &[(1, 9000), (3, 8000), (6, 100), (7, 4000)]);
            let (store, id) = (&habit.store, &habit.id);
            crate::skip(store, uuid::Uuid::now_v7, 1, march(9), id, march(5)).unwrap();
            habit.synced(metric::STEPS, 1, 7);
            assert_eq!(looks(&habit, 9), expected, "{schedule:?}");
            // Done is done, also today and before the watch is through with the day.
            habit.publish(metric::STEPS, &[(7, 8000), (9, 8000)]);
            let expected = format!("{}x.x", &expected[..6]);
            assert_eq!(looks(&habit, 9), expected, "{schedule:?}");
        }
        let archived = Fixture::new(march, 1, pages(10), Schedule::Daily);
        crate::archive(
            &archived.store,
            uuid::Uuid::now_v7,
            1,
            march(4),
            &archived.id,
        )
        .unwrap();
        assert_eq!(looks(&archived, 9), "ooo......");
    }

    #[test]
    fn earlier_days_count_under_the_first_rule_or_not_at_all() {
        let days = [(6, 9000), (7, 5000), (8, 8000), (9, 8000), (10, 8000)];
        for (count_earlier, marks, current) in [
            (true, ".....x/xxx", Days(3)),
            (false, ".........x", Days(1)),
        ] {
            let habit = steps(count_earlier);
            habit.publish(metric::STEPS, &days);
            habit.synced(metric::STEPS, 1, 10);
            assert_eq!(habit.marks(10), marks);
            assert_eq!(habit.current(10), current);
            // By hand they can be filled either way.
            habit.tick(&[7]);
            assert_eq!(habit.on(7).0, 8000);
            habit.amount(7, 0).unwrap();
            let origin = if count_earlier {
                Origin::HandOverGarmin
            } else {
                Origin::Hand
            };
            assert_eq!(habit.on(7), (0, origin));
        }

        // A higher target on the first day leaves the days before, also those imported later.
        let habit = steps(true);
        habit.change_to(10, from(Source::Steps, 9000, Schedule::Daily));
        habit.publish(metric::STEPS, &days);
        assert_eq!(habit.marks(10), ".....x/xx/");
    }

    #[test]
    fn a_changed_source_applies_from_today() {
        let habit = steps(false);
        habit.publish(metric::STEPS, &[(10, 8000), (11, 8000), (12, 8000)]);
        habit.publish(metric::FLOORS, &[(10, 1), (11, 1), (12, 9)]);
        habit.synced(metric::STEPS, 1, 12);
        habit.change_to(12, from(Source::Floors, 10, Schedule::Daily));
        assert_eq!(habit.marks(12), ".........xx/");
        habit.change_to(12, from(Source::Floors, 9, Schedule::Daily));
        assert_eq!(habit.current(12), Days(3));

        // By hand from now on: a day that was done stays done.
        habit.change_to(12, draft(pages(10), Schedule::Daily));
        assert_eq!(habit.on(12), (10, Origin::Hand));
        // Also back at Garmin, but what was only begun by hand goes.
        habit.change_to(12, from(Source::Steps, 9000, Schedule::Daily));
        assert_eq!(habit.on(12), (9000, Origin::HandOverGarmin));
        habit.change_to(13, draft(pages(10), Schedule::Daily));
        habit.amount(13, 5).unwrap();
        habit.change_to(13, from(Source::Steps, 9000, Schedule::Daily));
        assert_eq!(habit.on(13), (0, SO_FAR));
        assert_eq!(habit.marks(13), ".........xxxo");
    }

    #[test]
    fn garmin_fills_no_archived_day() {
        let habit = steps(true);
        habit.publish(metric::STEPS, &[9, 10, 11, 12, 13].map(|n| (n, 8000)));
        archive(&habit.store, Uuid::now_v7, 1, march(11), &habit.id).unwrap();
        assert_eq!(habit.current(12), Days(2));
        restore(&habit.store, Uuid::now_v7, 1, march(13), &habit.id).unwrap();
        assert_eq!(habit.marks(13), "........xx..x");
    }
}
