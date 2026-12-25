//! The conversations as they are stored. Only a whole answer adds to one: what failed, was
//! cancelled or got lost leaves an open question, which can be asked again.

use hugin_store::{Store, day};
use jiff::civil::{Date, DateTime};
use rusqlite::OptionalExtension;
use serde_json::Value;
use uuid::Uuid;

use crate::about::{self, Proposal};
use crate::ask::{Answer, Asked, INSTRUCTIONS};
use crate::card::{self, Card};
use crate::tool::{self, Period};
use crate::{CoachError, answer, moment};

/// A conversation in the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    /// Its first question.
    pub title: String,
    /// When something was last asked or answered, in UTC milliseconds.
    pub at: i64,
    pub dollars: f64,
    pub is_new: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conversation {
    pub id: String,
    pub dollars: f64,
    /// Whether an answer came, or failed to, since the user last [saw](see) it.
    pub is_new: bool,
    /// Whether the next question costs clearly more than in a new one.
    pub is_long: bool,
    pub exchanges: Vec<Exchange>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Exchange {
    pub id: String,
    pub question: String,
    /// In UTC milliseconds.
    pub at: i64,
    pub state: State,
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Only the last one. `is_asked` is whether a request may still answer it: if none is on its way
    /// although it is, the app was closed meanwhile.
    Open { is_asked: bool },
    Answered {
        text: String,
        /// The older days Claude looked at.
        looked_up: Vec<Period>,
        proposals: Vec<Proposal>,
        cards: Vec<Card>,
    },
}

/// The latest first.
pub fn conversations(store: &Store) -> Result<Vec<Row>, CoachError> {
    let mut stmt = store.conn().prepare(
        "SELECT c.id, c.updated_at, c.dollars, c.is_new,
             (SELECT question FROM coach_question WHERE conversation = c.id
              ORDER BY position LIMIT 1)
         FROM coach_conversation c WHERE c.deleted_at IS NULL
         ORDER BY c.updated_at DESC, c.id DESC",
    )?;
    let rows = stmt.query_map((), |row| {
        Ok(Row {
            id: row.get(0)?,
            at: row.get(1)?,
            dollars: row.get(2)?,
            is_new: row.get(3)?,
            title: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// None once it is deleted.
pub fn conversation(store: &Store, id: &str) -> Result<Option<Conversation>, CoachError> {
    let found = store
        .conn()
        .query_row(
            "SELECT dollars, is_new FROM coach_conversation WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((dollars, is_new)) = found else {
        return Ok(None);
    };
    let mut stmt = store.conn().prepare(
        "SELECT id, question, updated_at, attempt IS NOT NULL, answer, looked_up
         FROM coach_question WHERE conversation = ?1 ORDER BY position",
    )?;
    let rows = stmt.query_map([id], |row| {
        let answer: Option<(String, String)> = row
            .get::<_, Option<String>>(4)?
            .zip(row.get::<_, Option<String>>(5)?);
        Ok((
            Exchange {
                id: row.get(0)?,
                question: row.get(1)?,
                at: row.get(2)?,
                state: State::Open {
                    is_asked: row.get(3)?,
                },
            },
            answer,
        ))
    })?;
    let mut exchanges = Vec::new();
    for row in rows {
        let (mut exchange, answer) = row?;
        if let Some((text, looked_up)) = answer {
            let looked_up: Vec<(Date, Date)> = periods(&serde_json::from_str(&looked_up)?);
            exchange.state = State::Answered {
                text,
                looked_up: looked_up
                    .into_iter()
                    .map(|(from, to)| Period { from, to })
                    .collect(),
                proposals: about::of_question(store, &exchange.id)?,
                cards: card::of_question(store, &exchange.id)?,
            };
        }
        exchanges.push(exchange);
    }
    Ok(Some(Conversation {
        id: id.to_owned(),
        dollars,
        is_new,
        is_long: is_long(store, id)?,
        exchanges,
    }))
}

/// What is sent again with the next question, against what a new conversation would send, which is
/// about as much as this one began with.
const LONG: u32 = 3;

fn is_long(store: &Store, id: &str) -> Result<bool, CoachError> {
    let is_long: Option<bool> = store.conn().query_row(
        "SELECT sum(length(messages)) >= ?2 *
             (SELECT length(json_extract(messages, '$[0]')) FROM coach_question
              WHERE conversation = ?1 AND messages IS NOT NULL ORDER BY position LIMIT 1)
         FROM coach_question WHERE conversation = ?1",
        (id, LONG),
        |row| row.get(0),
    )?;
    Ok(is_long.unwrap_or(false))
}

/// How long after its last question or answer a conversation goes on when the chat is opened, in
/// milliseconds.
const GOES_ON: i64 = 60 * 60 * 1000;

/// The conversation the chat opens with: the last one with something new, else the last one, if it
/// has an open question or is fresh. With `review` only one whose open question already looks back
/// at that week. None is a new one.
pub fn to_open(
    store: &Store,
    now: i64,
    review: Option<DateTime>,
) -> Result<Option<String>, CoachError> {
    if review.is_none() {
        let new = store.conn().query_row(
            "SELECT id FROM coach_conversation WHERE is_new AND deleted_at IS NULL
             ORDER BY updated_at DESC, id DESC LIMIT 1",
            (),
            |row| row.get(0),
        );
        if let Some(id) = new.optional()? {
            return Ok(Some(id));
        }
    }
    let last = store.conn().query_row(
        "SELECT c.id, c.updated_at, q.answer IS NULL, q.review_week
         FROM coach_conversation c JOIN coach_question q ON q.conversation = c.id
         WHERE c.deleted_at IS NULL ORDER BY c.updated_at DESC, c.id DESC, q.position DESC LIMIT 1",
        (),
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, Option<Date>>(3)?,
            ))
        },
    );
    let opens =
        last.optional()?.filter(
            |(_, at, is_open, week)| match review.map(moment::review_week) {
                Some(due) => *is_open && week.is_some() && *week == due,
                None => *is_open || now - at < GOES_ON,
            },
        );
    Ok(opens.map(|(id, ..)| id))
}

fn periods(looked_up: &Value) -> Vec<(Date, Date)> {
    let pairs = looked_up.as_array().into_iter().flatten();
    let day = |day: &Value| day.as_str()?.parse().ok();
    pairs
        .filter_map(|pair| Some((day(&pair[0])?, day(&pair[1])?)))
        .collect()
}

/// A question that was typed.
#[derive(Debug, Clone, Copy)]
pub struct New<'a> {
    /// None begins one.
    pub conversation: Option<&'a str>,
    pub text: &'a str,
    /// Whether it began as the ready question to review the week.
    pub is_review: bool,
    pub now: DateTime,
}

/// Stores a question, in place of an open one, and returns its conversation. Nothing is sent yet.
pub fn start(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    new: New,
) -> Result<String, CoachError> {
    let text = new.text.trim();
    if text.is_empty() {
        return Err(CoachError::QuestionEmpty);
    }
    let tx = store.conn().unchecked_transaction()?;
    let id = match new.conversation {
        Some(id) => {
            let found = store.conn().execute(
                "UPDATE coach_conversation SET updated_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL",
                (now, id),
            )?;
            if found == 0 {
                return Err(CoachError::Deleted);
            }
            store.conn().execute(
                "DELETE FROM coach_question WHERE conversation = ?1 AND answer IS NULL",
                [id],
            )?;
            id.to_owned()
        }
        None => {
            let id = new_id().to_string();
            store.conn().execute(
                "INSERT INTO coach_conversation (id, created_day, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?3)",
                (&id, day::of(new.now), now),
            )?;
            id
        }
    };
    let review = new.is_review.then(|| moment::review_week(new.now));
    store.conn().execute(
        "INSERT INTO coach_question
             (id, conversation, position, question, review_week, created_at, updated_at)
         SELECT ?1, ?2, coalesce(max(position), 0) + 1, ?3, ?4, ?5, ?5
         FROM coach_question WHERE conversation = ?2",
        (new_id().to_string(), &id, text, review.flatten(), now),
    )?;
    tx.commit()?;
    Ok(id)
}

/// One try to have the open question of a conversation answered. Only the last one may answer it.
#[derive(Debug, Clone)]
pub struct Attempt {
    pub(crate) conversation: String,
    pub(crate) question: String,
    id: String,
}

/// Begins an attempt, before anything is gathered for it, so that it can be cancelled from then on.
/// None without an open question.
pub fn begin(
    store: &Store,
    id: Uuid,
    now: i64,
    conversation: &str,
) -> Result<Option<Attempt>, CoachError> {
    let id = id.to_string();
    let question = store.conn().query_row(
        "UPDATE coach_question SET attempt = ?1, updated_at = ?2
         WHERE conversation = ?3 AND answer IS NULL RETURNING id",
        (&id, now, conversation),
        |row| row.get(0),
    );
    Ok(question.optional()?.map(|question| Attempt {
        conversation: conversation.to_owned(),
        question,
        id,
    }))
}

/// The open question with what its conversation holds so far.
pub(crate) struct Open {
    pub text: String,
    pub instructions: String,
    pub tools: Value,
    pub schema: Value,
    pub history: Vec<Value>,
}

/// None if nobody waits for the attempt any more.
pub(crate) fn open(store: &Store, attempt: &Attempt) -> Result<Option<Open>, CoachError> {
    let conn = store.conn();
    let conversation = &attempt.conversation;
    let tx = conn.unchecked_transaction()?;
    let text = conn.query_row(
        "SELECT question FROM coach_question WHERE id = ?1 AND attempt = ?2",
        (&attempt.question, &attempt.id),
        |row| row.get(0),
    );
    let Some(text) = text.optional()? else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT messages FROM coach_question
         WHERE conversation = ?1 AND answer IS NOT NULL ORDER BY position",
    )?;
    let mut history = Vec::new();
    for messages in stmt.query_map([conversation], |row| row.get::<_, String>(0))? {
        history.extend(serde_json::from_str::<Vec<Value>>(&messages?)?);
    }
    if history.is_empty() {
        conn.execute(
            "UPDATE coach_conversation SET instructions = ?1, tools = ?2, schema = ?3 WHERE id = ?4",
            (
                INSTRUCTIONS,
                tool::tools().to_string(),
                answer::schema().to_string(),
                conversation,
            ),
        )?;
    }
    let (instructions, tools, schema): (_, String, String) = conn.query_row(
        "SELECT instructions, tools, schema FROM coach_conversation WHERE id = ?1",
        [conversation],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    tx.commit()?;
    Ok(Some(Open {
        text,
        instructions,
        tools: serde_json::from_str(&tools)?,
        schema: serde_json::from_str(&schema)?,
        history,
    }))
}

/// The answered questions of a conversation.
pub(crate) fn answered(store: &Store, conversation: &str) -> Result<Vec<String>, CoachError> {
    let mut stmt = store.conn().prepare(
        "SELECT id FROM coach_question
         WHERE conversation = ?1 AND answer IS NOT NULL ORDER BY position",
    )?;
    let ids = stmt.query_map([conversation], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

impl Attempt {
    /// Whether its answer is still awaited: it was not cancelled, asked anew or deleted.
    pub fn is_wanted(&self, store: &Store) -> Result<bool, CoachError> {
        let mut stmt = store
            .conn()
            .prepare("SELECT 1 FROM coach_question WHERE id = ?1 AND attempt = ?2")?;
        Ok(stmt.exists((&self.question, &self.id))?)
    }
}

/// Stores the answer, unless it is no longer awaited.
pub fn finish(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    asked: &Asked,
    answer: &Answer,
) -> Result<(), CoachError> {
    let conn = store.conn();
    let tx = conn.unchecked_transaction()?;
    let days = answer.looked_up.iter();
    let days: Vec<_> = days
        .map(|p| [p.from, p.to].map(|d| d.to_string()))
        .collect();
    let review = conn.query_row(
        "UPDATE coach_question
         SET answer = ?1, messages = ?2, looked_up = ?3, attempt = NULL, updated_at = ?4
         WHERE id = ?5 AND attempt = ?6 RETURNING review_week",
        (
            &answer.text,
            Value::from(answer.messages.clone()).to_string(),
            serde_json::to_string(&days)?,
            now,
            &asked.attempt.question,
            &asked.attempt.id,
        ),
        |row| row.get::<_, Option<Date>>(0),
    );
    let Some(review) = review.optional()? else {
        return Ok(());
    };
    about::add(store, new_id, now, &asked.attempt.question, &answer.lines)?;
    card::add(store, new_id, now, &asked.attempt.question, &answer.cards)?;
    if let Some(week) = review {
        moment::settle(store, week)?;
    }
    conn.execute(
        "UPDATE coach_conversation SET updated_at = ?1, is_new = 1 WHERE id = ?2",
        (now, &asked.attempt.conversation),
    )?;
    Ok(tx.commit()?)
}

/// Notes that no answer will come of `attempt`. The question stays.
pub fn give_up(store: &Store, attempt: &Attempt) -> Result<(), CoachError> {
    let conn = store.conn();
    let tx = conn.unchecked_transaction()?;
    let found = conn.execute(
        "UPDATE coach_question SET attempt = NULL WHERE id = ?1 AND attempt = ?2",
        (&attempt.question, &attempt.id),
    )?;
    if found > 0 {
        conn.execute(
            "UPDATE coach_conversation SET is_new = 1 WHERE id = ?1",
            [&attempt.conversation],
        )?;
    }
    Ok(tx.commit()?)
}

/// Whether any conversation has something new.
pub fn has_new(store: &Store) -> Result<bool, CoachError> {
    let sql = "SELECT 1 FROM coach_conversation WHERE is_new AND deleted_at IS NULL";
    Ok(store.conn().prepare(sql)?.exists(())?)
}

/// The user sees all there is in the conversation.
pub fn see(store: &Store, id: &str) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_conversation SET is_new = 0 WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

/// Stops waiting for the answer to the open question, which stays. One that still comes is dropped.
pub fn cancel(store: &Store, conversation: &str) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_question SET attempt = NULL WHERE conversation = ?1 AND answer IS NULL",
        [conversation],
    )?;
    Ok(())
}

/// Adds what the answers to a question cost, also those that came to nothing.
pub fn add_cost(store: &Store, conversation: &str, dollars: f64) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_conversation SET dollars = dollars + ?1 WHERE id = ?2",
        (dollars, conversation),
    )?;
    Ok(())
}

pub fn delete(store: &Store, now: i64, id: &str) -> Result<(), CoachError> {
    let conn = store.conn();
    let tx = conn.unchecked_transaction()?;
    conn.execute("DELETE FROM coach_question WHERE conversation = ?1", [id])?;
    conn.execute(
        "UPDATE coach_conversation SET updated_at = ?1, deleted_at = ?1
         WHERE id = ?2 AND deleted_at IS NULL",
        (now, id),
    )?;
    Ok(tx.commit()?)
}
