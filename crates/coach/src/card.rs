//! The changes Claude proposes for the plan and the calorie goal. Each card waits for the user.
//! Whether one keeps the rules only the module that it changes knows, so the caller checks it.

use hugin_store::Store;
use rusqlite::{OptionalExtension, Row};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::CoachError;

/// The item that is no part of the plan.
const GOAL: &str = "calorie_goal";

/// How many cards one answer can have, and how many changes one of them.
pub(crate) const MOST_CARDS: usize = 3;
const MOST_CHANGES: usize = 12;

const MOST_REASON: usize = 240;

pub(crate) const ITEMS: [&str; 5] = [GOAL, "key_date", "typical_workout", "week", "workout"];

pub(crate) const ACTIONS: [&str; 3] = ["add", "change", "delete"];

/// All that a change can set, whatever it is about.
pub(crate) const FIELDS: [&str; 18] = [
    "climb",
    "day",
    "hard",
    "key",
    "kind",
    "km",
    "last_day",
    "lighter",
    "long",
    "longest_km",
    "minutes",
    "name",
    "note",
    "phase",
    "sport",
    "typical_week",
    "weekday",
    "weekly_percent",
];

/// One change as Claude words it. Nothing in it is checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    pub item: String,
    pub action: String,
    pub day: String,
    pub name: String,
    pub number: u32,
    /// Fields with their new value.
    pub values: Vec<(String, String)>,
}

impl Change {
    /// Whether it changes the calorie goal. Then it is the only one of its card.
    pub fn is_goal(&self) -> bool {
        self.item == GOAL
    }

    pub(crate) fn read(change: &Value) -> Self {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let values = change["values"].as_array().into_iter().flatten();
        Self {
            item: text(&change["item"]),
            action: text(&change["action"]),
            day: text(&change["day"]),
            name: text(&change["name"]),
            number: change["number"]
                .as_u64()
                .and_then(|number| u32::try_from(number).ok())
                .unwrap_or_default(),
            values: values
                .map(|pair| (text(&pair["field"]), text(&pair["value"])))
                .collect(),
        }
    }

    fn json(&self) -> Value {
        let values = self.values.iter();
        let values = values.map(|(field, value)| json!({"field": field, "value": value}));
        json!({
            "item": self.item,
            "action": self.action,
            "day": self.day,
            "name": self.name,
            "number": self.number,
            "values": values.collect::<Vec<_>>(),
        })
    }
}

/// What Claude proposes, before anyone has checked it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub reason: String,
    pub changes: Vec<Change>,
}

impl Draft {
    /// What is wrong with it whatever it changes.
    pub fn problem(&self) -> Option<String> {
        let reason = self.reason.trim();
        if reason.is_empty() || reason.lines().count() > 1 || reason.chars().count() > MOST_REASON {
            return Some("the reason is not one short sentence".to_owned());
        }
        if self.changes.is_empty() {
            return Some("it has no changes".to_owned());
        }
        if self.changes.len() > 1 && self.changes.iter().any(Change::is_goal) {
            return Some(format!("a {GOAL} needs a card of its own"));
        }
        (self.changes.len() > MOST_CHANGES)
            .then(|| format!("it has more than {MOST_CHANGES} changes"))
    }
}

/// What a card that keeps the rules leads to, in the caller's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// All that the card shows.
    pub shown: String,
    /// What it changes as it is now. Once that is different, the card no longer fits.
    pub basis: String,
}

/// A card that keeps the rules, before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct New {
    pub draft: Draft,
    pub checked: Checked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    /// One sentence.
    pub reason: String,
    pub changes: Vec<Change>,
    /// As it was checked last: with the answer, or when it was accepted.
    pub checked: Checked,
    pub verdict: Verdict,
}

/// Whether an open card can be accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Yes,
    /// It would do something else than the user saw.
    Changed,
    /// What it changes is different by now, or it breaks a rule.
    Outdated,
}

impl Card {
    /// `now` is what it leads to by now, None if it breaks a rule. `seen` is what the user saw.
    pub fn fit(&self, now: Option<&Checked>, seen: &str) -> Fit {
        match now.filter(|now| now.basis == self.checked.basis) {
            None => Fit::Outdated,
            Some(now) if now.shown != seen => Fit::Changed,
            Some(_) => Fit::Yes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Not decided. Whether it still fits the caller has to check.
    Open,
    /// With what the caller needs to take it back.
    Accepted {
        undo: String,
    },
    Declined,
    TakenBack,
}

const COLUMNS: &str = "id, reason, changes, shown, basis, decision, undo";

fn read(row: &Row) -> rusqlite::Result<Card> {
    // Without changes it fits nothing.
    let changes: Value = serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default();
    let decision: Option<String> = row.get(5)?;
    Ok(Card {
        id: row.get(0)?,
        reason: row.get(1)?,
        changes: changes
            .as_array()
            .into_iter()
            .flatten()
            .map(Change::read)
            .collect(),
        checked: Checked {
            shown: row.get(3)?,
            basis: row.get(4)?,
        },
        verdict: match decision.as_deref() {
            None => Verdict::Open,
            Some("accepted") => Verdict::Accepted {
                undo: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
            },
            Some("taken_back") => Verdict::TakenBack,
            Some(_) => Verdict::Declined,
        },
    })
}

/// None if its conversation was deleted.
pub fn card(store: &Store, id: &str) -> Result<Option<Card>, CoachError> {
    let sql = format!("SELECT {COLUMNS} FROM coach_card WHERE id = ?1");
    Ok(store.conn().query_row(&sql, [id], read).optional()?)
}

/// Those of the answer to `question`, in their order.
pub(crate) fn of_question(store: &Store, question: &str) -> Result<Vec<Card>, CoachError> {
    let sql = format!("SELECT {COLUMNS} FROM coach_card WHERE question = ?1 ORDER BY id");
    let mut stmt = store.conn().prepare(&sql)?;
    let cards = stmt.query_map([question], read)?;
    Ok(cards.collect::<Result<_, _>>()?)
}

pub(crate) fn add(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    question: &str,
    cards: &[New],
) -> Result<(), CoachError> {
    for New { draft, checked } in cards {
        let changes: Value = draft.changes.iter().map(Change::json).collect();
        store.conn().execute(
            "INSERT INTO coach_card (id, question, reason, changes, shown, basis, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                new_id().to_string(),
                question,
                draft.reason.trim(),
                changes.to_string(),
                &checked.shown,
                &checked.basis,
                now,
            ),
        )?;
    }
    Ok(())
}

/// Notes that the changes of an open card were made, with what it showed and what is needed to take
/// them back.
pub fn accept_card(
    store: &Store,
    now: i64,
    id: &str,
    shown: &str,
    undo: &str,
) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_card SET decision = 'accepted', shown = ?1, undo = ?2, updated_at = ?3
         WHERE id = ?4 AND decision IS NULL",
        (shown, undo, now, id),
    )?;
    Ok(())
}

/// Does nothing once the card is decided.
pub fn decline_card(store: &Store, now: i64, id: &str) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_card SET decision = 'declined', updated_at = ?1
         WHERE id = ?2 AND decision IS NULL",
        (now, id),
    )?;
    Ok(())
}

/// Notes that the changes of an accepted card were taken back.
pub fn take_back_card(store: &Store, now: i64, id: &str) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_card SET decision = 'taken_back', undo = NULL, updated_at = ?1
         WHERE id = ?2 AND decision = 'accepted'",
        (now, id),
    )?;
    Ok(())
}
