//! The question of a Monday: another target with the numbers it follows from, and the answer. They
//! are kept, so that every change of the target can be explained later.

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, params};
use uuid::Uuid;

use crate::expenditure::{self, Origin, monday};
use crate::pace::{goal_kg, hundredths};
use crate::plan::{self, Reason, TargetError};
use crate::target::{Basis, Limit, tens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    /// The target stayed.
    Kept,
}

impl ToSql for Answer {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        let name = match self {
            Self::Accepted => "accepted",
            Self::Kept => "kept",
        };
        name.to_sql(a)
    }
}

impl FromSql for Answer {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "accepted" => Ok(Self::Accepted),
            "kept" => Ok(Self::Kept),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

/// What a check found, as it is shown: kcal in tens and kg to 0.01.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub monday: Date,
    /// The mean of a day.
    pub eaten: u32,
    /// The change of the trend a week, below 0 for a loss.
    pub weekly_kg: f64,
    /// The same as the goal has it.
    pub goal_kg: f64,
    /// So many of the `days` count.
    pub counted: u32,
    pub days: u32,
    /// What the target from before follows from.
    pub burned_before: u32,
    pub burned: u32,
    pub kcal_before: u32,
    pub kcal: u32,
    pub limit: Option<Limit>,
    pub reason: Reason,
    /// None while it is open, and if the week ended without one.
    pub answer: Option<Answer>,
    /// The day of the answer.
    pub answered: Option<Date>,
}

impl Question {
    /// From the old target to the new, below 0 when it is less.
    pub fn change(&self) -> i32 {
        self.kcal as i32 - self.kcal_before as i32
    }

    /// What the goal takes from what is burned, below 0 for less, so that both make the target.
    pub fn for_goal(&self) -> i32 {
        self.kcal as i32 - self.burned as i32
    }
}

/// Stores the question of this week, unless there is none or it is stored already. Called when the
/// checks are done. A check whose days were changed since it was made has no numbers to show.
pub(crate) fn store_open(
    store: &Store,
    id: Uuid,
    now: i64,
    today: Date,
) -> Result<(), TargetError> {
    let (conn, monday) = (store.conn(), monday(today));
    if of(conn, monday)?.is_some() {
        return Ok(());
    }
    let Some((proposal, new)) = plan::proposed(conn, today)? else {
        return Ok(());
    };
    let Some(check) = expenditure::check_again(store, monday, new.expenditure)? else {
        return Ok(());
    };
    let before = plan::basis(conn, today)?.map_or(new.expenditure, |old| old.expenditure);
    conn.execute(
        "INSERT INTO target_question
            (id, monday, eaten, weekly_kg, goal_kg, counted, days, burned_before, burned,
             kcal_before, kcal, kcal_limit, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT (monday) DO UPDATE SET
            eaten = excluded.eaten, weekly_kg = excluded.weekly_kg, goal_kg = excluded.goal_kg,
            counted = excluded.counted, days = excluded.days,
            burned_before = excluded.burned_before, burned = excluded.burned,
            kcal_before = excluded.kcal_before, kcal = excluded.kcal,
            kcal_limit = excluded.kcal_limit, answer = NULL, answered = NULL,
            updated_at = excluded.updated_at, deleted_at = NULL",
        params![
            id.to_string(),
            monday,
            check.eaten,
            check.trend_change * 7.0 / f64::from(check.days),
            goal_kg(new.choice.goal, new.kg),
            check.counted,
            check.days,
            before,
            new.expenditure,
            proposal.kcal_before,
            proposal.kcal,
            proposal.limit.map(Limit::name),
            now,
        ],
    )?;
    Ok(())
}

pub(crate) fn answer(
    conn: &Connection,
    now: i64,
    today: Date,
    answer: Answer,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE target_question SET answer = ?1, answered = ?2, updated_at = ?3
         WHERE monday = ?4 AND answer IS NULL AND deleted_at IS NULL",
        (answer, today, now, monday(today)),
    )?;
    Ok(())
}

/// Drops those after `day`, as [`expenditure::write`] does with the checks.
pub(crate) fn drop_after(conn: &Connection, now: i64, day: Date) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE target_question SET updated_at = ?1, deleted_at = ?1
         WHERE monday > ?2 AND deleted_at IS NULL",
        (now, day),
    )?;
    Ok(())
}

/// The numbers of the proposal of this week. None without one, and if they are not known.
pub fn open(store: &Store, today: Date) -> Result<Option<Question>, TargetError> {
    let Some(proposal) = plan::proposal(store, today)? else {
        return Ok(None);
    };
    let question = of(store.conn(), monday(today))?;
    Ok(question.filter(|question| {
        question.answer.is_none()
            && (question.kcal, question.kcal_before) == (proposal.kcal, proposal.kcal_before)
    }))
}

fn of(conn: &Connection, monday: Date) -> Result<Option<Question>, TargetError> {
    let sql = "SELECT * FROM target_question WHERE monday = ?1 AND deleted_at IS NULL";
    Ok(conn.query_row(sql, [monday], read).optional()?)
}

fn all(conn: &Connection, today: Date) -> Result<Vec<Question>, TargetError> {
    let sql = "SELECT * FROM target_question WHERE deleted_at IS NULL AND monday <= ?1
         ORDER BY monday";
    let mut stmt = conn.prepare(sql)?;
    let questions = stmt.query_map([today], read)?;
    Ok(questions.collect::<Result<_, _>>()?)
}

fn read(row: &Row<'_>) -> rusqlite::Result<Question> {
    let kcal = |column: &str| Ok::<_, rusqlite::Error>(tens(row.get(column)?) as u32);
    let limit: Option<String> = row.get("kcal_limit")?;
    let (burned, before): (f64, f64) = (row.get("burned")?, row.get("burned_before")?);
    let (kcal_after, kcal_before) = (row.get("kcal")?, row.get("kcal_before")?);
    Ok(Question {
        monday: row.get("monday")?,
        eaten: kcal("eaten")?,
        weekly_kg: hundredths(row.get("weekly_kg")?),
        goal_kg: hundredths(row.get("goal_kg")?),
        counted: row.get("counted")?,
        days: row.get("days")?,
        burned_before: tens(before) as u32,
        burned: tens(burned) as u32,
        kcal_before,
        kcal: kcal_after,
        limit: limit.as_deref().and_then(Limit::from_name),
        reason: Reason::of(kcal_after < kcal_before, burned < before),
        answer: row.get("answer")?,
        answered: row.get("answered")?,
    })
}

/// A time the target changed, or could have.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Asked(Question),
    Set(Set),
}

/// A target that came without a question, or with one whose numbers were not kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    pub day: Date,
    pub kcal: u32,
    /// From the target before, 0 for the first.
    pub change: i32,
    pub cause: Cause,
    /// In tens.
    pub burned: u32,
    /// Together with `burned` it makes the target.
    pub for_goal: i32,
    pub limit: Option<Limit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// With where its expenditure is from.
    First(Origin),
    /// Another goal or floor.
    Goal,
    /// The expenditure was typed.
    Typed,
    /// Only the date and the target are known.
    Unknown,
}

impl Change {
    /// Whether the target of today follows from it or one after it.
    fn is_made(&self) -> bool {
        match self {
            Self::Asked(question) => question.answer == Some(Answer::Accepted),
            Self::Set(_) => true,
        }
    }

    /// The day to show it with, which is that of its answer.
    pub fn day(&self) -> Date {
        match self {
            Self::Asked(question) => question.answered.unwrap_or(question.monday),
            Self::Set(set) => set.day,
        }
    }
}

/// Every question and every change of the target up to `today`, the latest first.
pub fn changes(store: &Store, today: Date) -> Result<Vec<Change>, TargetError> {
    let conn = store.conn();
    let mut questions = all(conn, today)?;
    // The one of this week stands on Today until it is answered.
    if open(store, today)?.is_some() {
        questions.pop();
    }
    let course = expenditure::course(conn, today)?;
    let targets = plan::all(conn, today)?;
    let mut changes = Vec::new();
    let mut before: Option<&Basis> = None;
    for (day, basis) in &targets {
        let (kcal, limit) = basis.kcal();
        let old = before.replace(basis);
        // The target of a day is what was set last: another one than that of the question it was
        // accepted with came after it.
        let accepted = questions.iter().find(|question| {
            question.answer == Some(Answer::Accepted) && question.answered == Some(*day)
        });
        let kcal_before = accepted.map(|question| question.kcal);
        let kcal_before = kcal_before.or(old.map(|old| old.kcal().0));
        let change = kcal_before.map_or(0, |before| kcal as i32 - before as i32);
        if kcal_before.is_some() && change == 0 {
            continue;
        }
        let decided = course.iter().rev().find(|e| e.day <= *day);
        let cause = match old {
            None => Cause::First(decided.map_or(Origin::Typed, |e| e.origin)),
            Some(old) if goal(old) != goal(basis) => Cause::Goal,
            Some(_) if decided.is_some_and(|e| e.day == *day && e.origin == Origin::Typed) => {
                Cause::Typed
            }
            Some(_) => Cause::Unknown,
        };
        let burned = tens(basis.expenditure) as u32;
        let set = Set {
            day: *day,
            kcal,
            change,
            cause,
            burned,
            for_goal: kcal as i32 - burned as i32,
            limit,
        };
        changes.push((*day, accepted.is_some(), Change::Set(set)));
    }
    // Any other question comes after what was set the same day.
    for change in questions.into_iter().map(Change::Asked) {
        changes.push((change.day(), false, change));
    }
    changes.sort_by_key(|(day, is_after, _)| (*day, *is_after));
    changes.reverse();
    Ok(changes.into_iter().map(|(_, _, change)| change).collect())
}

fn goal(basis: &Basis) -> (crate::target::Goal, u32) {
    (basis.choice.goal, basis.choice.floor)
}

/// How the target of today comes about.
#[derive(Debug, Clone, PartialEq)]
pub struct Sum {
    /// In tens.
    pub burned: u32,
    pub origin: Origin,
    /// Below 0 for less. Together with `burned` it makes `kcal`.
    pub for_goal: i32,
    /// The mean of the week.
    pub kcal: u32,
    pub limit: Option<Limit>,
    /// The last change that made it. The first target needs no reason but the `origin`.
    pub since: Option<Change>,
    /// The latest of all, also a question whose target was not taken.
    pub latest: Option<Change>,
}

/// None before the first goal.
pub fn sum(store: &Store, today: Date) -> Result<Option<Sum>, TargetError> {
    let Some(basis) = plan::basis(store.conn(), today)? else {
        return Ok(None);
    };
    let (kcal, limit) = basis.kcal();
    let burned = tens(basis.expenditure) as u32;
    let course = expenditure::course(store.conn(), today)?;
    let source = course.iter().rev().find(|e| e.kcal == basis.expenditure);
    let changes = changes(store, today)?;
    Ok(Some(Sum {
        burned,
        origin: source.map_or(Origin::Typed, |e| e.origin),
        for_goal: kcal as i32 - burned as i32,
        kcal,
        limit,
        since: changes.iter().find(|change| change.is_made()).cloned(),
        latest: changes.into_iter().next(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days::Mark;
    use crate::fixture::{Fixture, day};
    use crate::target::{Choice, Goal};

    fn asked(f: &Fixture, today: i32) -> Option<Question> {
        open(&f.store, day(today)).unwrap()
    }

    /// The changes in words, the latest first.
    fn told(f: &Fixture, today: i32) -> Vec<String> {
        let changes = changes(&f.store, day(today)).unwrap().into_iter();
        let told = changes.map(|change| match change {
            Change::Asked(q) => format!(
                "{} {:?} {} from {}",
                q.monday, q.answer, q.kcal, q.kcal_before
            ),
            Change::Set(set) => {
                format!("{} {:?} {} {:+}", set.day, set.cause, set.kcal, set.change)
            }
        });
        told.collect()
    }

    fn accept(f: &Fixture, today: i32) {
        plan::accept(&f.store, Uuid::now_v7(), 1, day(today)).unwrap();
    }

    #[test]
    fn its_numbers_lead_to_its_target() {
        let f = Fixture::checked();
        let q = asked(&f, 21).unwrap();
        assert_eq!((q.eaten, q.counted, q.days), (2200, 12, 14));
        assert_eq!((q.weekly_kg, q.goal_kg), (-0.05, -0.4));
        assert_eq!((q.burned_before, q.burned), (2400, 2340));
        assert_eq!((q.kcal_before, q.kcal, q.change()), (1960, 1900, -60));
        assert_eq!((q.limit, q.reason), (None, Reason::BurnsLess));
        // 011: what was eaten less what the weight says, trusted as far as days count.
        let raw = f64::from(q.eaten) - q.weekly_kg * 7700.0 / 7.0;
        let trust = f64::from(q.counted) / 28.0;
        let burned = 2400.0 + trust * (raw - 2400.0);
        assert_eq!(tens(burned) as u32, q.burned);
        assert_eq!(tens(burned + q.goal_kg * 1100.0) as u32, q.kcal);
        assert_eq!(q.for_goal(), -440);
    }

    #[test]
    fn a_limit_is_kept_with_it() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 100.0);
        f.choose(0, Choice::new(Goal::Lose(1.0)));
        f.weigh_daily(1..21, 100.0);
        f.eat_daily(0..21, 1700.0);
        f.catch_up(21);
        let q = asked(&f, 21).unwrap();
        // The check moves by its most, and the target is no less than 75 % of 2250.
        assert_eq!((q.eaten, q.weekly_kg, q.burned), (1700, 0.0, 2250));
        assert_eq!((q.goal_kg, q.limit), (-1.0, Some(Limit::Share)));
        assert_eq!((q.kcal_before, q.kcal), (1800, 1690));
        accept(&f, 21);
        let sum = sum(&f.store, day(21)).unwrap().unwrap();
        assert_eq!((sum.burned, sum.for_goal, sum.kcal), (2250, -560, 1690));
        assert_eq!(
            (sum.limit, sum.origin),
            (Some(Limit::Share), Origin::Learned)
        );
        let Some(Change::Asked(told)) = sum.since else {
            panic!("the question made the target");
        };
        let answered = Question {
            answer: Some(Answer::Accepted),
            answered: Some(day(21)),
            ..q
        };
        assert_eq!(told, answered);
    }

    #[test]
    fn every_change_is_told_with_its_answer() {
        let first = "2026-03-02 First(Typed) 1960 +0";
        let f = Fixture::checked();
        // Open it is a question, not a change.
        assert_eq!(told(&f, 23), [first]);
        accept(&f, 23);
        assert_eq!(asked(&f, 23), None);
        assert_eq!(
            told(&f, 23),
            ["2026-03-23 Some(Accepted) 1900 from 1960", first]
        );
        let sum_of = |today| sum(&f.store, day(today)).unwrap().unwrap();
        assert_eq!(sum_of(23).since.unwrap().day(), day(23));
        assert_eq!(sum_of(22).kcal, 1960);

        plan::set_expenditure(&f.store, Uuid::now_v7, 1, day(24), 2500.0).unwrap();
        f.choose(25, Choice::new(Goal::Hold));
        // Other protein is no other target.
        let choice = Choice::new(Goal::Hold);
        f.choose(
            26,
            Choice {
                protein_per_kg: 2.0,
                ..choice
            },
        );
        assert_eq!(
            told(&f, 26)[..2],
            ["2026-03-27 Goal 2500 +440", "2026-03-26 Typed 2060 +160"]
        );

        // The same day, and back to the target from before.
        let f = Fixture::checked();
        accept(&f, 23);
        plan::set_expenditure(&f.store, Uuid::now_v7, 1, day(23), 2400.0).unwrap();
        let accepted = "2026-03-23 Some(Accepted) 1900 from 1960";
        assert_eq!(told(&f, 23), ["2026-03-25 Typed 1960 +60", accepted, first]);
        f.choose(23, Choice::new(Goal::Hold));
        assert_eq!(told(&f, 23)[0], "2026-03-25 Goal 2400 +500");
        assert_eq!(told(&f, 23)[1..], [accepted, first]);
        let since = sum(&f.store, day(23)).unwrap().unwrap().since;
        assert!(matches!(since, Some(Change::Set(set)) if set.kcal == 2400));

        let f = Fixture::checked();
        plan::keep(&f.store, 1, day(22)).unwrap();
        assert_eq!(
            told(&f, 22),
            ["2026-03-23 Some(Kept) 1900 from 1960", first]
        );
        let sum = sum(&f.store, day(22)).unwrap().unwrap();
        assert_eq!((sum.kcal, sum.burned), (1960, 2400));
        assert!(matches!(sum.since, Some(Change::Set(_))));
        assert!(matches!(sum.latest, Some(Change::Asked(_))));

        // Without an answer it stands there once the week is over.
        let f = Fixture::checked();
        assert_eq!(told(&f, 27), [first]);
        assert_eq!(told(&f, 28), ["2026-03-23 None 1900 from 1960", first]);
    }

    #[test]
    fn what_was_never_kept_is_told_by_date_and_target() {
        let f = Fixture::checked();
        let conn = f.store.conn();
        // As an older version left it, in the middle of the week.
        conn.execute("DELETE FROM target_question", ()).unwrap();
        assert_eq!(asked(&f, 22), None);
        assert!(plan::proposal(&f.store, day(22)).unwrap().is_some());
        f.catch_up(22);
        assert_eq!(asked(&f, 22).unwrap().eaten, 2200);

        conn.execute("DELETE FROM target_question", ()).unwrap();
        accept(&f, 22);
        f.catch_up(22);
        assert_eq!(told(&f, 22)[0], "2026-03-24 Unknown 1900 -60");
    }

    #[test]
    fn a_check_that_no_longer_fits_its_days_shows_no_numbers() {
        let f = Fixture::checked();
        f.store
            .conn()
            .execute("DELETE FROM target_question", ())
            .unwrap();
        f.mark(10, Mark::Incomplete);
        f.catch_up(22);
        assert_eq!(asked(&f, 22), None);
        assert!(plan::proposal(&f.store, day(22)).unwrap().is_some());
        // Stored before the change it stays as it was asked.
        let f = Fixture::checked();
        f.mark(10, Mark::Incomplete);
        f.catch_up(22);
        assert_eq!(asked(&f, 22).unwrap().counted, 12);
    }
}
