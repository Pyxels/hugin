//! Check-ins: a few questions in the morning and in the evening, the signal of last night, tags,
//! and when to remind. What other modules know, such as a missing weight, the caller passes in.

use hugin_store::{Holding, Migrations, Store};

mod answer;
mod card;
mod condition;
#[cfg(test)]
mod fixture;
mod history;
mod mood;
mod past;
mod reminder;
mod settings;
mod signal;
mod step;
mod tag;

pub use answer::{
    CheckIn, Pain, bring_back, check_in, delete, dismiss, finish, pass, places, set_note, set_pain,
    set_place, set_rating, set_tag,
};
pub use card::{Card, CardState, Due, Part, card, day_of, due_as_of};
pub use condition::{Condition, condition, last_condition};
pub use history::{Day, MonthDay, day, month};
pub use mood::{
    Comparison, Group, Mood, Point, Side, Span, Topic, compared_days, comparisons, mood,
};
pub use past::{Nights, PastDay, PastReading, is_morning_open, nights, past_days};
pub use reminder::{Alarms, Moment, needs_reminder, next_evening, next_morning, settled};
pub use settings::{
    ReminderSetting, ReminderSettings, reminder_settings, set_reminder, set_reminder_settings,
};
pub use signal::{Level, Measure, Normal, Reading, Signal, signal};
pub use step::{Next, Step, Todo, after, open_at, steps};
pub use tag::{Choice, Tag, add_tag, choices, delete_tag, hide_tag, rename_tag, tags};

/// `checkin` has a row once a question is answered, with 0 as rating while that has no answer but
/// the pain does. `passed` names the steps left with
/// Next or Skip, and `awaits_night` says that last night was missing when it was finished.
/// The tags to start with have the same ids in every database. `checkin_dismissed` is passing
/// state: the cards sent away for their day.
pub const MIGRATIONS: Migrations = Migrations {
    module: "checkins",
    steps: &["CREATE TABLE checkin (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL,
            part TEXT NOT NULL,
            rating INTEGER NOT NULL,
            pain TEXT,
            place TEXT,
            note TEXT,
            passed TEXT NOT NULL DEFAULT '',
            finished INTEGER NOT NULL DEFAULT 0,
            awaits_night INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            UNIQUE (day, part)
        ) STRICT;
        CREATE TABLE checkin_tag (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            hidden INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE checkin_chosen_tag (
            id TEXT PRIMARY KEY,
            checkin_id TEXT NOT NULL REFERENCES checkin (id),
            tag_id TEXT NOT NULL REFERENCES checkin_tag (id),
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            UNIQUE (checkin_id, tag_id)
        ) STRICT;
        CREATE TABLE checkin_dismissed (
            day TEXT NOT NULL,
            part TEXT NOT NULL,
            PRIMARY KEY (day, part)
        ) STRICT, WITHOUT ROWID;
        INSERT INTO checkin_tag (id, name, updated_at) VALUES
            ('01900000-0000-7000-8000-000000000001', 'Alcohol', 0),
            ('01900000-0000-7000-8000-000000000002', 'Late meal', 0),
            ('01900000-0000-7000-8000-000000000003', 'Stress', 0),
            ('01900000-0000-7000-8000-000000000004', 'Sick', 0),
            ('01900000-0000-7000-8000-000000000005', 'Travel', 0),
            ('01900000-0000-7000-8000-000000000006', 'Social', 0)"],
};

/// The days with a check-in.
pub fn holding(store: &Store) -> Result<Holding, CheckInError> {
    Ok(store.conn().query_row(
        "SELECT count(DISTINCT day), min(day) FROM checkin WHERE deleted_at IS NULL",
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
pub enum CheckInError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a rating is between 1 and 5")]
    RatingOutOfRange,
    #[error("the check-in has not begun")]
    NotBegun,
    #[error("a future day has no check-in")]
    FutureDay,
    #[error("a tag needs a name")]
    TagNameMissing,
    #[error("another tag has this name")]
    TagNameTaken,
}
