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

const WORKOUTS: &str = "plan_workout";
const WEEKS: &str = "plan_week";
const DATES: &str = "plan_date";

/// Those a proposal can change.
const TABLES: [&str; 7] = [
    WORKOUTS,
    WEEKS,
    DATES,
    "typical_week",
    "typical_workout",
    "plan_actual",
    "plan_eased",
];

/// By the names of their columns.
type Row = Map<String, Value>;

/// Every row of [`TABLES`], by table and id.
pub(crate) struct Rows {
    rows: BTreeMap<(&'static str, String), Row>,
    adapted: Vec<Row>,
}

#[derive(Serialize, Deserialize)]
struct Undo {
    changed: Vec<ChangedRow>,
    /// The worked out sizes of the changed workouts as they were.
    adapted: Vec<Row>,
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

    /// What it takes to get back from now to these.
    pub fn undo(mut self, conn: &Connection) -> rusqlite::Result<String> {
        let mut changed = Vec::new();
        for ((table, id), after) in Self::load(conn)?.rows {
            let before = self.rows.remove(&(table, id.clone()));
            let is_same = before.as_ref().is_some_and(|row| is_same(row, &after));
            if !is_same {
                let table = table.to_owned();
                changed.push(ChangedRow {
                    table,
                    id,
                    before,
                    after,
                });
            }
        }
        let mut adapted = self.adapted;
        adapted.retain(|row| changed.iter().any(|c| c.id == text(row, "workout")));
        let undo = Undo { changed, adapted };
        Ok(serde_json::to_value(undo).unwrap_or_default().to_string())
    }
}

/// Puts the rows back, if nothing of them has changed since, is done or in the past. To be undone
/// if it returns false.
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
        let workout = shown.iter().find(|workout| workout.id == id);
        let outcome = workout.and_then(|w| actual.outcome(w, &completing, today));
        matches!(outcome, Some(Outcome::Done { .. }))
    };
    let is_over = |row: &Row, table: &str| {
        let day = |column| text(row, column).parse::<Date>().unwrap_or(Date::MIN);
        match table {
            _ if !is_live(row) => false,
            WORKOUTS => day("day") < today,
            WEEKS => sunday_of(day("monday")) < today,
            DATES => day("first_day") < today,
            _ => false,
        }
    };
    let Rows { rows, .. } = Rows::load(conn)?;
    // What was chosen for a workout meanwhile was for the day and kind it then had.
    for change in undo.changed.iter().filter(|c| c.table == WORKOUTS) {
        let Some(before) = &change.before else {
            continue;
        };
        let differs = |column: &str| before.get(column) != change.after.get(column);
        if differs("day") {
            take_back(conn, now, &change.id, How::Skipped)?;
        }
        if differs("day") || differs("kind") || differs("is_hard") {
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
        if states.into_iter().any(|row| is_over(row, table))
            || (table == WORKOUTS && is_done(&change.id))
        {
            return Ok(false);
        }
        write(conn, now, table, change, current)?;
        if table == WORKOUTS {
            conn.execute("DELETE FROM plan_adapted WHERE workout = ?1", [&change.id])?;
        }
    }
    for row in &undo.adapted {
        let size = |column| row.get(column).and_then(Value::as_u64);
        conn.execute(
            "INSERT INTO plan_adapted (workout, minutes, distance, climb, made_up)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                text(row, "workout"),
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

/// Whether every workout still has its week, and every week its typical one.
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
             LIMIT 1",
            (),
            |row| row.get(0),
        )
        .optional()?;
    Ok(orphan.is_none())
}
