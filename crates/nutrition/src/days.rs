//! Which days of the food log count for the expenditure.

use std::collections::{BTreeMap, BTreeSet};

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use uuid::Uuid;

use crate::log::{self, Meal};
use crate::plan::{self, TargetError};

/// How many days before today are asked about.
const ASKED_DAYS: i32 = 28;

/// What the user said about a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Does not count.
    Incomplete,
    /// Counts, also without an entry.
    Fasted,
    /// Counts like a day without a mark, but is not asked about.
    Complete,
}

impl Mark {
    const ALL: [Self; 3] = [Self::Incomplete, Self::Fasted, Self::Complete];

    fn name(self) -> &'static str {
        match self {
            Self::Incomplete => "incomplete",
            Self::Fasted => "fasted",
            Self::Complete => "complete",
        }
    }
}

impl ToSql for Mark {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        self.name().to_sql(a)
    }
}

impl FromSql for Mark {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let stored = value.as_str()?;
        let mark = Self::ALL.into_iter().find(|mark| mark.name() == stored);
        mark.ok_or(FromSqlError::InvalidType)
    }
}

/// Marks a day, or unmarks it with [`Mark::Complete`]. `id` is used if the day has no row yet.
pub fn mark(
    store: &Store,
    id: Uuid,
    now: i64,
    today: Date,
    day: Date,
    mark: Mark,
) -> Result<(), TargetError> {
    if day > today {
        return Err(TargetError::FutureDay);
    }
    store.conn().execute(
        "INSERT INTO food_day (id, day, mark, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (day) DO UPDATE SET
            mark = excluded.mark, updated_at = excluded.updated_at, deleted_at = NULL",
        (id.to_string(), day, mark, now),
    )?;
    Ok(())
}

/// None for a day never marked.
pub fn marked(store: &Store, day: Date) -> Result<Option<Mark>, TargetError> {
    Ok(marks(store)?.remove(&day))
}

/// Whether `day` is marked incomplete, for the switch in a check-in. None without a goal, and on a
/// fasted day: the switch would replace its mark.
pub fn incomplete(store: &Store, today: Date, day: Date) -> Result<Option<bool>, TargetError> {
    let mark = marked(store, day)?;
    if mark == Some(Mark::Fasted) || !plan::has_goal(store, today)? {
        return Ok(None);
    }
    Ok(Some(mark == Some(Mark::Incomplete)))
}

/// The main meals without an entry, none on a fasted day. Nobody has to have a snack.
pub fn open_meals(store: &Store, day: Date) -> Result<Vec<Meal>, TargetError> {
    if marked(store, day)? == Some(Mark::Fasted) {
        return Ok(Vec::new());
    }
    let entries = log::of_day(store.conn(), day)?;
    let is_open = |meal: &Meal| *meal != Meal::Snacks && entries.iter().all(|e| e.meal != *meal);
    Ok(Meal::ALL.into_iter().filter(is_open).collect())
}

/// A day that may lack entries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Doubt {
    pub day: Date,
    pub kcal: f64,
}

/// The days to ask about, the latest first: those of the last four weeks without a mark and with
/// less than half the median of the others that count. A mark answers the question.
pub fn doubts(store: &Store, today: Date) -> Result<Vec<Doubt>, TargetError> {
    let start = today.saturating_sub(ASKED_DAYS.days());
    let counted = Counted::load(store)?.between(start, today);
    let days = counted
        .into_iter()
        .map(|day| Ok((day, kcal(store, day)?)))
        .collect::<Result<Vec<_>, TargetError>>()?;
    let marks = marks(store)?;
    let is_low = |day: Date, kcal: f64| {
        let others = days.iter().filter(|(other, _)| *other != day);
        median(others.map(|(_, kcal)| *kcal).collect()).is_some_and(|m| kcal < m / 2.0)
    };
    let asked = days.iter().rev().copied();
    let asked = asked.filter(|(day, kcal)| !marks.contains_key(day) && is_low(*day, *kcal));
    Ok(asked.map(|(day, kcal)| Doubt { day, kcal }).collect())
}

/// The day that Food asks about while it shows `shown`: that day itself, or the latest of all on
/// today. None without a goal, for only a target is learned from the days.
pub fn question(store: &Store, today: Date, shown: Date) -> Result<Option<Doubt>, TargetError> {
    if !plan::has_goal(store, today)? {
        return Ok(None);
    }
    let mut doubts = doubts(store, today)?.into_iter();
    Ok(doubts.find(|doubt| shown == today || doubt.day == shown))
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let (low, high) = (values.len().checked_sub(1)? / 2, values.len() / 2);
    Some((values[low] + values[high]) / 2.0)
}

/// What was eaten on a day that counts: nothing on a fasted one.
pub(crate) fn kcal(store: &Store, day: Date) -> Result<f64, TargetError> {
    Ok(log::summary(store, day)?.map_or(0.0, |totals| totals.kcal))
}

/// The days that count, today and later ones included.
pub(crate) struct Counted {
    /// The first day with an entry, whether it counts or not.
    pub first_logged: Option<Date>,
    days: BTreeSet<Date>,
}

impl Counted {
    pub fn load(store: &Store) -> Result<Self, TargetError> {
        let mut stmt = store
            .conn()
            .prepare("SELECT DISTINCT day FROM food_entry WHERE deleted_at IS NULL")?;
        let days = stmt.query_map((), |row| row.get(0))?;
        let mut days = days.collect::<rusqlite::Result<BTreeSet<Date>>>()?;
        let first_logged = days.first().copied();
        for (day, mark) in marks(store)? {
            match mark {
                Mark::Incomplete => days.remove(&day),
                Mark::Fasted => days.insert(day),
                Mark::Complete => false,
            };
        }
        Ok(Self { first_logged, days })
    }

    /// From `start` until the day before `end`.
    pub fn between(&self, start: Date, end: Date) -> Vec<Date> {
        let days = self.days.iter().copied();
        days.filter(|day| (start..end).contains(day)).collect()
    }
}

fn marks(store: &Store) -> Result<BTreeMap<Date, Mark>, TargetError> {
    let sql = "SELECT day, mark FROM food_day WHERE deleted_at IS NULL";
    let mut stmt = store.conn().prepare(sql)?;
    let marks = stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(marks.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day};
    use crate::target::{Choice, Goal};

    #[test]
    fn a_fasted_day_has_no_open_meals_and_no_switch() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        let open = |n| open_meals(&f.store, day(n)).unwrap();
        let incomplete = |n| incomplete(&f.store, day(9), day(n)).unwrap();
        assert_eq!(incomplete(1), None, "without a goal");
        f.choose(0, Choice::new(Goal::Hold));
        assert_eq!(open(1), [Meal::Breakfast, Meal::Lunch, Meal::Dinner]);
        assert_eq!(incomplete(1), Some(false));
        f.eat(1, 500.0);
        f.mark(1, Mark::Incomplete);
        assert_eq!(open(1), [Meal::Breakfast, Meal::Dinner]);
        assert_eq!(incomplete(1), Some(true));

        f.mark(2, Mark::Fasted);
        assert_eq!((open(2), incomplete(2)), (vec![], None));
        f.mark(2, Mark::Complete);
        assert_eq!((open(2).len(), incomplete(2)), (3, Some(false)));
    }

    #[test]
    fn a_day_below_half_the_median_of_the_others_is_asked_about_once() {
        let f = Fixture::empty_store();
        let asked = |today| {
            let doubts = doubts(&f.store, day(today)).unwrap();
            doubts.iter().map(|d| d.day).collect::<Vec<_>>()
        };
        f.eat(1, 900.0);
        assert_eq!(asked(6), []);
        // The others are 1800, 2000, 2200 and 2400: half their median is 1050.
        for (n, kcal) in [(2, 1800.0), (3, 2000.0), (4, 2200.0), (5, 2400.0)] {
            f.eat(n, kcal);
        }
        // Today is not over.
        f.eat(6, 100.0);
        assert_eq!(asked(6), [day(1)]);
        assert_eq!(asked(7), [day(6), day(1)]);
        f.mark(1, Mark::Complete);
        f.mark(6, Mark::Incomplete);
        assert_eq!(asked(7), []);
        // Unmarked again it counts, and is not asked about.
        f.mark(6, Mark::Complete);
        assert_eq!(asked(7), []);

        f.empty(1);
        // Half the median of 100, 1800, 2000, 2200 and 2400 is 1000.
        f.eat(7, 1000.0);
        assert_eq!(asked(8), []);
        f.empty(7);
        f.eat(7, 999.0);
        assert_eq!(asked(8), [day(7)]);
        assert!(asked(36).is_empty());

        let question = |shown| question(&f.store, day(8), day(shown)).unwrap();
        assert_eq!(question(8), None);
        f.weigh(0, 80.0);
        plan::set_expenditure(&f.store, Uuid::now_v7, 1, day(8), 2400.0).unwrap();
        f.choose(8, Choice::new(Goal::Hold));
        assert_eq!(question(8).unwrap().day, day(7));
        assert_eq!((question(7), question(6)), (question(8), None));

        let future = mark(&f.store, Uuid::now_v7(), 1, day(8), day(9), Mark::Fasted);
        assert!(matches!(future, Err(TargetError::FutureDay)));
    }
}
