//! The coach: conversations with Claude about the training, what it is told for a question, the
//! page about the user, and what to offer at which moment. What other modules know the caller
//! passes in, and it also sends the requests.

use hugin_store::{Holding, Migrations, Store, StoreError};

mod about;
mod answer;
mod ask;
mod card;
mod conversation;
mod facts;
mod model;
mod moment;
#[cfg(test)]
mod tests;
mod text;
mod tool;

pub use about::{Decision, MOST_ABOUT, Proposal, about, about_length, accept, decline, set_about};
pub use ask::{Answer, Asked, Failure, ask, first_day, look_up, prepare};
pub use card::{
    Card, Change, Checked, Fit, Verdict, accept_card, card, decline_card, take_back_card,
};
pub use conversation::{
    Attempt, Conversation, Exchange, New, Row, State, add_cost, begin, cancel, conversation,
    conversations, delete, finish, give_up, has_new, see, start, to_open,
};
pub use facts::{
    Activity, Adapting, Aim, Amount, AvoidGoal, AvoidWeek, CheckIn, Day, Done, EasyShare, Facts,
    Goal, Growth, Habit, Hint, HoldBack, KeyDate, Kind, Level, Load, Mark, Outcome, Pain, Past,
    Progress, Sizes, ToAvoid, Totals, TrainingCalories, TypicalWeek, TypicalWorkout, WeekFacts,
    WeightTrend, Workout,
};
pub use model::{Model, model, set_model};
pub use moment::{Flag, Moment, Ready, dismiss_review, is_review_due, morning_question, ready};
pub use tool::Period;

/// `instructions`, `tools` and `schema`, that of an answer, are what a conversation began with:
/// Claude's thinking in it is only valid with the same ones. `created_day` is that of the phone,
/// `dollars` about what it cost. `position` counts the questions of a conversation.
/// `messages` holds everything an answered question added to the conversation as JSON, the facts and
/// Claude's thinking included, and is sent again unchanged. Without an answer a question is still
/// open, and there is only one, the last. `attempt` names the request that may answer it.
/// `review_week` is the Monday of the week the question looks back at.
/// Of a card `changes` is what Claude proposed as JSON; `shown`, `basis` and `undo` belong to the
/// caller.
/// `is_new` is whether an answer came, or failed to, that the user has not seen yet.
/// Deleting a conversation deletes its questions for good, for they hold health data.
pub const MIGRATIONS: Migrations = Migrations {
    module: "coach",
    steps: &[
        "CREATE TABLE coach_conversation (
            id TEXT PRIMARY KEY,
            instructions TEXT NOT NULL DEFAULT '',
            tools TEXT NOT NULL DEFAULT '',
            schema TEXT NOT NULL DEFAULT '',
            dollars REAL NOT NULL DEFAULT 0,
            created_day TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE coach_question (
            id TEXT PRIMARY KEY,
            conversation TEXT NOT NULL REFERENCES coach_conversation (id),
            position INTEGER NOT NULL,
            question TEXT NOT NULL,
            review_week TEXT,
            attempt TEXT,
            answer TEXT,
            messages TEXT,
            looked_up TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            UNIQUE (conversation, position)
        ) STRICT;
        CREATE TABLE coach_about_proposal (
            id TEXT PRIMARY KEY,
            question TEXT NOT NULL REFERENCES coach_question (id) ON DELETE CASCADE,
            line TEXT NOT NULL,
            replaces TEXT,
            decision TEXT,
            updated_at INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX coach_about_proposal_question ON coach_about_proposal (question)",
        "CREATE TABLE coach_card (
            id TEXT PRIMARY KEY,
            question TEXT NOT NULL REFERENCES coach_question (id) ON DELETE CASCADE,
            reason TEXT NOT NULL,
            changes TEXT NOT NULL,
            shown TEXT NOT NULL,
            basis TEXT NOT NULL,
            decision TEXT,
            undo TEXT,
            updated_at INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX coach_card_question ON coach_card (question)",
        "ALTER TABLE coach_conversation ADD COLUMN is_new INTEGER NOT NULL DEFAULT 0",
    ],
};

/// The conversations.
pub fn holding(store: &Store) -> Result<Holding, CoachError> {
    Ok(store.conn().query_row(
        "SELECT count(*), min(created_day) FROM coach_conversation WHERE deleted_at IS NULL",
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
pub enum CoachError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("a stored conversation is not JSON")]
    Json(#[from] serde_json::Error),
    #[error("the question is empty")]
    QuestionEmpty,
    #[error("the conversation was deleted")]
    Deleted,
    #[error("the page is longer than {high} characters")]
    AboutTooLong { high: u32 },
    #[error("the line it replaces is gone")]
    ProposalOutdated,
}
