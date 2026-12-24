//! The training plan: weeks with targets, their workouts, the dates everything leads to, the
//! typical weeks it is filled from, and the file a plan is read from.

use hugin_store::{Holding, Migrations, Store};
use jiff::civil::Date;

#[macro_use]
mod named;

mod edit;
mod file;
mod fill;
#[cfg(test)]
mod fixture;
mod hint;
mod json;
mod number;
mod plan;
mod refill;
mod spread;
mod typical;
mod view;

pub use edit::{
    add_week, delete_date, delete_week, delete_workout, replace, save_date, save_week, save_workout,
};
pub use file::{FileError, PlanFile, Problem, read};
pub use hint::Hint;
pub use number::Number;
pub use plan::{DateDraft, DateKind, KeyDate, Kind, WeekDraft, Workout, WorkoutDraft};
pub use refill::{Edit, OwnChanges, Saved, refill_week};
pub use typical::{
    TypicalWeek, TypicalWeekDraft, TypicalWorkout, can_be_long, delete_typical_week,
    save_typical_week, typical_weeks,
};
pub use view::{
    Card, Day, Goal, Item, Overview, Race, Targets, WeekPage, WeekRow, WeekState, card, key_date,
    overview, week, workout,
};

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
}
