//! The training plan: weeks with targets, their workouts, the dates everything leads to, the
//! typical weeks it is filled from, the file a plan is read from, and what was done of it.

use hugin_store::{Holding, Migrations, Store};
use jiff::civil::Date;

#[macro_use]
mod named;

mod activity;
mod actual;
mod adapt;
mod burn;
mod easier;
mod edit;
mod file;
mod fill;
#[cfg(test)]
mod fixture;
mod hint;
mod json;
mod load;
mod month;
mod number;
mod plan;
mod propose;
mod refill;
mod spread;
mod typical;
mod undo;
mod view;
mod wish;

pub use activity::{Activity, Climb, activity, climb_of_incline, set_climb};
pub use actual::{
    ByHand, Choice, Correction, DayActual, Done, Outcome, Progress, Totals, WeekActual,
    WorkoutActual, WorkoutSheet, correct, week_actual, workout_sheet,
};
pub use adapt::{
    Adapting, Amount, Change, Condition, HoldBack, Missed, Share, Signal, adapt, put_back,
};
pub use burn::publish_burn;
pub use easier::{EasierDay, EasierWorkout, Relief, easier_day, make_easier};
pub use edit::{
    add_week, delete_date, delete_week, delete_workout, replace, save_date, save_week, save_workout,
};
pub use file::{FileError, PlanFile, Problem, read};
pub use hint::Hint;
pub use load::{EasyShare, Growth, Load, Part, load};
pub use month::{
    BarPart, MarkState, Month, MonthDay, MonthWeek, MonthWorkout, PickedDays, month,
    set_shows_calendar, shows_calendar,
};
pub use number::Number;
pub use plan::{DateDraft, DateKind, KeyDate, Kind, WeekDraft, Workout, WorkoutDraft};
pub use propose::{
    Changed, Preview, Proposal, Refusal, WeekPreview, WeekSums, accept, can_take_back, propose,
    take_back,
};
pub use refill::{Edit, OwnChanges, Saved, refill_week, set_by_hand};
pub use typical::{
    TypicalWeek, TypicalWeekDraft, TypicalWorkout, can_be_long, delete_typical_week,
    save_typical_week, typical_weeks,
};
pub use view::{
    Card, Day, Item, Overview, Race, WeekPage, WeekRow, WeekState, card, key_date, overview, week,
    workout,
};
pub use wish::Wish;

/// Weeks are named by their Monday. A workout lies in a week of the plan, found by its day; a key
/// date may lie anywhere. Times are in minutes, distances and climbing in metres.
///
/// A workout that was filled keeps its `typical_workout` and the day it was filled for, also after
/// it was changed, moved or deleted by hand; `state` says which.
pub const MIGRATIONS: Migrations = Migrations {
    module: "training",
    steps: &[
        "CREATE TABLE plan_week (
            id TEXT PRIMARY KEY,
            monday TEXT NOT NULL UNIQUE,
            minutes INTEGER,
            climb INTEGER,
            longest INTEGER,
            phase TEXT,
            note TEXT,
            is_key INTEGER NOT NULL,
            is_lighter INTEGER NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE plan_workout (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL,
            kind TEXT NOT NULL,
            is_hard INTEGER NOT NULL,
            minutes INTEGER,
            distance INTEGER,
            climb INTEGER,
            note TEXT,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE plan_date (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            first_day TEXT NOT NULL,
            last_day TEXT NOT NULL,
            kind TEXT NOT NULL,
            note TEXT,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT",
        "CREATE TABLE typical_week (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE typical_workout (
            id TEXT PRIMARY KEY,
            typical_week TEXT NOT NULL,
            weekday INTEGER NOT NULL,
            is_long INTEGER NOT NULL,
            kind TEXT NOT NULL,
            is_hard INTEGER NOT NULL,
            minutes INTEGER,
            distance INTEGER,
            climb INTEGER,
            note TEXT,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        ALTER TABLE plan_week ADD COLUMN typical_week TEXT;
        ALTER TABLE plan_workout ADD COLUMN typical_workout TEXT;
        ALTER TABLE plan_workout ADD COLUMN filled_day TEXT;
        ALTER TABLE plan_workout ADD COLUMN state TEXT NOT NULL DEFAULT 'own'",
        // What the user said about a workout and about the climbing of an activity. All name
        // Garmin's id of the activity, also while Garmin does not have it.
        "CREATE TABLE plan_actual (
            id TEXT PRIMARY KEY,
            workout TEXT NOT NULL UNIQUE,
            how TEXT NOT NULL,
            activity INTEGER,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE plan_refused (
            id TEXT PRIMARY KEY,
            workout TEXT NOT NULL,
            activity INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            UNIQUE (workout, activity)
        ) STRICT;
        CREATE TABLE activity_climb (
            id TEXT PRIMARY KEY,
            activity INTEGER NOT NULL UNIQUE,
            metres INTEGER,
            incline REAL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT",
        // `plan_eased` has the hard workouts the user made easy. `plan_adapted` is worked out: the
        // sizes of the workouts that make up for missed ones, with the days of these, while
        // `plan_workout` keeps the planned.
        "CREATE TABLE plan_eased (
            id TEXT PRIMARY KEY,
            workout TEXT NOT NULL UNIQUE,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE plan_adapted (
            workout TEXT PRIMARY KEY,
            minutes INTEGER,
            distance INTEGER,
            climb INTEGER,
            made_up TEXT NOT NULL
        ) STRICT, WITHOUT ROWID;
        ALTER TABLE plan_week ADD COLUMN is_put_back INTEGER NOT NULL DEFAULT 0",
    ],
};

/// The weeks of the plan, since the day the first one was entered, also if it is gone: an import
/// replaces them all.
pub fn holding(store: &Store) -> Result<Holding, TrainingError> {
    let (count, since): (u32, Option<Date>) = store.conn().query_row(
        "SELECT count(*) FILTER (WHERE deleted_at IS NULL),
             date(min(created_at) / 1000, 'unixepoch')
         FROM plan_week",
        (),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(Holding {
        count,
        since: since.filter(|_| count > 0),
    })
}

#[derive(Debug, thiserror::Error)]
pub enum TrainingError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("no week of the plan has the day")]
    DayOutsidePlan,
    #[error("the workout, key date or typical week was deleted")]
    Deleted,
    #[error("a key date needs a name")]
    DateNameMissing,
    #[error("a typical week needs a name")]
    TypicalWeekNameMissing,
    #[error("a typical week has only one long workout")]
    SeveralLongWorkouts,
    #[error("a typical week holds no race")]
    TypicalRace,
    #[error("the last day is before the first")]
    DaysReversed,
    #[error("{number:?} is not a number")]
    NotNumber { number: Number },
    /// `high` is in the unit of [`Number::unit`].
    #[error("{number:?} is more than {high}")]
    OutOfRange { number: Number, high: u32 },
    #[error("the incline is more than {high} %")]
    InclineOutOfRange { high: u32 },
}
