//! What the tests of this crate share.

use hugin_store::activity::{self, Activity};
use hugin_store::{Store, metric, setting};
use jiff::civil::{Date, Weekday};
use uuid::Uuid;

use crate::plan::{Plan, monday_of};
use crate::{
    DateDraft, DateKind, Edit, Kind, Source, TypicalWeekDraft, TypicalWorkout, WeekDraft, Workout,
    WorkoutDraft, save_date, save_week,
};

pub fn store() -> Store {
    let modules = [
        metric::MIGRATIONS,
        setting::MIGRATIONS,
        activity::MIGRATIONS,
        crate::MIGRATIONS,
    ];
    Store::open_in_memory(&modules).unwrap()
}

/// An activity as Garmin gives it, with minutes moving and metres.
pub fn done(id: i64, day: Date, sport: &str, minutes: u32, metres: u32) -> Activity {
    Activity {
        id,
        day,
        started: None,
        kind: Some(sport.to_owned()),
        seconds: Some(f64::from(minutes * 60 + 300)),
        moving_seconds: Some(f64::from(minutes * 60)),
        metres: Some(f64::from(metres)),
        climb: None,
        kcal: None,
        load: None,
        zones: [None; 5],
    }
}

pub fn publish(store: &Store, done: &Activity) {
    activity::publish(store.conn(), done).unwrap();
}

pub fn edit(today: Date) -> Edit {
    Edit {
        new_id: Uuid::now_v7,
        now: 1,
        today,
    }
}

pub fn add_weeks(store: &Store, mondays: &[Date]) {
    for monday in mondays {
        save_week(store, &edit(*monday), *monday, WeekDraft::default()).unwrap();
    }
}

pub fn workout(day: Date, kind: Kind) -> WorkoutDraft {
    WorkoutDraft {
        day,
        kind,
        is_hard: false,
        minutes: None,
        distance: None,
        climb: None,
        note: None,
    }
}

pub fn add_workout(store: &Store, draft: WorkoutDraft) -> String {
    let id = Uuid::now_v7().to_string();
    crate::save_workout(store, &id, 1, None, draft).unwrap();
    id
}

/// One day, a race as a run.
pub fn date_of(kind: DateKind, day: Date) -> DateDraft {
    DateDraft {
        name: "Town Run".to_owned(),
        first_day: day,
        last_day: day,
        kind,
        note: None,
        sport: None,
        minutes: None,
        distance: None,
        climb: None,
    }
}

pub fn add_date(store: &Store, name: &str, kind: DateKind, first_day: Date, last_day: Date) {
    let draft = DateDraft {
        name: name.to_owned(),
        last_day,
        ..date_of(kind, first_day)
    };
    save_date(store, &edit(Date::ZERO), &Uuid::now_v7().to_string(), draft).unwrap();
}

/// An easy workout of a typical week.
pub fn typical(
    weekday: Weekday,
    kind: Kind,
    minutes: u32,
    distance: u32,
    climb: u32,
) -> TypicalWorkout {
    TypicalWorkout {
        id: None,
        weekday,
        is_long: false,
        kind,
        is_hard: false,
        minutes: Some(minutes),
        distance: Some(distance),
        climb: Some(climb),
        note: None,
    }
}

pub fn add_typical_week(store: &Store, id: &str, workouts: Vec<TypicalWorkout>) {
    let name = id.to_owned();
    let draft = TypicalWeekDraft { name, workouts };
    crate::save_typical_week(store, &edit(Date::ZERO), id, draft).unwrap();
}

/// Tuesday 40 easy minutes, Wednesday a hard hour, Thursday strength, Friday an easy hour,
/// Saturday the bike, Sunday the long run.
pub fn add_build_week(store: &Store) {
    add_typical_week(store, "Build", build_week());
}

pub fn build_week() -> Vec<TypicalWorkout> {
    let hard = TypicalWorkout {
        is_hard: true,
        ..typical(Weekday::Wednesday, Kind::Run, 60, 10_000, 100)
    };
    let long = TypicalWorkout {
        is_long: true,
        ..typical(Weekday::Sunday, Kind::Run, 100, 15_000, 150)
    };
    vec![
        typical(Weekday::Tuesday, Kind::Run, 40, 6000, 50),
        hard,
        typical(Weekday::Thursday, Kind::Strength, 30, 0, 0),
        typical(Weekday::Friday, Kind::Run, 60, 9000, 100),
        typical(Weekday::Saturday, Kind::Bike, 90, 40_000, 300),
        long,
    ]
}

pub fn build(minutes: u32) -> WeekDraft {
    WeekDraft {
        minutes: Some(minutes),
        source: Source::Other("Build".to_owned()),
        ..WeekDraft::default()
    }
}

pub fn workouts(store: &Store, day: Date) -> Vec<Workout> {
    let mut workouts = Plan::adapted(store.conn()).unwrap().workouts;
    workouts.retain(|workout| monday_of(workout.draft.day) == monday_of(day));
    workouts
}

/// The weekday, counted from 1, and the minutes of each workout.
pub fn minutes(store: &Store, day: Date) -> Vec<(i8, u32)> {
    let workouts = workouts(store, day).into_iter().map(|w| w.draft);
    workouts
        .map(|w| {
            let weekday = w.day.weekday().to_monday_one_offset();
            (weekday, w.minutes.unwrap_or(0))
        })
        .collect()
}
