//! Habits: definitions, schedules, completions and what is due.

use hugin_store::{Holding, Migrations, Store};

mod edit;
#[cfg(test)]
mod fixture;
mod history;
mod rule;
mod streak;
mod timer;
mod view;

pub use edit::{
    Draft, archive, clear, complete, create, delete, restore, set_amount, skip, update,
};
pub use rule::{Icon, Kind, Number, Schedule, Weekdays};
pub use streak::{DayState, Dot, Streak, Streaks};
pub use timer::{Running, catch_up, discard, forget, pause, resume, running, start, stop};
pub use view::{
    Amount, Archived, CalendarDay, Day, Detail, Form, Progress, Row, WeekDay, day, detail, form,
    month, streaks, week,
};

/// `habit_rule` keeps what a habit asked for: a rule holds from its day until the next one, and
/// the first also before its day. `habit_day` keeps what was done on a day, or that it was
/// skipped: then its amount is 0. `habit_timer` has one row while a timer runs or is
/// paused; its `signal` is `none`, `reached` (still to be given) or `signalled`.
pub const MIGRATIONS: Migrations = Migrations {
    module: "habits",
    steps: &[
        "CREATE TABLE habit (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            icon TEXT NOT NULL,
            created_day TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE habit_rule (
            id TEXT PRIMARY KEY,
            habit_id TEXT NOT NULL REFERENCES habit (id),
            from_day TEXT NOT NULL,
            kind TEXT NOT NULL,
            target INTEGER NOT NULL,
            unit TEXT NOT NULL,
            schedule TEXT NOT NULL,
            schedule_value INTEGER NOT NULL,
            archived INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            UNIQUE (habit_id, from_day)
        ) STRICT;
        CREATE TABLE habit_day (
            id TEXT PRIMARY KEY,
            habit_id TEXT NOT NULL REFERENCES habit (id),
            day TEXT NOT NULL,
            amount INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            UNIQUE (habit_id, day)
        ) STRICT",
        "ALTER TABLE habit_day ADD COLUMN skipped INTEGER NOT NULL DEFAULT 0",
        "CREATE TABLE habit_timer (
            id TEXT PRIMARY KEY,
            habit_id TEXT NOT NULL REFERENCES habit (id),
            day TEXT NOT NULL,
            banked INTEGER NOT NULL,
            since INTEGER,
            signal TEXT NOT NULL
        ) STRICT",
    ],
};

/// The habits, archived ones included.
pub fn holding(store: &Store) -> Result<Holding, HabitError> {
    Ok(store.conn().query_row(
        "SELECT count(*), min(created_day) FROM habit WHERE deleted_at IS NULL",
        (),
        |row| {
            Ok(Holding {
                count: row.get(0)?,
                since: row.get(1)?,
            })
        },
    )?)
}

#[derive(Debug, thiserror::Error)]
pub enum HabitError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a habit needs a name")]
    NameMissing,
    #[error("a counted habit needs a unit")]
    UnitMissing,
    #[error("the schedule needs a weekday")]
    NoWeekday,
    #[error("the number is not between {low} and {high}")]
    OutOfRange { low: u32, high: u32 },
    #[error("a future day cannot be changed")]
    FutureDay,
}
