//! Creating and changing habits, and ticking their days.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::Connection;
use uuid::Uuid;

use crate::HabitError;
use crate::history::{self, Habit};
use crate::rule::{Icon, Kind, Rule, RuleColumns, Schedule, in_range};
use crate::timer;

/// A habit as the form holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    pub icon: Icon,
    pub kind: Kind,
    pub schedule: Schedule,
}

impl Draft {
    fn name(&self) -> Result<&str, HabitError> {
        match self.name.trim() {
            "" => Err(HabitError::NameMissing),
            name => Ok(name),
        }
    }
}

pub fn create(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    draft: Draft,
) -> Result<(), HabitError> {
    let name = draft.name()?;
    let rule = Rule::new(draft.kind.clone(), draft.schedule)?;
    let tx = store.conn().unchecked_transaction()?;
    let id = new_id().to_string();
    tx.execute(
        "INSERT INTO habit (id, name, icon, created_day, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        (&id, name, draft.icon.name(), today, now),
    )?;
    write_rule(&tx, new_id(), now, &id, today, &rule)?;
    Ok(tx.commit()?)
}

/// Changes a habit; its type, target and schedule from `today` on. Its timer goes on, but is
/// stopped and logged when the habit is no longer timed.
pub fn update(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    draft: Draft,
) -> Result<(), HabitError> {
    let name = draft.name()?;
    let rule = Rule::new(draft.kind.clone(), draft.schedule)?;
    let tx = store.conn().unchecked_transaction()?;
    if let Some(timer) = timer::of_habit(&tx, id)? {
        if matches!(rule.kind, Kind::Timed { .. }) {
            timer::bank(&tx, now, &timer)?;
        } else {
            timer::log(&tx, new_id, now, &timer)?;
        }
    }
    let habit = existing(&tx, id)?;
    tx.execute(
        "UPDATE habit SET name = ?1, icon = ?2, updated_at = ?3 WHERE id = ?4",
        (name, draft.icon.name(), now, id),
    )?;
    let archived = habit.rule(today).archived;
    change_rule(&tx, new_id, now, today, &habit, Rule { archived, ..rule })?;
    Ok(tx.commit()?)
}

/// Hides a habit from `today` on. Its timer is stopped and logged.
pub fn archive(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
) -> Result<(), HabitError> {
    set_archived(store, new_id, now, today, id, true)
}

/// Shows an archived habit again from `today` on. The days in between stay without it.
pub fn restore(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
) -> Result<(), HabitError> {
    set_archived(store, new_id, now, today, id, false)
}

/// Deletes a habit with its history.
pub fn delete(store: &Store, now: i64, id: &str) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    for sql in [
        "UPDATE habit SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        "UPDATE habit_rule SET updated_at = ?1, deleted_at = ?1
         WHERE habit_id = ?2 AND deleted_at IS NULL",
        "UPDATE habit_day SET updated_at = ?1, deleted_at = ?1
         WHERE habit_id = ?2 AND deleted_at IS NULL",
    ] {
        tx.execute(sql, (now, id))?;
    }
    tx.execute("DELETE FROM habit_timer WHERE habit_id = ?1", [id])?;
    Ok(tx.commit()?)
}

/// Gives `day` the full target, or leaves it if it has more. Ends its timer without logging.
pub fn complete(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    day: Date,
) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    let habit = existing(&tx, id)?;
    let target = habit.rule(day).kind.target();
    let amount = habit.amount(day).max(target);
    write_day(&tx, new_id, now, today, &habit, day, amount)?;
    timer::end_day(&tx, id, day)?;
    Ok(tx.commit()?)
}

/// Empties `day`: neither an amount, a skip nor a timer is left.
pub fn clear(store: &Store, now: i64, today: Date, id: &str, day: Date) -> Result<(), HabitError> {
    not_in_future(day, today)?;
    let tx = store.conn().unchecked_transaction()?;
    clear_day(&tx, now, id, day)?;
    timer::end_day(&tx, id, day)?;
    Ok(tx.commit()?)
}

/// Makes `day` ask for nothing, in place of the amount and the timer it had. [`clear`] takes the
/// skip back.
pub fn skip(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    day: Date,
) -> Result<(), HabitError> {
    not_in_future(day, today)?;
    let tx = store.conn().unchecked_transaction()?;
    let habit = existing(&tx, id)?;
    upsert_day(&tx, new_id(), now, &habit.id, day, 0, true)?;
    timer::end_day(&tx, id, day)?;
    Ok(tx.commit()?)
}

/// Gives `day` an amount; 0 clears the one it had, but no skip. A timer counts on from it.
pub fn set_amount(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    day: Date,
    amount: u32,
) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    if let Some(timer) = timer::of_habit(&tx, id)? {
        timer::bank(&tx, now, &timer)?;
    }
    let habit = existing(&tx, id)?;
    write_day(&tx, new_id, now, today, &habit, day, amount)?;
    Ok(tx.commit()?)
}

fn write_day(
    conn: &Connection,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    habit: &Habit,
    day: Date,
    amount: u32,
) -> Result<(), HabitError> {
    not_in_future(day, today)?;
    in_range(amount, habit.rule(day).kind.amounts())?;
    if amount == 0 {
        if habit.skips.contains(&day) {
            return Ok(());
        }
        return clear_day(conn, now, &habit.id, day);
    }
    upsert_day(conn, new_id(), now, &habit.id, day, amount, false)
}

pub(crate) fn upsert_day(
    conn: &Connection,
    id: Uuid,
    now: i64,
    habit_id: &str,
    day: Date,
    amount: u32,
    skipped: bool,
) -> Result<(), HabitError> {
    conn.execute(
        "INSERT INTO habit_day (id, habit_id, day, amount, skipped, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (habit_id, day) DO UPDATE SET
            amount = excluded.amount, skipped = excluded.skipped,
            updated_at = excluded.updated_at, deleted_at = NULL",
        (id.to_string(), habit_id, day, amount, skipped, now),
    )?;
    Ok(())
}

fn clear_day(conn: &Connection, now: i64, id: &str, day: Date) -> Result<(), HabitError> {
    conn.execute(
        "UPDATE habit_day SET updated_at = ?1, deleted_at = ?1
         WHERE habit_id = ?2 AND day = ?3 AND deleted_at IS NULL",
        (now, id, day),
    )?;
    Ok(())
}

fn not_in_future(day: Date, today: Date) -> Result<(), HabitError> {
    if day > today {
        return Err(HabitError::FutureDay);
    }
    Ok(())
}

pub(crate) fn existing(conn: &Connection, id: &str) -> Result<Habit, HabitError> {
    Ok(history::find(conn, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?)
}

fn set_archived(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    archived: bool,
) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    if let Some(timer) = timer::of_habit(&tx, id)? {
        timer::log(&tx, new_id, now, &timer)?;
    }
    let habit = existing(&tx, id)?;
    let rule = Rule {
        archived,
        ..habit.rule(today).clone()
    };
    change_rule(&tx, new_id, now, today, &habit, rule)?;
    Ok(tx.commit()?)
}

/// Makes `rule` hold from `today` on. Every day before keeps the rule it had.
fn change_rule(
    conn: &Connection,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    habit: &Habit,
    rule: Rule,
) -> Result<(), HabitError> {
    let old = habit.rule(today);
    if *old == rule {
        return Ok(());
    }
    // The first rule also covers the days before it. It stays for them if one was ticked, and
    // when archiving, which hides none of them.
    let first = habit.rules[0].0;
    let ticked = habit.amounts.range(..today).next().is_some();
    let archiving = rule.archived && !old.archived;
    if first >= today && (ticked || archiving) {
        conn.execute(
            "UPDATE habit_rule SET from_day = ?1, updated_at = ?2
             WHERE habit_id = ?3 AND from_day = ?4",
            (today.saturating_sub(1.day()), now, &habit.id, first),
        )?;
    }
    write_rule(conn, new_id(), now, &habit.id, today, &rule)?;
    // After a trip west across time zones there can be a rule from tomorrow.
    for (from, _) in habit.rules.iter().filter(|(from, _)| *from > today) {
        write_rule(conn, new_id(), now, &habit.id, *from, &rule)?;
    }

    // An amount of another type means nothing: pages are not minutes. Done stays done.
    if std::mem::discriminant(&old.kind) != std::mem::discriminant(&rule.kind) {
        if habit.is_done(today) {
            conn.execute(
                "UPDATE habit_day SET amount = ?1, updated_at = ?2
                 WHERE habit_id = ?3 AND day = ?4 AND deleted_at IS NULL",
                (rule.kind.target(), now, &habit.id, today),
            )?;
        } else if habit.amount(today) > 0 {
            clear_day(conn, now, &habit.id, today)?;
        }
    }
    Ok(())
}

fn write_rule(
    conn: &Connection,
    id: Uuid,
    now: i64,
    habit_id: &str,
    from: Date,
    rule: &Rule,
) -> Result<(), HabitError> {
    let columns = RuleColumns::from(rule);
    conn.execute(
        "INSERT INTO habit_rule
            (id, habit_id, from_day, kind, target, unit, schedule, schedule_value, archived,
             updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (habit_id, from_day) DO UPDATE SET
            kind = excluded.kind, target = excluded.target, unit = excluded.unit,
            schedule = excluded.schedule, schedule_value = excluded.schedule_value,
            archived = excluded.archived, updated_at = excluded.updated_at",
        (
            id.to_string(),
            habit_id,
            from,
            columns.kind,
            columns.target,
            columns.unit,
            columns.schedule,
            columns.schedule_value,
            rule.archived,
            now,
        ),
    )?;
    Ok(())
}
