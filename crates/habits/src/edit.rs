//! Creating and changing habits, and ticking their days.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::HabitError;
use crate::history::{self, Habit};
use crate::rule::{Icon, Kind, Rule, RuleColumns, Schedule, in_range};
use crate::source::Source;
use crate::timer;

/// The `amount_before` of a day that Garmin filled.
const GARMIN: i64 = -1;
/// The `amount_before` of a day that was skipped.
const SKIPPED: i64 = -2;

/// A habit as the form holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    pub icon: Icon,
    pub kind: Kind,
    pub schedule: Schedule,
    /// None by hand. It sets the type of the habit, so only the target of `kind` is used.
    pub source: Option<Source>,
}

impl Draft {
    fn name(&self) -> Result<&str, HabitError> {
        match self.name.trim() {
            "" => Err(HabitError::NameMissing),
            name => Ok(name),
        }
    }
}

/// `count_earlier` lets a source also fill the days before today.
pub fn create(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    draft: Draft,
    count_earlier: bool,
) -> Result<(), HabitError> {
    let name = draft.name()?;
    let rule = Rule::new(draft.kind.clone(), draft.schedule, draft.source.clone())?;
    let tx = store.conn().unchecked_transaction()?;
    let id = new_id().to_string();
    tx.execute(
        "INSERT INTO habit (id, name, icon, created_day, counts_earlier, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (
            &id,
            name,
            draft.icon.name(),
            today,
            count_earlier && rule.source.is_some(),
            now,
        ),
    )?;
    write_rule(&tx, new_id(), now, &id, today, &rule)?;
    Ok(tx.commit()?)
}

/// Changes a habit; its type, target, schedule and source from `today` on. Its timer goes on,
/// but is stopped and logged when the habit is no longer timed by hand.
pub fn update(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    draft: Draft,
) -> Result<(), HabitError> {
    let name = draft.name()?;
    let rule = Rule::new(draft.kind.clone(), draft.schedule, draft.source.clone())?;
    let tx = store.conn().unchecked_transaction()?;
    if let Some(timer) = timer::of_habit(&tx, id)? {
        if rule.can_be_timed() {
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

/// Gives `day` the full target, or leaves it if it has more. Ends its timer without logging, but
/// keeps what the day had, with the time of the timer, for [`clear`] to go back to.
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
    let amount = habit.amount(day);
    let is_by_hand = habit.by_hand.contains(&day);
    // The second of two quick taps would forget what was there before the first.
    if !is_by_hand || amount < target {
        let timer = timer::of_habit(&tx, id)?.filter(|timer| timer.day == day);
        let before = match timer {
            _ if habit.source(day).is_some() && !is_by_hand => GARMIN,
            // Rounded up to the target it would not be from before.
            Some(timer) if timer.minutes(&habit, now) > 0 => {
                i64::from(timer.minutes(&habit, now).min(target - 1))
            }
            _ if habit.skips.contains(&day) => SKIPPED,
            _ => i64::from(amount),
        };
        write_day(&tx, new_id, now, today, &habit, day, amount.max(target))?;
        tx.execute(
            "UPDATE habit_day SET amount_before = ?1 WHERE habit_id = ?2 AND day = ?3",
            (before, id, day),
        )?;
    }
    timer::end_day(&tx, id, day)?;
    Ok(tx.commit()?)
}

/// Takes back [`complete`], unless the amount has changed since. Else it empties `day`: neither an
/// amount nor a timer is left, and Garmin no longer fills it. Does nothing on a day that is not
/// done, so that the second of two quick taps does not empty what the first brought back.
pub fn clear(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    day: Date,
) -> Result<(), HabitError> {
    not_in_future(day, today)?;
    let tx = store.conn().unchecked_transaction()?;
    let Some(habit) = history::find(&tx, id)? else {
        return Ok(());
    };
    if !habit.is_done(day) {
        return Ok(());
    }
    let before = amount_before(&tx, id, day)?;
    // Under a target that is lower now the amount from before could be done as well.
    let target = i64::from(habit.rule(day).kind.target());
    match before {
        Some(amount) if (1..target).contains(&amount) => {
            upsert_day(&tx, new_id(), now, id, day, amount as u32, false)?;
        }
        Some(SKIPPED) => upsert_day(&tx, new_id(), now, id, day, 0, true)?,
        Some(GARMIN) => clear_day(&tx, now, id, day)?,
        _ if habit.source(day).is_some() && !habit.skips.contains(&day) => {
            upsert_day(&tx, new_id(), now, id, day, 0, false)?;
        }
        _ => clear_day(&tx, now, id, day)?,
    }
    timer::end_day(&tx, id, day)?;
    Ok(tx.commit()?)
}

/// Drops what was entered by hand on a day Garmin fills, so that it does again.
pub fn use_garmin(store: &Store, now: i64, id: &str, day: Date) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    if existing(&tx, id)?.source(day).is_some() {
        clear_day(&tx, now, id, day)?;
    }
    Ok(tx.commit()?)
}

/// Makes `day` ask for nothing, in place of the amount and the timer it had.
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

/// Takes a skip back, and ends the timer of the day. Garmin fills it again.
pub fn unskip(store: &Store, now: i64, id: &str, day: Date) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    let Some(habit) = history::find(&tx, id)? else {
        return Ok(());
    };
    if habit.skips.contains(&day) {
        clear_day(&tx, now, id, day)?;
        timer::end_day(&tx, id, day)?;
    }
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

/// Adds one to what `day` has, up to the most it can hold.
pub fn add_one(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    id: &str,
    day: Date,
) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    let habit = existing(&tx, id)?;
    let most = *habit.rule(day).kind.amounts().end();
    let amount = (habit.amount(day) + 1).min(most);
    write_day(&tx, new_id, now, today, &habit, day, amount)?;
    Ok(tx.commit()?)
}

/// Of a day that was completed and not changed since.
fn amount_before(conn: &Connection, id: &str, day: Date) -> Result<Option<i64>, HabitError> {
    let before = conn.query_row(
        "SELECT amount_before FROM habit_day
         WHERE habit_id = ?1 AND day = ?2 AND deleted_at IS NULL",
        (id, day),
        |row| row.get(0),
    );
    Ok(before.optional()?.flatten())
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
    if amount == 0 && habit.skips.contains(&day) {
        return Ok(());
    }
    if amount == 0 && habit.source(day).is_none() {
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
            amount_before = NULL, updated_at = excluded.updated_at, deleted_at = NULL",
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
    // The first rule also covers the days before it. It stays for them if one was ticked or
    // Garmin fills them, and when archiving, which hides none of them.
    let first = habit.rules[0].0;
    let ticked = habit.amounts.range(..today).next().is_some();
    let archiving = rule.archived && !old.archived;
    if first >= today && (ticked || habit.counts_earlier || archiving) {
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

    // An amount of another type or source means nothing: pages are not minutes. Done stays done,
    // but what one source made done is up to the next one.
    let same_type = std::mem::discriminant(&old.kind) == std::mem::discriminant(&rule.kind);
    if !same_type || old.source != rule.source {
        let stays = habit.by_hand.contains(&today) || rule.source.is_none();
        if habit.is_done(today) && stays {
            let target = rule.kind.target();
            upsert_day(conn, new_id(), now, &habit.id, today, target, false)?;
        } else if !habit.skips.contains(&today) {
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
             updated_at, source, workout, workout_minutes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT (habit_id, from_day) DO UPDATE SET
            kind = excluded.kind, target = excluded.target, unit = excluded.unit,
            schedule = excluded.schedule, schedule_value = excluded.schedule_value,
            archived = excluded.archived, updated_at = excluded.updated_at,
            source = excluded.source, workout = excluded.workout,
            workout_minutes = excluded.workout_minutes",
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
            columns.source,
            columns.workout,
            columns.workout_minutes,
        ),
    )?;
    Ok(())
}
