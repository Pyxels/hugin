//! The targets as they were decided: from which day on which one holds, and the weekly proposal.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use rusqlite::{Connection, Row, params};
use uuid::Uuid;

use crate::expenditure::{self, Expenditure, Hold, KCAL, Origin};
use crate::food::FoodError;
use crate::log;
use crate::target::{Basis, Choice, Goal, Limit, Target, weekly_kg};
use crate::weight::{self, Trend, WeightError};

/// For how long after a change of the goal water weight can shift the expenditure.
const WATER_DAYS: i32 = 28;

/// How far a proposed target is from the one there is, in kcal. Less is mostly noise.
const LEAST_CHANGE: u32 = 50;

#[derive(Debug, thiserror::Error)]
pub enum TargetError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Food(#[from] FoodError),
    #[error(transparent)]
    Weight(#[from] WeightError),
    #[error("a target needs a weight")]
    NoWeight,
    #[error("a target needs a typed expenditure, as Garmin has too few days")]
    NoExpenditure,
    #[error("a number is out of range")]
    OutOfRange,
    #[error("a future day cannot be marked")]
    FutureDay,
}

/// What a first target would start with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    /// None without a weight, which has to be logged first.
    pub trend_kg: Option<f64>,
    /// The one there is, else that of Garmin. None if it has to be typed.
    pub expenditure: Option<(f64, Origin)>,
}

pub fn setup(store: &Store, today: Date) -> Result<Setup, TargetError> {
    Ok(Setup {
        trend_kg: trend_kg(store)?,
        expenditure: start(store.conn(), today)?.map(|start| (start.kcal, start.origin)),
    })
}

/// The expenditure there is, else that of Garmin.
fn start(conn: &Connection, today: Date) -> Result<Option<Expenditure>, TargetError> {
    if let Some(current) = expenditure::latest(conn, today)? {
        return Ok(Some(current));
    }
    let garmin = expenditure::from_garmin(conn, today)?;
    Ok(garmin.map(|kcal| set_by_hand(today, kcal, Origin::Garmin)))
}

fn set_by_hand(day: Date, kcal: f64, origin: Origin) -> Expenditure {
    Expenditure {
        day,
        kcal,
        origin,
        kg: None,
        is_kept: false,
    }
}

fn trend_kg(store: &Store) -> Result<Option<f64>, TargetError> {
    Ok(Trend::of(&weight::entries(store)?).map(|trend| trend.current()))
}

/// Sets what the target follows from, from `today` on. A new goal or floor takes the expenditure
/// and weight of today. Any other change keeps those of the target, so that it does not accept a
/// proposal on the way.
pub fn choose(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    choice: Choice,
) -> Result<(), TargetError> {
    if !choice.is_valid() {
        return Err(TargetError::OutOfRange);
    }
    let tx = store.conn().unchecked_transaction()?;
    let same_target = basis(&tx, today)?
        .filter(|old| old.choice.goal == choice.goal && old.choice.floor == choice.floor);
    let basis = if let Some(old) = same_target {
        Basis { choice, ..old }
    } else {
        let kg = trend_kg(store)?.ok_or(TargetError::NoWeight)?;
        let start = start(&tx, today)?.ok_or(TargetError::NoExpenditure)?;
        if expenditure::latest(&tx, today)?.is_none() {
            expenditure::write(&tx, new_id(), now, &start)?;
        }
        Basis {
            choice,
            expenditure: start.kcal,
            kg,
        }
    };
    write(&tx, new_id(), now, today, &basis)?;
    Ok(tx.commit()?)
}

/// Sets the expenditure by hand, also before there is a goal. The target follows from `today` on.
pub fn set_expenditure(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    kcal: f64,
) -> Result<(), TargetError> {
    if !KCAL.contains(&kcal) {
        return Err(TargetError::OutOfRange);
    }
    let tx = store.conn().unchecked_transaction()?;
    let typed = set_by_hand(today, kcal, Origin::Typed);
    expenditure::write(&tx, new_id(), now, &typed)?;
    if let Some(old) = basis(&tx, today)? {
        let basis = Basis {
            expenditure: kcal,
            kg: trend_kg(store)?.unwrap_or(old.kg),
            ..old
        };
        write(&tx, new_id(), now, today, &basis)?;
    }
    Ok(tx.commit()?)
}

/// A day on Food and Today.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Day {
    pub target: Target,
    /// In kcal, below 0 when more was eaten.
    pub left: i32,
}

/// None before the first goal.
pub fn day(store: &Store, day: Date) -> Result<Option<Day>, TargetError> {
    let Some(basis) = basis(store.conn(), day)? else {
        return Ok(None);
    };
    let target = basis.on(day.weekday());
    let eaten = log::summary(store, day)?.map_or(0.0, |totals| totals.kcal);
    Ok(Some(Day {
        target,
        left: target.kcal as i32 - eaten.round() as i32,
    }))
}

/// The targets screen.
#[derive(Debug, PartialEq)]
pub struct Screen {
    pub choice: Choice,
    /// The mean of the week.
    pub kcal: u32,
    pub limit: Option<Limit>,
    /// The change the target leads to with the expenditure of today, below 0 for a loss.
    pub weekly_kg: f64,
    /// The same in percent of the trend weight.
    pub weekly_percent: f64,
    /// How much more the higher days get, in percent: less than chosen if the floor limits it.
    pub higher_percent: u32,
    /// From Monday on.
    pub week: [(Weekday, Target); 7],
    /// Oldest first, the last one holds today.
    pub course: Vec<Expenditure>,
    /// Why the expenditure cannot be learned right now.
    pub hold: Option<Hold>,
    /// Whether the goal changed in the last four weeks.
    pub is_goal_new: bool,
}

/// None before the first goal.
pub fn screen(store: &Store, today: Date) -> Result<Option<Screen>, TargetError> {
    let all = all(store.conn(), today)?;
    let course = expenditure::course(store.conn(), today)?;
    let (Some((_, basis)), Some(current)) = (all.last(), course.last()) else {
        return Ok(None);
    };
    let (kcal, limit) = basis.kcal();
    let weekly_kg = weekly_kg(kcal, current.kcal);
    let mut weekday = Weekday::Monday.cycle_forward();
    Ok(Some(Screen {
        choice: basis.choice.clone(),
        kcal,
        limit,
        weekly_kg,
        weekly_percent: weekly_kg / basis.kg * 100.0,
        higher_percent: basis.higher_percent(),
        week: std::array::from_fn(|_| {
            let day = weekday.next().unwrap_or(Weekday::Monday);
            (day, basis.on(day))
        }),
        hold: expenditure::hold(store, today)?,
        is_goal_new: goal_since(&all)
            .is_some_and(|since| today < since.saturating_add(WATER_DAYS.days())),
        course,
    }))
}

/// Since when the latest goal holds.
fn goal_since(all: &[(Date, Basis)]) -> Option<Date> {
    let goal = all.last()?.1.choice.goal;
    let same = all.iter().rev();
    let same = same.take_while(|(_, basis)| basis.choice.goal == goal);
    same.last().map(|(day, _)| *day)
}

/// Another target, from the check of this week's Monday.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub kcal: u32,
    pub limit: Option<Limit>,
    /// The target it replaces.
    pub kcal_before: u32,
    pub expenditure: f64,
    /// The one the target there is follows from.
    pub expenditure_before: f64,
}

/// None when there is nothing to answer: the check was held, is answered or changes the target
/// too little.
pub fn proposal(store: &Store, today: Date) -> Result<Option<Proposal>, TargetError> {
    Ok(proposed(store.conn(), today)?.map(|(proposal, _)| proposal))
}

/// Makes the proposed target that of `today` and later days. Does nothing without a proposal.
pub fn accept(store: &Store, id: Uuid, now: i64, today: Date) -> Result<(), TargetError> {
    let tx = store.conn().unchecked_transaction()?;
    if let Some((_, basis)) = proposed(&tx, today)? {
        write(&tx, id, now, today, &basis)?;
    }
    Ok(tx.commit()?)
}

/// Declines the proposal: the target stays.
pub fn keep(store: &Store, now: i64, today: Date) -> Result<(), TargetError> {
    store.conn().execute(
        "UPDATE expenditure SET is_kept = 1, updated_at = ?1
         WHERE day = ?2 AND kg IS NOT NULL AND deleted_at IS NULL",
        (now, expenditure::monday(today)),
    )?;
    Ok(())
}

fn proposed(conn: &Connection, today: Date) -> Result<Option<(Proposal, Basis)>, TargetError> {
    let (Some(old), Some(check)) = (basis(conn, today)?, expenditure::latest(conn, today)?) else {
        return Ok(None);
    };
    let is_open =
        check.day == expenditure::monday(today) && !check.is_kept && check.kcal != old.expenditure;
    let Some(kg) = check.kg.filter(|_| is_open) else {
        return Ok(None);
    };
    let (kcal_before, _) = old.kcal();
    let expenditure_before = old.expenditure;
    let new = Basis {
        expenditure: check.kcal,
        kg,
        ..old
    };
    let (kcal, limit) = new.kcal();
    let proposal = Proposal {
        kcal,
        limit,
        kcal_before,
        expenditure: check.kcal,
        expenditure_before,
    };
    Ok((kcal.abs_diff(kcal_before) >= LEAST_CHANGE).then_some((proposal, new)))
}

/// What the target of `day` follows from, None before the first.
fn basis(conn: &Connection, day: Date) -> Result<Option<Basis>, TargetError> {
    Ok(all(conn, day)?.pop().map(|(_, basis)| basis))
}

/// Up to `day`, oldest first, each with the day it holds from.
fn all(conn: &Connection, day: Date) -> Result<Vec<(Date, Basis)>, TargetError> {
    let sql = "SELECT * FROM target WHERE deleted_at IS NULL AND day <= ?1 ORDER BY day";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([day], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn read(row: &Row<'_>) -> rusqlite::Result<(Date, Basis)> {
    let higher: i64 = row.get("higher_days")?;
    let week = Weekday::Monday.cycle_forward().take(7);
    let basis = Basis {
        choice: Choice {
            goal: Goal::from_signed_percent(row.get("weekly_percent")?),
            floor: row.get("floor")?,
            protein_per_kg: row.get("protein_per_kg")?,
            fat_percent: row.get("fat_percent")?,
            higher_days: week.filter(|day| higher & bit(*day) != 0).collect(),
            higher_percent: row.get("higher_percent")?,
        },
        expenditure: row.get("expenditure")?,
        kg: row.get("kg")?,
    };
    Ok((row.get("day")?, basis))
}

/// Writes the target from `day` on. Later ones, from a clock that was ahead, are dropped.
fn write(conn: &Connection, id: Uuid, now: i64, day: Date, basis: &Basis) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE target SET updated_at = ?1, deleted_at = ?1 WHERE day > ?2 AND deleted_at IS NULL",
        (now, day),
    )?;
    let choice = &basis.choice;
    let higher = choice.higher_days.iter();
    conn.execute(
        "INSERT INTO target
            (id, day, weekly_percent, floor, protein_per_kg, fat_percent, higher_days,
             higher_percent, expenditure, kg, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (day) DO UPDATE SET
            weekly_percent = excluded.weekly_percent, floor = excluded.floor,
            protein_per_kg = excluded.protein_per_kg, fat_percent = excluded.fat_percent,
            higher_days = excluded.higher_days, higher_percent = excluded.higher_percent,
            expenditure = excluded.expenditure, kg = excluded.kg,
            updated_at = excluded.updated_at, deleted_at = NULL",
        params![
            id.to_string(),
            day,
            choice.goal.signed_percent(),
            choice.floor,
            choice.protein_per_kg,
            choice.fat_percent,
            higher.fold(0, |set, day| set | bit(*day)),
            choice.higher_percent,
            basis.expenditure,
            basis.kg,
            now,
        ],
    )?;
    Ok(())
}

/// Monday is the lowest.
fn bit(day: Weekday) -> i64 {
    1 << day.to_monday_zero_offset()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day as date};

    /// Day 21 is the Monday of the check worked out in `expenditure`: it goes from 2400 to
    /// 2337.857 kcal and the trend from 80 to 79.9 kg.
    fn checked() -> Fixture {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Lose(0.5)));
        f.weigh_daily(1..20, 80.0);
        f.weigh(20, 79.0);
        f.eat_daily(6..12, 2100.0);
        f.eat_daily(14..20, 2300.0);
        f.catch_up(21);
        f
    }

    fn kcal(f: &Fixture, n: i32) -> u32 {
        day(&f.store, date(n)).unwrap().unwrap().target.kcal
    }

    fn proposed_kcal(f: &Fixture, today: i32) -> Option<u32> {
        proposal(&f.store, date(today)).unwrap().map(|p| p.kcal)
    }

    #[test]
    fn an_accepted_proposal_holds_from_that_day() {
        let f = checked();
        // 2400 - 0.4 * 1100 = 1960, and 2337.857 - 0.3995 * 1100 = 1898.4.
        let proposal = proposal(&f.store, date(22)).unwrap().unwrap();
        assert_eq!((proposal.kcal, proposal.kcal_before), (1900, 1960));
        assert_eq!(proposal.expenditure.round(), 2338.0);
        assert_eq!(proposal.expenditure_before, 2400.0);
        assert_eq!(kcal(&f, 22), 1960);

        for _ in 0..2 {
            accept(&f.store, Uuid::now_v7(), 1, date(22)).unwrap();
            assert_eq!(proposed_kcal(&f, 22), None);
            assert_eq!(
                (kcal(&f, 21), kcal(&f, 22), kcal(&f, 99)),
                (1960, 1900, 1900)
            );
        }
        // What is corrected afterwards brings no second one.
        f.eat_daily(0..21, 500.0);
        f.weigh(19, 90.0);
        f.catch_up(23);
        assert_eq!(proposed_kcal(&f, 23), None);
        assert_eq!(day(&f.store, date(-1)).unwrap(), None);
    }

    #[test]
    fn a_declined_proposal_leaves_the_target_also_when_the_macros_change() {
        let f = checked();
        let mut choice = Choice::new(Goal::Lose(0.5));
        choice.protein_per_kg = 2.0;
        f.choose(21, choice.clone());
        assert_eq!((kcal(&f, 21), proposed_kcal(&f, 21)), (1960, Some(1900)));
        keep(&f.store, 1, date(21)).unwrap();
        f.catch_up(22);
        choice.fat_percent = 35;
        f.choose(22, choice.clone());
        assert_eq!((kcal(&f, 22), proposed_kcal(&f, 22)), (1960, None));
        // A new goal starts from what is known today: 2337.857 + 0.2 * 1100 = 2557.6.
        choice.goal = Goal::Gain(0.25);
        f.choose(23, choice);
        assert_eq!((kcal(&f, 23), proposed_kcal(&f, 23)), (2560, None));
    }

    #[test]
    fn small_changes_add_up_until_they_are_proposed() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        let mut choice = Choice::new(Goal::Hold);
        choice.higher_days = vec![Weekday::Sunday];
        f.choose(0, choice);
        let check = |n, kcal| {
            let checked = Expenditure {
                kg: Some(80.0),
                ..set_by_hand(date(n), kcal, Origin::Learned)
            };
            expenditure::write(f.store.conn(), Uuid::now_v7(), 1, &checked).unwrap();
            proposed_kcal(&f, n)
        };
        // The rounded targets count: 2360, 2440, then 2350 and 2450.
        assert_eq!((check(7, 2355.0), check(14, 2444.9)), (None, None));
        // Without a proposal there is nothing to accept.
        accept(&f.store, Uuid::now_v7(), 1, date(14)).unwrap();
        assert_eq!(kcal(&f, 20), 2880);
        assert_eq!(
            (check(21, 2354.9), check(28, 2445.0)),
            (Some(2350), Some(2450))
        );

        // A declined one counts against the target that stayed, an accepted one becomes it.
        keep(&f.store, 1, date(28)).unwrap();
        assert_eq!(proposed_kcal(&f, 28), None);
        assert_eq!(check(35, 2450.0), Some(2450));
        accept(&f.store, Uuid::now_v7(), 1, date(35)).unwrap();
        // 2450 * (7 - 1.2) / 6 = 2368.3 and 2450 * 1.2 = 2940.
        assert_eq!((kcal(&f, 35), kcal(&f, 41)), (2370, 2940));
        assert_eq!((check(42, 2490.0), check(49, 2500.0)), (None, Some(2500)));
    }

    #[test]
    fn an_unanswered_proposal_ends_with_its_week() {
        let f = checked();
        assert_eq!(proposed_kcal(&f, 27), Some(1900));
        f.catch_up(28);
        assert_eq!((proposed_kcal(&f, 28), kcal(&f, 28)), (None, 1960));
    }

    #[test]
    fn a_typed_expenditure_moves_the_target_and_ends_the_proposal() {
        let f = checked();
        let set = |kcal| set_expenditure(&f.store, Uuid::now_v7, 1, date(21), kcal);
        for absurd in [999.0, 6001.0, f64::NAN] {
            assert!(matches!(set(absurd), Err(TargetError::OutOfRange)));
        }
        set(3000.0).unwrap();
        // 3000 - 0.3995 * 1100 = 2560.6; the check of the same Monday does not run again.
        f.catch_up(21);
        assert_eq!((kcal(&f, 21), proposed_kcal(&f, 21)), (2560, None));
        assert_eq!((f.expenditure(21), kcal(&f, 20)), (3000.0, 1960));
    }

    #[test]
    fn past_days_keep_their_target_and_the_eaten_is_taken_off() {
        let f = checked();
        let mut choice = Choice::new(Goal::Lose(0.5));
        choice.higher_days = vec![Weekday::Tuesday];
        f.choose(22, choice);
        // Tuesday and Wednesday, a week before and now: 1960 * (7 - 1.2) / 6 = 1894.7.
        let week = [15, 16, 22, 23].map(|n| kcal(&f, n));
        assert_eq!(week, [1960, 1960, 2350, 1890]);
        let left = |n| day(&f.store, date(n)).unwrap().unwrap().left;
        assert_eq!((left(15), left(22)), (-340, 2350));
    }

    #[test]
    fn a_decision_after_the_clock_was_ahead_replaces_the_later_ones() {
        let f = checked();
        f.choose(400, Choice::new(Goal::Hold));
        f.choose(22, Choice::new(Goal::Gain(0.25)));
        assert_eq!(kcal(&f, 22), kcal(&f, 500));
    }

    #[test]
    fn the_screen_shows_the_resulting_rate_and_a_new_goal() {
        let f = checked();
        let at = |n| screen(&f.store, date(n)).unwrap().unwrap();
        let screen = at(21);
        assert_eq!(
            (screen.kcal, screen.limit, screen.course.len()),
            (1960, None, 2)
        );
        // (1960 - 2337.857) / 1100, of 80 kg.
        assert_eq!((screen.weekly_kg * 1000.0).round(), -344.0);
        assert_eq!((screen.weekly_percent * 1000.0).round(), -429.0);
        assert_eq!(
            screen.week[0].1,
            day(&f.store, date(21)).unwrap().unwrap().target
        );
        assert_eq!(screen.hold, None);

        let mut choice = Choice::new(Goal::Lose(0.5));
        choice.fat_percent = 40;
        f.choose(23, choice.clone());
        assert!(at(27).is_goal_new && !at(28).is_goal_new);
        choice.goal = Goal::Hold;
        f.choose(40, choice);
        assert!(at(67).is_goal_new && !at(68).is_goal_new);
    }
}
