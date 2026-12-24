//! What the workouts of this week burn beside what the weeks before did, published for the calories
//! of `nutrition`. All of it is without what the body burns at rest.

use std::collections::HashSet;
use std::ops::Range;

use hugin_store::{Store, activity, metric};
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::Transaction;

use crate::TrainingError;
use crate::activity::Activity;
use crate::actual::{Actual, Completing, Outcome};
use crate::plan::{Kind, Plan, WorkoutDraft, monday_of};

/// The days before Monday that say what is usual.
const USUAL_DAYS: i32 = 28;

/// The days before Monday whose activities say what an hour of a type burns.
const PACE_DAYS: i32 = 90;

/// With fewer activities of a type the usual values are not the own ones.
const LEAST_ACTIVITIES: usize = 3;

/// What the body burns at rest, in kcal per kg and hour.
const REST: f64 = 1.0;

/// What something takes and burns.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Effort {
    minutes: f64,
    kcal: f64,
}

impl Effort {
    fn sum(efforts: impl Iterator<Item = Self>) -> Self {
        efforts.fold(Self::default(), |sum, effort| Self {
            minutes: sum.minutes + effort.minutes,
            kcal: sum.kcal + effort.kcal,
        })
    }
}

/// How the workouts of one type usually are.
struct Pace {
    /// What an hour burns.
    kcal: f64,
    /// How far an hour leads.
    metres: f64,
    /// How long one is.
    hours: f64,
}

impl Pace {
    fn of(kind: Kind, done: &[&Activity], kg: f64) -> Self {
        let same = done.iter().filter(|a| a.kind == done_as(kind));
        let timed = || same.clone().filter_map(|a| Some((a, hours(a)?)));
        let (kcal_per_kg, metres) = match kind {
            Kind::Run | Kind::Race => (8.0, 10_000.0),
            Kind::Touring => (7.0, 4000.0),
            Kind::Bike => (6.0, 20_000.0),
            Kind::Hike => (5.0, 4000.0),
            Kind::Strength | Kind::Other | Kind::Rest => (4.0, 4000.0),
        };
        let kcal = usual(timed().filter_map(|(a, hours)| Some(a.kcal? / hours)));
        Self {
            kcal: kcal.map_or(kcal_per_kg * kg, |kcal| (kcal - REST * kg).max(0.0)),
            metres: usual(timed().filter_map(|(a, hours)| Some(a.metres? / hours)))
                .unwrap_or(metres),
            hours: usual(timed().map(|(_, hours)| hours)).unwrap_or(1.0),
        }
    }

    /// How long something takes, else how far it leads at the usual speed.
    fn hours(&self, seconds: Option<f64>, metres: Option<f64>) -> Option<f64> {
        let hours = seconds.filter(|s| *s > 0.0).map(|s| s / 3600.0);
        let by_distance = metres.filter(|m| *m > 0.0).map(|m| m / self.metres);
        hours.or(by_distance)
    }

    /// Of a workout as it is planned, as long as usual if it does not say.
    fn planned(&self, workout: &WorkoutDraft) -> Effort {
        let seconds = workout.minutes.map(|minutes| f64::from(minutes) * 60.0);
        let hours = self.hours(seconds, workout.distance.map(f64::from));
        let hours = hours.unwrap_or(self.hours);
        Effort {
            minutes: hours * 60.0,
            kcal: hours * self.kcal,
        }
    }
}

/// What an activity took and burned. `done` says how its type usually is.
fn effort_of(activity: &Activity, done: &[&Activity], kg: f64) -> Effort {
    let pace = Pace::of(activity.kind, done, kg);
    let hours = pace.hours(activity.seconds, activity.metres).unwrap_or(0.0);
    Effort {
        minutes: hours * 60.0,
        kcal: match activity.kcal {
            Some(kcal) => (kcal - REST * kg * hours).max(0.0),
            None => hours * pace.kcal,
        },
    }
}

/// What the activities of a planned type are.
fn done_as(kind: Kind) -> Kind {
    // An activity is never a race, but a run.
    if kind == Kind::Race { Kind::Run } else { kind }
}

fn hours(activity: &Activity) -> Option<f64> {
    let seconds = activity.seconds.filter(|s| *s > 0.0)?;
    Some(seconds / 3600.0)
}

/// The median, None for too few.
fn usual(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut values: Vec<_> = values.collect();
    if values.len() < LEAST_ACTIVITIES {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let (low, high) = ((values.len() - 1) / 2, values.len() / 2);
    Some((values[low] + values[high]) / 2.0)
}

/// Publishes what each day of this week burns as it is planned by now, and once what a usual week
/// does. Called after [`crate::adapt`]. `kg` is the body weight; without one, or without workouts
/// this week, nothing is planned.
pub fn publish_burn(store: &Store, today: Date, kg: Option<f64>) -> Result<(), TrainingError> {
    let tx = store.conn().unchecked_transaction()?;
    let monday = monday_of(today);
    let plan = Plan::adapted(&tx)?;
    let actual = Actual::load(&tx)?;
    let completing = actual.completing(&plan.workouts);
    let first = actual.activities.iter().map(|a| a.day).min();
    let done = trained(&actual, &completing, before(monday, PACE_DAYS));
    let planned = kg.and_then(|kg| planned(&plan, &actual, &completing, today, &done, kg));
    let mut values = Vec::new();
    for offset in 0..7 {
        let day = monday.saturating_add(offset.days());
        let effort = planned.map(|days| days[offset as usize]);
        values.push((day, metric::PLANNED_KCAL, effort.map(|e| e.kcal)));
        values.push((day, metric::PLANNED_MINUTES, effort.map(|e| e.minutes)));
    }
    // It stays as it is for the week, whatever becomes of the activities.
    let is_new = metric::values(&tx, metric::USUAL_KCAL, monday, monday)?.is_empty();
    if let Some(kg) = kg.filter(|_| is_new && planned.is_some())
        && first.is_some_and(|first| first <= monday.saturating_sub(USUAL_DAYS.days()))
        && metric::complete(&tx, activity::COMPLETE)?.is_some_and(|days| days.end >= monday)
    {
        let week = usual_week(&done, monday, kg);
        values.push((monday, metric::USUAL_KCAL, Some(week.kcal)));
        values.push((monday, metric::USUAL_MINUTES, Some(week.minutes)));
    }
    // It can fail on a full phone. The calories then stay as they were.
    let _ = write(tx, &values);
    Ok(())
}

fn before(monday: Date, days: i32) -> Range<Date> {
    monday.saturating_sub(days.days())..monday
}

/// What was done in `days` of what a plan can hold: a walk or yoga only if it completed a workout.
fn trained<'a>(
    actual: &'a Actual,
    completing: &Completing<'_>,
    days: Range<Date>,
) -> Vec<&'a Activity> {
    let planned: HashSet<i64> = completing.values().map(|a| a.id).collect();
    let in_days = actual.activities.iter().filter(|a| days.contains(&a.day));
    in_days
        .filter(|a| a.is_always_training() || planned.contains(&a.id))
        .collect()
}

/// The days of this week as the screens show them, None without workouts. One that was missed, done
/// shorter or as another type counts with what was done: what makes up for it is on other days.
fn planned(
    plan: &Plan,
    actual: &Actual,
    completing: &Completing<'_>,
    today: Date,
    done: &[&Activity],
    kg: f64,
) -> Option<[Effort; 7]> {
    let monday = monday_of(today);
    let is_in_plan = plan.weeks.iter().any(|(m, _)| *m == monday);
    let of_week = plan.workouts.iter();
    let mut of_week = of_week
        .filter(|w| is_in_plan && monday_of(w.draft.day) == monday)
        .peekable();
    of_week.peek()?;
    let mut days = [Effort::default(); 7];
    for workout in of_week {
        let draft = &workout.draft;
        let effort = match actual.outcome(workout, completing, today) {
            None | Some(Outcome::Skipped | Outcome::NotDone) => continue,
            Some(Outcome::Done {
                activity: Some(activity),
                is_shorter,
                ..
            }) if is_shorter || activity.kind != done_as(draft.kind) => {
                effort_of(&activity, done, kg)
            }
            Some(_) => Pace::of(draft.kind, done, kg).planned(draft),
        };
        let day = &mut days[draft.day.weekday().to_monday_zero_offset() as usize];
        *day = Effort::sum([*day, effort].into_iter());
    }
    Some(days)
}

/// The average of the four weeks before `monday`. `done` is what was done before it.
fn usual_week(done: &[&Activity], monday: Date, kg: f64) -> Effort {
    let recent = before(monday, USUAL_DAYS);
    let recent = done.iter().filter(|a| recent.contains(&a.day));
    let all = Effort::sum(recent.map(|activity| effort_of(activity, done, kg)));
    Effort {
        minutes: all.minutes / 4.0,
        kcal: all.kcal / 4.0,
    }
}

/// Writes the values that are new.
fn write(tx: Transaction<'_>, values: &[(Date, &str, Option<f64>)]) -> rusqlite::Result<()> {
    for (day, key, value) in values {
        if metric::values(&tx, key, *day, *day)?.first() != value.as_ref() {
            metric::publish(&tx, *day, key, *value)?;
        }
    }
    tx.commit()
}

#[cfg(test)]
mod tests {
    use hugin_store::activity::Activity as Published;
    use jiff::civil::{Weekday, date};
    use uuid::Uuid;

    use super::*;
    use crate::fixture::{
        add_typical_week, add_weeks, add_workout, done, edit, publish, store, typical, workout,
        workouts,
    };
    use crate::{
        Condition, Relief, WeekDraft, WorkoutDraft, adapt, delete_workout, make_easier, save_week,
        save_workout,
    };

    const KG: f64 = 80.0;

    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(offset.days())
    }

    fn burned(id: i64, day: Date, sport: &str, minutes: u32, kcal: f64) -> Published {
        Published {
            kcal: Some(kcal),
            ..done(id, day, sport, minutes, minutes * 200)
        }
    }

    fn upload(store: &Store, until: Date) {
        let days = date(2026, 1, 1)..until;
        metric::set_complete(store.conn(), activity::COMPLETE, days).unwrap();
    }

    /// Three runs in each of the four weeks before, of an hour, 12 km and 800 kcal. With the plan
    /// of this week still empty.
    fn trained() -> Store {
        let store = store();
        for week in 1..=4 {
            for run in 0..3 {
                let run_day = day(2 * run - 7 * week);
                let id = i64::from(10 * week + run);
                publish(&store, &burned(id, run_day, "running", 60, 800.0));
            }
        }
        upload(&store, MONDAY);
        add_weeks(&store, &[MONDAY]);
        store
    }

    fn timed(offset: i32, kind: Kind, minutes: u32) -> WorkoutDraft {
        WorkoutDraft {
            minutes: Some(minutes),
            ..workout(day(offset), kind)
        }
    }

    fn all(store: &Store, key: &str) -> Vec<u32> {
        let values = metric::values(store.conn(), key, MONDAY, day(6)).unwrap();
        values
            .into_iter()
            .map(|value| value.round() as u32)
            .collect()
    }

    /// The kcal of each day of the week, as of the day `today` of it.
    fn planned(store: &Store, today: i32) -> Vec<u32> {
        publish_burn(store, day(today), Some(KG)).unwrap();
        all(store, metric::PLANNED_KCAL)
    }

    /// The kcal and minutes of a usual week.
    fn usual(store: &Store) -> Option<(u32, u32)> {
        let [kcal, minutes] =
            [metric::USUAL_KCAL, metric::USUAL_MINUTES].map(|key| all(store, key));
        Some((*kcal.first()?, *minutes.first()?))
    }

    /// An hour of running burns 800 - 80 = 720 kcal, so a usual week 3 * 720 = 2160.
    ///
    /// - Tuesday: an hour, 720.
    /// - Wednesday: 18 km at 12 km an hour are 1.5 h, 1080.
    /// - Thursday: 45 min of strength without own ones, 0.75 * 4 * 80 = 240.
    /// - Saturday: a hike of 4 h without own ones, 4 * 5 * 80 = 1600, and a race of 30 min, 360.
    #[test]
    fn a_hard_week_worked_out_by_hand() {
        let store = trained();
        add_workout(&store, timed(1, Kind::Run, 60));
        let far = WorkoutDraft {
            distance: Some(18_000),
            ..workout(day(2), Kind::Run)
        };
        add_workout(&store, far);
        add_workout(&store, timed(3, Kind::Strength, 45));
        add_workout(&store, timed(5, Kind::Hike, 240));
        add_workout(&store, timed(5, Kind::Race, 30));
        add_workout(&store, workout(day(6), Kind::Rest));
        assert_eq!(planned(&store, 0), [0, 720, 1080, 240, 0, 1960, 0]);
        let minutes = all(&store, metric::PLANNED_MINUTES);
        assert_eq!(minutes, [0, 60, 90, 45, 0, 270, 0]);
        assert_eq!(usual(&store), Some((2160, 180)));
    }

    #[test]
    fn a_light_week_worked_out_by_hand() {
        let store = trained();
        // 40 min of 720 kcal an hour. The usual 60 min count for a run without a size.
        add_workout(&store, timed(1, Kind::Run, 40));
        add_workout(&store, workout(day(4), Kind::Run));
        assert_eq!(planned(&store, 0), [0, 480, 0, 0, 720, 0, 0]);
        assert_eq!(usual(&store), Some((2160, 180)));
    }

    #[test]
    fn three_own_activities_say_what_an_hour_burns() {
        let after = |kcal: &[f64], minutes| {
            let store = store();
            add_weeks(&store, &[MONDAY]);
            add_workout(&store, timed(0, Kind::Bike, 60));
            for (id, kcal) in (1..).zip(kcal) {
                publish(&store, &burned(id, day(-90), "cycling", minutes, *kcal));
            }
            // Too old, and of this week.
            publish(&store, &burned(8, day(-91), "cycling", 60, 9000.0));
            publish(&store, &burned(9, day(0), "cycling", 60, 9000.0));
            planned(&store, 0)[0]
        };
        // 6 * 80
        assert_eq!(after(&[700.0, 900.0], 60), 480);
        assert_eq!(after(&[700.0, 900.0, 5000.0], 60), 820);
        assert_eq!(after(&[700.0, 900.0, 100.0, 1000.0], 60), 720);
        // 400 in half an hour are 800 in one.
        assert_eq!(after(&[400.0; 3], 30), 720);
        // Never less than nothing.
        assert_eq!(after(&[50.0; 3], 60), 0);
    }

    #[test]
    fn walks_say_what_a_hike_burns_only_where_they_were_planned() {
        let store = store();
        add_weeks(&store, &[MONDAY, day(-7)]);
        add_workout(&store, timed(0, Kind::Hike, 60));
        for offset in [-7, -6, -5] {
            let id = i64::from(10 + offset);
            publish(&store, &burned(id, day(offset), "walking", 60, 280.0));
        }
        assert_eq!(planned(&store, 0)[0], 400);
        for offset in [-7, -6, -5] {
            add_workout(&store, timed(offset, Kind::Hike, 60));
        }
        assert_eq!(planned(&store, 0)[0], 200);
    }

    #[test]
    fn the_defaults_go_by_type_and_weight() {
        for (kind, kcal) in [
            (Kind::Run, 640),
            (Kind::Race, 640),
            (Kind::Touring, 560),
            (Kind::Bike, 480),
            (Kind::Hike, 400),
            (Kind::Strength, 320),
            (Kind::Other, 320),
            (Kind::Rest, 0),
        ] {
            let store = store();
            add_weeks(&store, &[MONDAY]);
            add_workout(&store, timed(0, kind, 60));
            assert_eq!(planned(&store, 0)[0], kcal, "{kind:?}");
        }
    }

    #[test]
    fn a_usual_week_counts_the_training_of_28_days() {
        let store = trained();
        let week_before = day(-7);
        add_weeks(&store, &[week_before]);
        for (offset, kind) in [(-1, Kind::Other), (-3, Kind::Hike)] {
            add_workout(&store, timed(offset, kind, 60));
        }
        // Neither yoga nor a walk that was not planned.
        publish(&store, &burned(5, day(-2), "yoga", 60, 500.0));
        publish(&store, &burned(6, day(-4), "casual_walking", 60, 500.0));
        // A hike counts anyway, a walk of 480 kcal instead of one.
        publish(&store, &burned(7, day(-6), "hiking", 60, 480.0));
        publish(&store, &burned(8, day(-3), "walking", 60, 480.0));
        // The first day of the four weeks has a run already. Neither the day before nor this Monday.
        publish(&store, &burned(1, day(-29), "running", 60, 5000.0));
        publish(&store, &burned(2, day(0), "running", 60, 5000.0));
        // 2 h of yoga without kcal are 2 * 4 * 80, 1 h of touring with 1000 are 920.
        publish(&store, &done(3, day(-1), "yoga", 115, 0));
        publish(
            &store,
            &burned(4, day(-28), "backcountry_skiing", 60, 1000.0),
        );
        add_workout(&store, timed(1, Kind::Run, 60));
        planned(&store, 0);
        let more = [640, 920, 400, 400].iter().sum::<u32>() / 4;
        assert_eq!(usual(&store), Some((2160 + more, 180 + 5 * 60 / 4)));
    }

    #[test]
    fn a_usual_week_needs_28_days_and_the_watch() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        add_workout(&store, timed(1, Kind::Run, 60));
        let is_known = || {
            planned(&store, 0);
            usual(&store).is_some()
        };
        upload(&store, MONDAY);
        assert!(!is_known());
        publish(&store, &burned(1, day(-27), "running", 60, 800.0));
        assert!(!is_known());
        publish(&store, &burned(2, day(-28), "running", 60, 800.0));
        // Sunday is not uploaded to its end.
        upload(&store, day(-1));
        assert!(!is_known());
        upload(&store, MONDAY);
        assert!(is_known());
    }

    #[test]
    fn a_usual_week_stays_until_the_next_one() {
        let store = trained();
        add_workout(&store, timed(1, Kind::Run, 60));
        planned(&store, 0);
        publish(&store, &burned(1, day(-3), "running", 60, 5000.0));
        planned(&store, 3);
        assert_eq!(usual(&store), Some((2160, 180)));
        // The next one is worked out anew, with (9 * 720 + 4920) / 4.
        add_weeks(&store, &[day(7)]);
        add_workout(&store, timed(8, Kind::Run, 60));
        upload(&store, day(7));
        publish_burn(&store, day(7), Some(KG)).unwrap();
        let next = metric::values(store.conn(), metric::USUAL_KCAL, day(7), day(7)).unwrap();
        assert_eq!(next, [2850.0]);
        assert_eq!(usual(&store), Some((2160, 180)));
    }

    #[test]
    fn nothing_is_planned_without_a_week_its_workouts_or_a_weight() {
        let store = trained();
        assert!(planned(&store, 0).is_empty());
        let id = add_workout(&store, timed(1, Kind::Run, 60));
        publish_burn(&store, MONDAY, None).unwrap();
        assert!(all(&store, metric::PLANNED_KCAL).is_empty());
        assert_eq!(usual(&store), None);
        assert_eq!(planned(&store, 0).len(), 7);
        delete_workout(&store, 1, &id).unwrap();
        assert!(planned(&store, 0).is_empty());
        assert!(all(&store, metric::PLANNED_MINUTES).is_empty());
        // A week of rest is planned.
        add_workout(&store, workout(day(1), Kind::Rest));
        assert_eq!(planned(&store, 0), [0; 7]);
        // Another week does not count.
        publish_burn(&store, day(7), Some(KG)).unwrap();
        let next = metric::values(store.conn(), metric::PLANNED_KCAL, day(7), day(13));
        assert!(next.unwrap().is_empty());
    }

    #[test]
    fn it_follows_what_is_moved_changed_and_skipped() {
        let store = trained();
        let id = add_workout(&store, timed(1, Kind::Run, 60));
        add_workout(&store, timed(5, Kind::Run, 120));
        assert_eq!(planned(&store, 0), [0, 720, 0, 0, 0, 1440, 0]);
        save_workout(&store, &id, 1, None, timed(3, Kind::Run, 30)).unwrap();
        assert_eq!(planned(&store, 0), [0, 0, 0, 360, 0, 1440, 0]);
        let relieve = |relief| make_easier(&store, Uuid::now_v7(), 1, &id, relief).unwrap();
        relieve(Some(Relief::Rest));
        assert_eq!(planned(&store, 0), [0, 0, 0, 0, 0, 1440, 0]);
        // An easy one takes as long.
        relieve(Some(Relief::Easy));
        assert_eq!(planned(&store, 0), [0, 0, 0, 360, 0, 1440, 0]);
    }

    #[test]
    fn what_was_done_as_another_type_counts_as_that() {
        let store = trained();
        add_workout(&store, timed(1, Kind::Run, 120));
        assert_eq!(planned(&store, 1)[1], 1440);
        // 200 - 80 * 50 / 60, less than half of the run.
        publish(&store, &burned(1, day(1), "walking", 50, 200.0));
        assert_eq!(planned(&store, 1)[1], 133);
        assert_eq!(all(&store, metric::PLANNED_MINUTES)[1], 50);
        // Long enough for the run, but still a walk: 400 - 80 * 100 / 60.
        publish(&store, &burned(1, day(1), "walking", 100, 400.0));
        assert_eq!(planned(&store, 1)[1], 267);
        // Without kcal it is 5 * 80 an hour.
        publish(&store, &done(1, day(1), "walking", 60, 5000));
        assert_eq!(planned(&store, 1)[1], 400);
        // A run counts as planned, and so does a race that was run.
        publish(&store, &burned(1, day(1), "running", 100, 400.0));
        assert_eq!(planned(&store, 1)[1], 1440);
        add_workout(&store, timed(2, Kind::Race, 60));
        publish(&store, &burned(2, day(2), "trail_running", 50, 100.0));
        assert_eq!(planned(&store, 2)[2], 720);
    }

    #[test]
    fn what_makes_up_for_a_missed_workout_counts_once() {
        let store = trained();
        let easy = |weekday, minutes| typical(weekday, Kind::Run, minutes, 0, 0);
        let easy = vec![easy(Weekday::Tuesday, 30), easy(Weekday::Saturday, 60)];
        add_typical_week(&store, "Base", easy);
        let week = WeekDraft {
            minutes: Some(90),
            typical_week: Some("Base".to_owned()),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(day(-1)), MONDAY, week).unwrap();
        let on_wednesday = || {
            adapt(&store, day(2), Condition::default()).unwrap();
            planned(&store, 2)
        };
        // Nobody knows yet about Tuesday.
        assert_eq!(on_wednesday(), [0, 360, 0, 0, 0, 720, 0]);
        upload(&store, day(2));
        assert_eq!(on_wednesday(), [0, 0, 0, 0, 0, 1080, 0]);
        assert_eq!(workouts(&store, MONDAY)[1].draft.minutes, Some(90));
        // 10 of the 30 min were done, with 100 - 80 / 6 kcal.
        publish(&store, &burned(1, day(1), "running", 10, 100.0));
        assert_eq!(on_wednesday(), [0, 87, 0, 0, 0, 960, 0]);
        // More than planned is not planned.
        publish(&store, &burned(1, day(1), "running", 90, 1200.0));
        assert_eq!(on_wednesday(), [0, 360, 0, 0, 0, 720, 0]);
    }
}
