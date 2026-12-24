//! The rows of the plan before and after a change, to take it back exactly.

use std::collections::BTreeMap;

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::TrainingError;
use crate::actual::{Actual, How, Outcome, take_back};
use crate::easier::unease;
use crate::plan::{Plan, sunday_of};
use crate::preview::Known;

const WORKOUTS: &str = "plan_workout";
const WEEKS: &str = "plan_week";
const DATES: &str = "plan_date";
const ACTUAL: &str = "plan_actual";
const REFUSED: &str = "plan_refused";
const EASED: &str = "plan_eased";

/// Those a change can concern.
const TABLES: [&str; 8] = [
    WORKOUTS,
    WEEKS,
    DATES,
    "typical_week",
    "typical_workout",
    ACTUAL,
    REFUSED,
    EASED,
];

/// By the names of their columns.
type Row = Map<String, Value>;

/// Every row of [`TABLES`], by table and id.
pub(crate) struct Rows {
    rows: BTreeMap<(&'static str, String), Row>,
    adapted: Vec<Row>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Undo {
    /// The day of the change.
    made: Date,
    changed: Vec<ChangedRow>,
    /// The worked out sizes that changed or are of changed workouts, as they were.
    adapted: Vec<Row>,
    /// The changed workouts that were done already, or are by the change.
    done: Vec<String>,
    /// What was chosen for the changed workouts before.
    #[serde(default)]
    choices: Vec<ChosenRow>,
    /// What the change was, in the words of the app. Old ones do not say.
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ChosenRow {
    table: String,
    row: Row,
}

#[derive(Serialize, Deserialize)]
struct ChangedRow {
    table: String,
    id: String,
    /// None for one that is new.
    before: Option<Row>,
    after: Row,
}

fn read(conn: &Connection, sql: &str) -> rusqlite::Result<Vec<Row>> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<_> = stmt.column_names().map(str::to_owned).collect();
    let rows = stmt.query_map((), |row| {
        let columns = names.iter().enumerate();
        let columns = columns.map(|(index, name)| {
            let value = match row.get_ref(index)? {
                ValueRef::Integer(value) => Value::from(value),
                ValueRef::Real(value) => Value::from(value),
                ValueRef::Text(_) => Value::from(row.get::<_, String>(index)?),
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
            };
            Ok((name.clone(), value))
        });
        columns.collect()
    })?;
    rows.collect()
}

fn text<'a>(row: &'a Row, column: &str) -> &'a str {
    row.get(column).and_then(Value::as_str).unwrap_or_default()
}

/// The id of the workout or date a row is or is about.
fn subject<'a>(table: &str, id: &'a str, row: &'a Row) -> &'a str {
    match table {
        ACTUAL | REFUSED | EASED => text(row, "workout"),
        _ => id,
    }
}

fn is_live(row: &Row) -> bool {
    row.get("deleted_at").is_none_or(Value::is_null)
}

/// Whether nothing but the time of the last change differs.
fn is_same(row: &Row, other: &Row) -> bool {
    let mut columns = row.iter().filter(|(name, _)| *name != "updated_at");
    columns.all(|(name, value)| other.get(name) == Some(value))
}

impl Rows {
    pub fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let mut rows = BTreeMap::new();
        for table in TABLES {
            for row in read(conn, &format!("SELECT * FROM {table}"))? {
                rows.insert((table, text(&row, "id").to_owned()), row);
            }
        }
        let adapted = read(conn, "SELECT * FROM plan_adapted")?;
        Ok(Self { rows, adapted })
    }

    /// What it takes to get back to these, which `before` is of, from now, which `after` is of.
    pub fn undo(
        mut self,
        conn: &Connection,
        known: &Known,
        known_after: &Known,
    ) -> rusqlite::Result<Undo> {
        let mut changed = Vec::new();
        let mut choices = Vec::new();
        let now = Self::load(conn)?;
        for ((table, id), after) in now.rows {
            let before = self.rows.remove(&(table, id.clone()));
            let is_same = before.as_ref().is_some_and(|row| is_same(row, &after));
            let table = table.to_owned();
            if is_same {
                if [ACTUAL, EASED].contains(&table.as_str()) && is_live(&after) {
                    choices.push(ChosenRow { table, row: after });
                }
            } else {
                changed.push(ChangedRow {
                    table,
                    id,
                    before,
                    after,
                });
            }
        }
        let mut adapted = self.adapted;
        let is_changed = |id: &str| {
            let mut changed = changed.iter();
            changed.any(|c: &ChangedRow| subject(&c.table, &c.id, &c.after) == id)
        };
        adapted.retain(|row| is_changed(text(row, "workout")) || !now.adapted.contains(row));
        let mut done = known.done();
        done.extend(known_after.done());
        done.retain(|id| is_changed(id));
        choices.retain(|choice| is_changed(text(&choice.row, "workout")));
        Ok(Undo {
            made: known.today,
            changed,
            adapted,
            done,
            choices,
            name: None,
        })
    }
}

impl Undo {
    /// None if nothing changed.
    pub fn json(&self) -> Option<String> {
        let is_empty = self.changed.is_empty() && self.adapted.is_empty();
        (!is_empty).then(|| serde_json::to_value(self).unwrap_or_default().to_string())
    }
}

/// The name of the change that `undo` takes back.
pub(crate) fn name(undo: &str) -> Option<String> {
    serde_json::from_str::<Undo>(undo).ok()?.name
}

/// Puts the rows back, if nothing of them has changed since, or got done or over. To be undone if it
/// returns false.
pub(crate) fn restore(
    store: &Store,
    now: i64,
    today: Date,
    undo: &str,
) -> Result<bool, TrainingError> {
    let conn = store.conn();
    let Ok(undo) = serde_json::from_str::<Undo>(undo) else {
        return Ok(false);
    };
    let shown = Plan::adapted(conn)?.workouts;
    let actual = Actual::load(conn)?;
    let completing = actual.completing(&shown);
    let is_done = |id: &str| {
        if undo.done.iter().any(|done| done == id) {
            return false;
        }
        let workout = shown.iter().find(|workout| workout.id == id);
        let outcome = workout.and_then(|w| actual.outcome(w, &completing, today));
        matches!(outcome, Some(Outcome::Done { .. }))
    };
    let is_past = |day: Date| (undo.made..today).contains(&day);
    let is_past_workout = |id: &str| {
        let workout = shown.iter().find(|workout| workout.id == id);
        workout.is_some_and(|workout| is_past(workout.draft.day))
    };
    let is_over = |row: &Row, table: &str| {
        let day = |column| text(row, column).parse::<Date>().unwrap_or(Date::MIN);
        let end = match table {
            _ if !is_live(row) => return false,
            WORKOUTS => day("day"),
            WEEKS => sunday_of(day("monday")),
            DATES => day("first_day"),
            ACTUAL | REFUSED | EASED => return is_past_workout(text(row, "workout")),
            _ => return false,
        };
        is_past(end)
    };
    let Rows { rows, .. } = Rows::load(conn)?;
    // What was chosen for a workout meanwhile was for the day and kind it then had.
    let was_chosen = |table: &str, workout: &str| {
        let mut choices = undo.choices.iter();
        choices.any(|ChosenRow { table: other, row }| {
            let is_kept = |now: &Row| text(now, "workout") == workout && is_same(row, now);
            other == table
                && rows
                    .iter()
                    .any(|((name, _), now)| *name == table && is_kept(now))
        })
    };
    for change in undo.changed.iter().filter(|c| c.table == WORKOUTS) {
        let Some(before) = &change.before else {
            continue;
        };
        let differs = |column: &str| before.get(column) != change.after.get(column);
        if differs("day") && !was_chosen(ACTUAL, &change.id) {
            take_back(conn, now, &change.id, How::Skipped)?;
        }
        let is_other = differs("day") || differs("kind") || differs("is_hard");
        if is_other && !was_chosen(EASED, &change.id) {
            unease(conn, now, &change.id)?;
        }
    }
    for change in &undo.changed {
        let Some(table) = TABLES.into_iter().find(|table| *table == change.table) else {
            return Ok(false);
        };
        let current = rows.get(&(table, change.id.clone()));
        let Some(current) = current.filter(|row| is_same(&change.after, row)) else {
            return Ok(false);
        };
        let states = change.before.iter().chain([&change.after]);
        let subject = subject(table, &change.id, &change.after);
        if states.into_iter().any(|row| is_over(row, table)) || is_done(subject) {
            return Ok(false);
        }
        write(conn, now, table, change, current)?;
        if table == WORKOUTS {
            conn.execute("DELETE FROM plan_adapted WHERE workout = ?1", [&change.id])?;
        }
    }
    for row in &undo.adapted {
        // One that is done or over keeps the size it then had.
        let workout = text(row, "workout");
        if is_done(workout) || is_past_workout(workout) {
            continue;
        }
        conn.execute("DELETE FROM plan_adapted WHERE workout = ?1", [workout])?;
        let size = |column| row.get(column).and_then(Value::as_u64);
        conn.execute(
            "INSERT INTO plan_adapted (workout, minutes, distance, climb, made_up)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                workout,
                size("minutes").map(|n| n as u32),
                size("distance").map(|n| n as u32),
                size("climb").map(|n| n as u32),
                text(row, "made_up"),
            ),
        )?;
    }
    Ok(is_whole(conn)?)
}

fn write(
    conn: &Connection,
    now: i64,
    table: &str,
    change: &ChangedRow,
    current: &Row,
) -> rusqlite::Result<()> {
    let Some(before) = &change.before else {
        conn.execute(
            &format!("UPDATE {table} SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2"),
            (now, &change.id),
        )?;
        if table == WORKOUTS {
            // It was never the user who removed it.
            conn.execute(
                "UPDATE plan_workout SET typical_workout = NULL, filled_day = NULL, state = 'own'
                 WHERE id = ?1",
                [&change.id],
            )?;
        }
        return Ok(());
    };
    // The names come from the database, not from what was stored.
    let names = current.keys().filter(|name| *name != "id");
    let names: Vec<_> = names.filter(|name| before.contains_key(*name)).collect();
    let sets: Vec<_> = names.iter().map(|name| format!("{name} = ?")).collect();
    let values = names.iter().map(|name| match before.get(*name) {
        _ if *name == "updated_at" => rusqlite::types::Value::Integer(now),
        Some(Value::Number(n)) => n.as_i64().map_or_else(
            || rusqlite::types::Value::Real(n.as_f64().unwrap_or_default()),
            rusqlite::types::Value::Integer,
        ),
        Some(Value::String(text)) => rusqlite::types::Value::Text(text.clone()),
        _ => rusqlite::types::Value::Null,
    });
    let id = rusqlite::types::Value::Text(change.id.clone());
    conn.execute(
        &format!("UPDATE {table} SET {} WHERE id = ?", sets.join(", ")),
        params_from_iter(values.chain([id])),
    )?;
    Ok(())
}

/// Whether every workout still has its week, every week its typical one, and at most one is usual.
fn is_whole(conn: &Connection) -> rusqlite::Result<bool> {
    let orphan: Option<bool> = conn
        .query_row(
            "SELECT 1 FROM plan_workout w WHERE w.deleted_at IS NULL AND NOT EXISTS (
                 SELECT 1 FROM plan_week WHERE deleted_at IS NULL
                     AND monday = date(w.day, 'weekday 0', '-6 days'))
             UNION ALL
             SELECT 1 FROM plan_week w WHERE w.deleted_at IS NULL
                 AND w.typical_week IS NOT NULL AND NOT EXISTS (
                     SELECT 1 FROM typical_week WHERE deleted_at IS NULL AND id = w.typical_week)
             UNION ALL
             SELECT 1 FROM typical_week WHERE deleted_at IS NULL AND is_usual
                 GROUP BY is_usual HAVING count(*) > 1
             LIMIT 1",
            (),
            |row| row.get(0),
        )
        .optional()?;
    Ok(orphan.is_none())
}
