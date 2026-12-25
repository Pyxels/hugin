//! A habit with every rule it had and every day it was worked on, and what follows from them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::{Range, RangeInclusive};

use hugin_store::metric;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, Row, params_from_iter};

use crate::HabitError;
use crate::rule::{Icon, Rule, RuleColumns, Schedule};
use crate::source::{Origin, Source};
use crate::timer;

pub(crate) struct Habit {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub created: Date,
    /// Whether Garmin also fills the days before `created`.
    pub counts_earlier: bool,
    /// By the day they hold from, never empty.
    pub rules: Vec<(Date, Rule)>,
    /// By hand and from Garmin.
    pub amounts: BTreeMap<Date, u32>,
    pub skips: BTreeSet<Date>,
    /// The days entered by hand: with an amount, also of 0, or skipped.
    pub by_hand: BTreeSet<Date>,
    /// The days that a sync has completed, by the key of the source.
    complete: HashMap<&'static str, Range<Date>>,
    /// The days whose amount reaches the target of their rule, if need be with the banked time of
    /// the timer.
    pub done: BTreeSet<Date>,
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
        self.done.contains(&day)
    }

    /// Whether `day` is done, or marked for a habit to avoid.
    pub fn is_ticked(&self, day: Date) -> bool {
        self.is_done(day) || self.is_avoided() && self.amount(day) > 0
    }

    /// A timer can make a skipped day done, and takes the skip back when it is logged.
    pub fn is_skipped(&self, day: Date) -> bool {
        self.skips.contains(&day) && !self.is_done(day)
    }

    /// What fills `day` unless it is entered by hand.
    pub fn source(&self, day: Date) -> Option<&Source> {
        let rule = self.rule(day);
        let counts = !rule.archived && (day >= self.created || self.counts_earlier);
        rule.source.as_ref().filter(|_| counts)
    }

    pub fn origin(&self, day: Date) -> Origin {
        let Some(source) = self.source(day) else {
            return Origin::Hand;
        };
        if self.by_hand.contains(&day) {
            return Origin::HandOverGarmin;
        }
        let complete = self.complete.get(source.complete_key());
        Origin::Garmin {
            so_far: !complete.is_some_and(|days| days.contains(&day)),
        }
    }

    /// Whether Garmin may still fill `day`, so that it is not missed even when it is past.
    pub fn is_pending(&self, day: Date) -> bool {
        self.origin(day) == Origin::Garmin { so_far: true }
    }

    /// Whether `day` asks for the habit. A day it is done on can be due or not.
    pub fn is_due(&self, day: Date, today: Date) -> bool {
        day >= self.created && self.asks(day, today)
    }

    /// Whether the habit was due as `day` began: one due n times a week until the week had n.
    pub fn was_due(&self, day: Date) -> bool {
        let rule = self.rule(day);
        let Schedule::TimesAWeek(n) = rule.schedule else {
            return self.is_due(day, day);
        };
        let counts = day >= self.created && !rule.archived && !self.is_skipped(day);
        counts && (self.done.range(monday(day)..day).count() as u32) < n
    }

    /// Whether the rule of `day` asks for the habit, also before the day it was created.
    pub fn asks(&self, day: Date, today: Date) -> bool {
        let rule = self.rule(day);
        if rule.archived || self.skips.contains(&day) || self.is_avoided() {
            return false;
        }
        match rule.schedule {
            Schedule::Daily => true,
            Schedule::Weekdays(days) => days.contains(day.weekday()),
            // Any day would have done, so a past one was never missed.
            Schedule::TimesAWeek(n) => day >= today && self.done_in_week(day) < n,
            Schedule::EveryDays(n) => {
                let last_done = self.done.range(..day).next_back();
                last_done.is_none_or(|last| last.saturating_add((n as i32).days()) <= day)
            }
        }
    }

    /// Adds what Garmin says about the days that are not entered by hand.
    fn read_sources(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        let mut first = if self.counts_earlier {
            Date::MIN
        } else {
            self.created
        };
        for (n, (_, rule)) in self.rules.iter().enumerate() {
            let next = self.rules.get(n + 1).map(|(from, _)| *from);
            let last = next.map_or(Date::MAX, |next| next.saturating_sub(1.day()));
            if let Some(source) = rule.source.as_ref().filter(|_| !rule.archived) {
                for (day, value) in metric::days(conn, &source.key(), first, last)? {
                    if !self.by_hand.contains(&day) {
                        let amount = source.amount(value).min(*rule.kind.amounts().end());
                        self.amounts.insert(day, amount);
                    }
                }
                let key = source.complete_key();
                if let Some(days) = metric::complete(conn, key)? {
                    self.complete.insert(key, days);
                }
            }
            first = next.map_or(first, |next| next.max(first));
        }
        Ok(())
    }

    /// How many days of the week `day` is in are done.
    pub fn done_in_week(&self, day: Date) -> u32 {
        self.done.range(week(day)).count() as u32
    }
}

pub(crate) fn monday(day: Date) -> Date {
    day.saturating_sub(i32::from(day.weekday().to_monday_zero_offset()).days())
}

/// Monday to Sunday of the week `day` is in.
pub(crate) fn week(day: Date) -> RangeInclusive<Date> {
    let monday = monday(day);
    monday..=monday.saturating_add(6.days())
}

/// Every habit, in the order of the user.
pub(crate) fn all(conn: &Connection) -> Result<Vec<Habit>, HabitError> {
    read(conn, None)
}

/// None once it is deleted.
pub(crate) fn find(conn: &Connection, id: &str) -> Result<Option<Habit>, HabitError> {
    Ok(read(conn, Some(id))?.pop())
}

/// Every habit, or only the one with the id `only`.
fn read(conn: &Connection, only: Option<&str>) -> Result<Vec<Habit>, HabitError> {
    let and_is = |column: &str| only.map_or(String::new(), |_| format!("AND {column} = ?1"));
    let mut rules: HashMap<String, Vec<(Date, Rule)>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT habit_id, from_day, kind, target, unit, schedule, schedule_value, source,
            workout, workout_minutes, archived
         FROM habit_rule WHERE deleted_at IS NULL {} ORDER BY from_day",
        and_is("habit_id"),
    ))?;
    for row in stmt.query_map(params_from_iter(only), |row| {
        Ok((row.get(0)?, row.get(1)?, rule(row)?))
    })? {
        let (id, from, rule) = row?;
        rules.entry(id).or_default().push((from, rule));
    }

    let mut amounts: HashMap<String, BTreeMap<Date, u32>> = HashMap::new();
    let mut skips: HashMap<String, BTreeSet<Date>> = HashMap::new();
    let mut by_hand: HashMap<String, BTreeSet<Date>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT habit_id, day, amount, skipped FROM habit_day WHERE deleted_at IS NULL {}",
        and_is("habit_id"),
    ))?;
    let days = stmt.query_map(params_from_iter(only), |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    for row in days {
        let (id, day, amount, skipped): (String, _, _, _) = row?;
        by_hand.entry(id.clone()).or_default().insert(day);
        if skipped {
            skips.entry(id).or_default().insert(day);
        } else {
            amounts.entry(id).or_default().insert(day, amount);
        }
    }

    let mut timer = timer::current(conn)?;
    let mut stmt = conn.prepare(&format!(
        "SELECT id, name, icon, created_day, counts_earlier FROM habit
         WHERE deleted_at IS NULL {} ORDER BY position, id",
        and_is("id"),
    ))?;
    let habits = stmt.query_map(params_from_iter(only), |row| {
        let id: String = row.get(0)?;
        let mut habit = Habit {
            rules: rules
                .remove(&id)
                .ok_or(rusqlite::Error::QueryReturnedNoRows)?,
            amounts: amounts.remove(&id).unwrap_or_default(),
            skips: skips.remove(&id).unwrap_or_default(),
            by_hand: by_hand.remove(&id).unwrap_or_default(),
            complete: HashMap::new(),
            done: BTreeSet::new(),
            id,
            name: row.get(1)?,
            icon: row.get(2)?,
            created: row.get(3)?,
            counts_earlier: row.get(4)?,
        };
        habit.read_sources(conn)?;
        let done = habit.amounts.iter().filter(|(day, amount)| {
            let target = habit.rule(**day).kind.target();
            **amount >= target
        });
        // One to avoid is marked, never done.
        if !habit.is_avoided() {
            habit.done = done.map(|(day, _)| *day).collect();
        }
        if let Some(timer) = timer.take_if(|timer| timer.habit_id == habit.id)
            && timer.has_reached(&habit)
        {
            habit.done.insert(timer.day);
        }
        Ok(habit)
    })?;
    Ok(habits.collect::<Result<_, _>>()?)
}

fn rule(row: &Row<'_>) -> rusqlite::Result<Rule> {
    let columns = RuleColumns {
        kind: row.get("kind")?,
        target: row.get("target")?,
        unit: row.get("unit")?,
        schedule: row.get("schedule")?,
        schedule_value: row.get("schedule_value")?,
        source: row.get("source")?,
        workout: row.get("workout")?,
        workout_minutes: row.get("workout_minutes")?,
    };
    Ok(columns.rule(row.get("archived")?)?)
}
