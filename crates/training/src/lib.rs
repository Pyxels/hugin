//! The training plan: weeks with targets, their workouts, the dates everything leads to, the
//! typical weeks it is filled from, the file a plan is read from, and what was done of it.

use hugin_store::{Holding, Migrations, Store, StoreError};
use jiff::civil::Date;

#[macro_use]
mod named;

mod activity;
mod actual;
mod adapt;
mod burn;
mod change;
mod column;
mod easier;
mod edit;
mod file;
mod fill;
#[cfg(test)]
mod fixture;
mod hint;
mod join;
mod json;
mod load;
mod month;
mod number;
mod past;
mod plan;
mod preview;
mod propose;
mod refill;
mod resize;
mod screen;
mod size;
mod spread;
mod typical;
mod undo;
mod view;
mod wish;

pub use activity::{Activity, Climb, activity, climb_of_incline, set_climb};
pub use actual::{
    ByHand, Choice, Correction, DayActual, Done, Measure, Outcome, Progress, Totals, WeekActual,
    WorkoutActual, WorkoutSheet, correct, week_actual, workout_sheet,
};
pub use adapt::{Adapting, Amount, Condition, HoldBack, MadeUp, Missed, Share, Signal, adapt};
pub use burn::publish_burn;
pub use change::{Change, LastChange, last_change, make_change, try_change, undo_change};
pub use column::{Column, ColumnPart, PartState, typical_columns};
pub use edit::replace;
pub use file::{FileError, PlanFile, Problem, read};
pub use hint::Hint;
pub use load::{EasyShare, Growth, Load, Part, STEADY_UP_TO, load};
pub use month::{MonthDay, PickedDays, month, set_shows_calendar, shows_calendar};
pub use number::Number;
pub use past::{
    ActivityLoads, DayLoad, DoneActivity, Effort, InPlan, LoadPart, MonthDone, Past, WeekLoad,
};
pub use plan::{DateDraft, DateKind, KeyDate, Kind, Source, WeekDraft, Workout, WorkoutDraft};
pub use preview::{
    Changed, Floor, Picture, Preview, TypicalWeekPreview, WeekPreview, WeekSums, typical_picture,
};
pub use propose::{Proposal, Refusal, accept, can_take_back, take_back};
pub use refill::{Edit, set_by_hand};
pub use resize::WeekSize;
pub use screen::{
    Bar, Bars, DayAction, DayWorkout, Moment, Move, MoveDay, NextDay, Objection, Status,
    StatusAction, StatusKind, Training, TrainingDay, TrainingWeek, asks_today, keep_today,
    longest_on, move_days, training,
};
pub use size::{OnFoot, SizeChange};
pub use typical::{TypicalWeek, TypicalWeekDraft, TypicalWorkout, can_be_long, typical_weeks};
pub use view::{
    Item, Overview, Race, WeekPage, WeekRow, WeekState, days_ahead, has_plan, key_date, next_race,
    overview, week, workout,
};
pub use wish::Wish;

#[cfg(test)]
use {
    adapt::put_back,
    edit::{delete_date, delete_week, delete_workout, save_date, save_week, save_workout},
    refill::replace_own,
    typical::{delete_typical_week, save_typical_week, set_usual_week},
};

/// Weeks are named by their Monday. A workout lies in a week of the plan, found by its day; a race
/// and the other dates may lie anywhere. Times are in minutes, distances and climbing in metres.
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
        // A race is a date alone, with its size. A week without a `typical_week` uses the usual one,
        // unless it is unfilled. `plan_change` has what takes the last changes back.
        concat!(
            "ALTER TABLE plan_date ADD COLUMN sport TEXT;
        ALTER TABLE plan_date ADD COLUMN minutes INTEGER;
        ALTER TABLE plan_date ADD COLUMN distance INTEGER;
        ALTER TABLE plan_date ADD COLUMN climb INTEGER;
        ALTER TABLE typical_week ADD COLUMN is_usual INTEGER NOT NULL DEFAULT 0;
        ALTER TABLE plan_week ADD COLUMN is_unfilled INTEGER NOT NULL DEFAULT 0;
        CREATE TABLE plan_change (id TEXT PRIMARY KEY, undo TEXT NOT NULL) STRICT, WITHOUT ROWID;
        UPDATE typical_week SET is_usual = 1 WHERE id = (
            SELECT t.id FROM typical_week t
            LEFT JOIN plan_week w ON w.typical_week = t.id AND w.deleted_at IS NULL
            WHERE t.deleted_at IS NULL GROUP BY t.id ORDER BY count(w.id) DESC, t.id LIMIT 1);
        UPDATE plan_week SET typical_week = NULL
            WHERE typical_week = (SELECT id FROM typical_week WHERE is_usual)
                AND (minutes > 0 OR climb > 0 OR longest > 0);",
            join::join_races!()
        ),
        // `is_put_back` is for a week that catches nothing up until its Sunday, because the user
        // took that back. One that was made smaller does not either, until its goal is again what
        // `full_minutes` says it was before.
        "ALTER TABLE plan_week ADD COLUMN full_minutes INTEGER",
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
    #[error(transparent)]
    Store(#[from] StoreError),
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
