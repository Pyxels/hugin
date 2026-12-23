//! A habit with every rule it had and every day it was worked on, and what follows from them.

use std::collections::{BTreeMap, HashMap};

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, Row};

use crate::HabitError;
use crate::rule::{Icon, Rule, RuleColumns, Schedule};

pub(crate) struct Habit {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub created: Date,
    /// By the day they hold from, never empty.
    pub rules: Vec<(Date, Rule)>,
    pub amounts: BTreeMap<Date, u32>,
}

impl Habit {
    /// The rule of a day; before the first one, the first.
    pub fn rule(&self, day: Date) -> &Rule {
        let current = self.rules.iter().rfind(|(from, _)| *from <= day);
        &current.unwrap_or(&self.rules[0]).1
    }

    pub fn amount(&self, day: Date) -> u32 {
        self.amounts.get(&day).copied().unwrap_or(0)
    }

    pub fn is_done(&self, day: Date) -> bool {
        self.amount(day) >= self.rule(day).kind.target()
    }

    /// Whether `day` asks for the habit. A day it is done on can be due or not.
    pub fn is_due(&self, day: Date, today: Date) -> bool {
        let rule = self.rule(day);
        if rule.archived || day < self.created {
            return false;
        }
        match rule.schedule {
            Schedule::Daily => true,
            Schedule::Weekdays(days) => days.contains(day.weekday()),
            // Any day would have done, so a past one was never missed.
            Schedule::TimesAWeek(n) => day >= today && self.done_in_week(day) < n,
            Schedule::EveryDays(n) => {
                let mut before = self.amounts.range(..day).rev().map(|(day, _)| *day);
                let last_done = before.find(|day| self.is_done(*day));
                last_done.is_none_or(|last| last.saturating_add((n as i32).days()) <= day)
            }
        }
    }

    /// How many days of the week `day` is in are done.
    pub fn done_in_week(&self, day: Date) -> u32 {
        let monday = monday(day);
        let week = self.amounts.range(monday..=monday.saturating_add(6.days()));
        week.filter(|(day, _)| self.is_done(**day)).count() as u32
    }
}

pub(crate) fn monday(day: Date) -> Date {
    day.saturating_sub(i32::from(day.weekday().to_monday_zero_offset()).days())
}

/// Every habit, in order of creation: the ids are UUIDv7.
pub(crate) fn all(conn: &Connection) -> Result<Vec<Habit>, HabitError> {
    let mut rules: HashMap<String, Vec<(Date, Rule)>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT habit_id, from_day, kind, target, unit, schedule, schedule_value, archived
         FROM habit_rule WHERE deleted_at IS NULL ORDER BY from_day",
    )?;
    for row in stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?, rule(row)?)))? {
        let (id, from, rule) = row?;
        rules.entry(id).or_default().push((from, rule));
    }

    let mut amounts: HashMap<String, BTreeMap<Date, u32>> = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT habit_id, day, amount FROM habit_day WHERE deleted_at IS NULL")?;
    for row in stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))? {
        let (id, day, amount) = row?;
        amounts.entry(id).or_default().insert(day, amount);
    }

    let mut stmt = conn.prepare(
        "SELECT id, name, icon, created_day FROM habit WHERE deleted_at IS NULL ORDER BY id",
    )?;
    let habits = stmt.query_map((), |row| {
        let id: String = row.get(0)?;
        Ok(Habit {
            rules: rules
                .remove(&id)
                .ok_or(rusqlite::Error::QueryReturnedNoRows)?,
            amounts: amounts.remove(&id).unwrap_or_default(),
            id,
            name: row.get(1)?,
            icon: row.get(2)?,
            created: row.get(3)?,
        })
    })?;
    Ok(habits.collect::<Result<_, _>>()?)
}

/// None once it is deleted.
pub(crate) fn find(conn: &Connection, id: &str) -> Result<Option<Habit>, HabitError> {
    Ok(all(conn)?.into_iter().find(|habit| habit.id == id))
}

fn rule(row: &Row<'_>) -> rusqlite::Result<Rule> {
    let columns = RuleColumns {
        kind: row.get("kind")?,
        target: row.get("target")?,
        unit: row.get("unit")?,
        schedule: row.get("schedule")?,
        schedule_value: row.get("schedule_value")?,
    };
    Ok(columns.rule(row.get("archived")?)?)
}
