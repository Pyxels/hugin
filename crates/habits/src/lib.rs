//! Habits: definitions, schedules, completions and what is due.

use hugin_store::{Holding, Migrations, Store};

mod avoid;
mod edit;
#[cfg(test)]
mod fixture;
mod history;
mod rule;
mod source;
mod streak;
mod timer;
mod view;

pub use avoid::{AvoidWeek, Avoided, Goal};
pub use edit::{
    Draft, add_one, archive, clear, complete, create, delete, move_after, restore, set_amount,
    skip, take_one, unskip, update, use_garmin,
};
pub use rule::{Icon, Kind, Number, Schedule, Weekdays};
pub use source::{Origin, Source};
pub use streak::{DayState, Dot, Streak, Streaks};
pub use timer::{Running, catch_up, discard, forget, pause, resume, running, start, stop};
pub use view::{
    Amount, AvoidRow, CalendarDay, Card, Day, Detail, Followed, Form, Listed, Mark, Progress,
    Record, Row, WeekDay, card, day, detail, followed, form, marks, month, order, records, streaks,
    week, workout_types,
};

/// `position` orders the habits, archived ones too. `habit_rule` keeps what a habit asked for: a
/// rule holds from its day until the next one, and the first also before its day. `habit_day` keeps
/// what was done on a day, or that it was skipped: then its amount is 0. With a `source` it is only
/// what was entered by hand, in place of what `daily_metric` says; not skipped and with the amount
/// 0 it was cleared. `amount_before` is what the circle replaced when it completed the day, -1 for
/// what Garmin said and -2 for a skip, until the next change. `habit_timer` has one row while a
/// timer runs or is paused; its `signal` is `none`, `reached` (still to be given) or `signalled`.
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
        "ALTER TABLE habit ADD COLUMN counts_earlier INTEGER NOT NULL DEFAULT 0;
        ALTER TABLE habit_rule ADD COLUMN source TEXT;
        ALTER TABLE habit_rule ADD COLUMN workout TEXT;
        ALTER TABLE habit_rule ADD COLUMN workout_minutes INTEGER",
        "ALTER TABLE habit_day ADD COLUMN amount_before INTEGER",
        // They stood in order of creation: the ids are UUIDv7.
        "ALTER TABLE habit ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
        UPDATE habit SET position =
            (SELECT count(*) FROM habit AS earlier WHERE earlier.id < habit.id)",
        // Habits to avoid need no other tables, but an older build cannot read their `kind`: the
        // step keeps it from opening them.
        "-- habits to avoid",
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
    #[error("there is no such habit, or its timer")]
    Gone,
    #[error("a habit needs a name")]
    NameMissing,
    #[error("a counted habit needs a unit")]
    UnitMissing,
    #[error("the schedule needs a weekday")]
    NoWeekday,
    #[error("the number is not between {low} and {high}")]
    OutOfRange { low: u32, high: u32 },
    #[error("the number of the schedule is not between {low} and {high}")]
    ScheduleOutOfRange { low: u32, high: u32 },
    #[error("a future day cannot be changed")]
    FutureDay,
    #[error("a habit to avoid cannot become one to do, or the other way round")]
    TypeFixed,
}
