//! The workouts of a week from its typical week, fitted to its targets. The same input always gives
//! the same week.

use jiff::ToSpan;
use jiff::civil::Date;

use crate::Number;
use crate::plan::{DateDraft, DateKind, Kind, WeekDraft, WorkoutDraft, sunday_of};
use crate::spread::{Part, spread};
use crate::typical::TypicalWorkout;

pub(crate) const MINUTES_STEP: u32 = 5;
pub(crate) const CLIMB_STEP: u32 = 50;
const DISTANCE_STEP: u32 = 100;

pub(crate) struct Week<'a> {
    pub monday: Date,
    pub targets: &'a WeekDraft,
    /// Those of its typical week that are still to be placed.
    pub typical: Vec<&'a TypicalWorkout>,
    /// What stays: all until today, and what the user keeps.
    pub fixed: Vec<&'a WorkoutDraft>,
    pub dates: Vec<&'a DateDraft>,
}

/// Each new workout with the typical one it is from. Only days after `today` get any.
pub(crate) fn fill<'a>(week: &Week<'a>, today: Date) -> Vec<(&'a TypicalWorkout, WorkoutDraft)> {
    let day_of = |workout: &TypicalWorkout| {
        let days = workout.weekday.to_monday_zero_offset();
        week.monday.saturating_add(i32::from(days).days())
    };
    let is_marked = |day: Date, kind| {
        let mut dates = week.dates.iter().filter(|date| date.kind == kind);
        dates.any(|date| date.covers(day))
    };
    let races: Vec<_> = week
        .fixed
        .iter()
        .filter(|w| w.kind == Kind::Race)
        .map(|w| w.day)
        .collect();
    let has_place = |workout: &TypicalWorkout| {
        let day = day_of(workout);
        let is_race_day = races.contains(&day) || is_marked(day, DateKind::Race);
        let is_running = matches!(workout.kind, Kind::Run | Kind::Hike);
        day > today && !is_race_day && !(is_running && is_marked(day, DateKind::NoRunning))
    };
    let placed = week.typical.iter().filter(|workout| has_place(workout));
    let mut filled: Vec<_> = placed
        .map(|workout| (*workout, workout.on(day_of(workout))))
        .collect();

    let longest = week.targets.longest.filter(|longest| *longest > 0);
    for (_, long) in filled.iter_mut().filter(|(typical, _)| typical.is_long) {
        if let Some(longest) = longest {
            if let (Some(minutes), Some(distance @ 1..)) = (long.minutes, long.distance) {
                long.minutes = Some(scaled(
                    minutes,
                    longest,
                    distance,
                    MINUTES_STEP,
                    Number::WorkoutMinutes,
                ));
            }
            long.distance = Some(longest);
        }
    }

    if let Some(target) = week.targets.minutes {
        let takes = |typical: &TypicalWorkout, w: &WorkoutDraft| {
            let is_running = matches!(w.kind, Kind::Run | Kind::Hike);
            is_running && !w.is_hard && !typical.is_long
        };
        let counted = |w: &WorkoutDraft| w.minutes.filter(|_| w.kind.is_on_foot());
        fit(week, &mut filled, target, MINUTES_STEP, takes, counted)
            .into_iter()
            .for_each(|(workout, minutes)| {
                let minutes = minutes.min(Number::WorkoutMinutes.max());
                if let (Some(usual), Some(distance)) = (workout.minutes, workout.distance)
                    && usual != minutes
                {
                    workout.distance = Some(scaled(
                        distance,
                        minutes,
                        usual,
                        DISTANCE_STEP,
                        Number::WorkoutDistance,
                    ));
                }
                workout.minutes = Some(minutes);
            });
    }
    if let Some(target) = week.targets.climb {
        let takes = |_: &TypicalWorkout, w: &WorkoutDraft| !w.is_hard;
        let counted = |w: &WorkoutDraft| w.climb.filter(|_| w.kind.climbs());
        fit(week, &mut filled, target, CLIMB_STEP, takes, counted)
            .into_iter()
            .for_each(|(workout, climb)| workout.climb = Some(climb));
    }
    filled
}

/// Spreads what the week lacks of `target` over the new workouts that take some, and returns them
/// with their new size.
fn fit<'f>(
    week: &Week<'_>,
    filled: &'f mut [(&TypicalWorkout, WorkoutDraft)],
    target: u32,
    step: u32,
    takes: impl Fn(&TypicalWorkout, &WorkoutDraft) -> bool,
    counted: impl Fn(&WorkoutDraft) -> Option<u32>,
) -> Vec<(&'f mut WorkoutDraft, u32)> {
    let fixed: u32 = week.fixed.iter().filter_map(|w| counted(w)).sum();
    let (taking, others): (Vec<_>, Vec<_>) = filled
        .iter_mut()
        .partition(|(typical, w)| takes(typical, w) && counted(w).is_some_and(|usual| usual > 0));
    let others: u32 = others.iter().filter_map(|(_, w)| counted(w)).sum();
    let parts: Vec<_> = taking
        .iter()
        .map(|(typical, w)| Part {
            usual: counted(w).unwrap_or_default(),
            is_limited: !typical.is_long,
        })
        .collect();
    let sizes = spread(target.saturating_sub(fixed + others), &parts, step);
    let workouts = taking.into_iter().map(|(_, workout)| workout);
    workouts.zip(sizes).collect()
}

/// `value * new / old`, rounded to `step`.
fn scaled(value: u32, new: u32, old: u32, step: u32, number: Number) -> u32 {
    let (step, old) = (u64::from(step), u64::from(old));
    let steps = (u64::from(value) * u64::from(new) + old * step / 2) / (old * step);
    u32::try_from(steps * step)
        .unwrap_or(u32::MAX)
        .min(number.max())
}

impl DateDraft {
    pub(crate) fn covers(&self, day: Date) -> bool {
        (self.first_day..=self.last_day).contains(&day)
    }

    pub(crate) fn touches_week(&self, monday: Date) -> bool {
        self.first_day <= sunday_of(monday) && self.last_day >= monday
    }
}

#[cfg(test)]
mod tests {
    use hugin_store::Store;
    use jiff::civil::{Weekday, date};

    use super::*;
    use crate::fixture::{
        add_build_week, add_date, add_typical_week, add_workout, build, edit, minutes, store,
        typical, workout, workouts,
    };
    use crate::view::WeekState;
    use crate::{TypicalWorkout, save_week, week};

    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);
    const BEFORE: Date = date(2026, 12, 27);

    /// How far the hours and the climbing are off.
    fn off(store: &Store) -> (Option<i32>, Option<i32>) {
        match week(store, MONDAY, MONDAY).unwrap().state {
            WeekState::InPlan { targets, .. } => (targets.minutes.off, targets.climb.off),
            other => panic!("{other:?}"),
        }
    }

    fn save(store: &Store, today: Date, draft: WeekDraft) {
        let saved = save_week(store, &edit(today), MONDAY, draft).unwrap();
        assert_eq!(saved, crate::Saved::Done);
    }

    /// 5 h 20 with 600 m and 18 km:
    /// - The long run grows from 15 to 18 km, so from 100 to 120 minutes.
    /// - With the hard hour that makes 180, so 140 are left for the easy 40 and 60: 56 and 84,
    ///   rounded to 55 and 85. Their distance grows along.
    /// - 100 m are in the hard hour, so 500 are left for the usual 50, 100 and 150. That is more
    ///   than one and a half times as much: 50 cannot grow to 75, for that is no step, 100 becomes
    ///   150, and the long run takes the other 300.
    #[test]
    fn a_week_is_fitted_to_its_targets() {
        let store = store();
        add_build_week(&store);
        let draft = WeekDraft {
            climb: Some(600),
            longest: Some(18_000),
            ..build(320)
        };
        save(&store, BEFORE, draft);
        let filled = workouts(&store, MONDAY).into_iter().map(|w| w.draft);
        let filled: Vec<_> = filled
            .map(|w| {
                let size = [w.minutes, w.distance, w.climb].map(Option::unwrap);
                (w.day.day(), w.kind, size)
            })
            .collect();
        let expected = [
            (29, Kind::Run, [55, 8300, 50]),
            (30, Kind::Run, [60, 10_000, 100]),
            (31, Kind::Strength, [30, 0, 0]),
            (1, Kind::Run, [85, 12_800, 150]),
            (2, Kind::Bike, [90, 40_000, 300]),
            (3, Kind::Run, [120, 18_000, 300]),
        ];
        assert_eq!(filled, expected);
        assert_eq!(off(&store), (None, None));
    }

    #[test]
    fn a_week_without_targets_is_the_typical_one() {
        let store = store();
        add_build_week(&store);
        let draft = WeekDraft {
            minutes: None,
            ..build(0)
        };
        save(&store, BEFORE, draft);
        let usual = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), usual);
        assert_eq!(off(&store), (None, None));
    }

    #[test]
    fn what_the_limits_leave_is_said() {
        let store = store();
        add_build_week(&store);
        let easy = |target| {
            save(&store, BEFORE, build(target));
            let all = minutes(&store, MONDAY);
            ((all[0].1, all[3].1), off(&store).0)
        };
        // 160 minutes are fixed.
        assert_eq!(easy(310), ((60, 90), None));
        assert_eq!(easy(390), ((60, 90), Some(-80)));
        assert_eq!(easy(210), ((20, 30), None));
        assert_eq!(easy(100), ((20, 30), Some(110)));
        // Of the minutes themselves only the rounding is left.
        assert_eq!(easy(262), ((40, 60), None));
    }

    #[test]
    fn the_climbing_has_limits_without_a_long_workout() {
        let store = store();
        let easy = |weekday, climb| typical(weekday, Kind::Hike, 60, 5000, climb);
        let workouts = vec![
            easy(Weekday::Tuesday, 300),
            easy(Weekday::Thursday, 0),
            easy(Weekday::Saturday, 500),
        ];
        add_typical_week(&store, "Build", workouts);
        let climbs = |target| {
            let draft = WeekDraft {
                climb: Some(target),
                minutes: None,
                ..build(0)
            };
            save(&store, BEFORE, draft);
            let all = workouts_climb(&store);
            (all, off(&store).1)
        };
        // 375 and 625: the first of two equal rests is rounded up.
        assert_eq!(climbs(1000), (vec![400, 0, 600], None));
        assert_eq!(climbs(2000), (vec![450, 0, 750], Some(-800)));
        assert_eq!(climbs(0), (vec![150, 0, 250], Some(400)));
    }

    fn workouts_climb(store: &Store) -> Vec<u32> {
        let workouts = workouts(store, MONDAY).into_iter();
        workouts.filter_map(|w| w.draft.climb).collect()
    }

    #[test]
    fn what_a_limit_adds_is_taken_from_the_others() {
        let store = store();
        let climbs = [50, 50, 50, 300];
        let days = [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Thursday,
            Weekday::Saturday,
        ];
        let workouts = days.iter().zip(climbs);
        let workouts = workouts.map(|(day, climb)| typical(*day, Kind::Run, 60, 8450, climb));
        add_typical_week(&store, "Build", workouts.collect());
        // Two thirds would be 33, 33, 33 and 200, but 50 m have no smaller step.
        let draft = WeekDraft {
            climb: Some(300),
            ..build(240)
        };
        save(&store, BEFORE, draft);
        assert_eq!(workouts_climb(&store), [50, 50, 50, 150]);
        assert_eq!(off(&store), (None, None));
        // What keeps its time keeps its distance.
        let first = &crate::fixture::workouts(&store, MONDAY)[0].draft;
        assert_eq!(first.distance, Some(8450));
    }

    #[test]
    fn rounding_keeps_the_sum() {
        let store = store();
        let days = [Weekday::Tuesday, Weekday::Thursday, Weekday::Saturday];
        let workouts = days.map(|day| typical(day, Kind::Run, 45, 7000, 0));
        // A third of 140 is 46.7. A limit is never rounded away: 25 to 65 of 45 minutes.
        add_typical_week(&store, "Build", workouts.to_vec());
        for (target, expected) in [
            (140, [50, 45, 45]),
            (145, [50, 50, 45]),
            (67, [25, 25, 25]),
            (203, [65, 65, 65]),
        ] {
            save(&store, BEFORE, build(target));
            let all: Vec<_> = minutes(&store, MONDAY).iter().map(|m| m.1).collect();
            assert_eq!(all, expected, "{target}");
        }
    }

    #[test]
    fn a_race_and_days_without_running_leave_their_mark() {
        let store = store();
        add_build_week(&store);
        let saturday = date(2027, 1, 2);
        add_date(
            &store,
            "Away",
            DateKind::NoRunning,
            BEFORE,
            date(2026, 12, 31),
        );
        add_date(&store, "Hill Ride", DateKind::Race, saturday, saturday);
        // Before the week is planned the race cannot have a workout.
        save(&store, BEFORE, WeekDraft::default());
        let race = WorkoutDraft {
            minutes: Some(50),
            ..workout(date(2027, 1, 3), Kind::Race)
        };
        add_workout(&store, race);
        save(&store, BEFORE, build(130));
        // No runs on Tuesday and Wednesday, no bike on Saturday, no long run beside the race.
        assert_eq!(minutes(&store, MONDAY), [(4, 30), (5, 80), (7, 50)]);
    }

    #[test]
    fn only_days_after_today_are_filled() {
        let store = store();
        add_build_week(&store);
        save(&store, BEFORE, build(260));
        let usual = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), usual);
        // On Tuesday its 40 minutes stay, and Friday takes all that is missing.
        save(&store, date(2026, 12, 29), build(280));
        let fitted = [(2, 40), (3, 60), (4, 30), (5, 80), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), fitted);
        // Sunday is over.
        save(&store, date(2027, 1, 3), build(200));
        assert_eq!(minutes(&store, MONDAY), fitted);
    }

    #[test]
    fn a_long_workout_without_a_distance_keeps_its_time() {
        let store = store();
        let long = TypicalWorkout {
            is_long: true,
            distance: None,
            ..typical(Weekday::Sunday, Kind::Hike, 120, 0, 0)
        };
        add_typical_week(&store, "Build", vec![long]);
        let draft = WeekDraft {
            longest: Some(20_000),
            ..build(100)
        };
        save(&store, BEFORE, draft);
        let long = &workouts(&store, MONDAY)[0].draft;
        assert_eq!((long.minutes, long.distance), (Some(120), Some(20_000)));
    }
}
