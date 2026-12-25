//! The targets as they were decided: from which day on which one holds, and the weekly proposal.

use hugin_store::{Store, StoreError};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use rusqlite::{Connection, Row, params};
use uuid::Uuid;

use crate::expenditure::{self, Expenditure, Hold, KCAL, Origin};
use crate::food::FoodError;
use crate::log::{self, Totals};
use crate::pace::hundredths;
use crate::question::{self, Answer};
use crate::target::{Basis, Choice, GivenUp, Goal, KCAL_PER_WEEKLY_KG, Limit, Target, weekly_kg};
use crate::training;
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
    Store(#[from] StoreError),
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

/// Sets what the target follows from, from `today` on.
pub fn choose(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    choice: Choice,
) -> Result<(), TargetError> {
    let tx = store.transaction()?;
    let (basis, current) = decide(store, today, choice)?;
    if expenditure::latest(&tx, today)?.is_none() {
        expenditure::write(&tx, new_id(), now, &current)?;
    }
    write(&tx, new_id(), now, today, &basis)?;
    Ok(tx.commit()?)
}

/// What [`choose`] would lead to.
pub fn preview(store: &Store, today: Date, choice: Choice) -> Result<Outlook, TargetError> {
    let (basis, current) = decide(store, today, choice)?;
    let kg = trend_kg(store)?.unwrap_or(basis.kg);
    Ok(Outlook::of(&basis, current.kcal, kg))
}

/// How much more kcal, protein, carbs and fat the mean of `outlook` has than that of today, below 0
/// for less. None without a goal.
pub fn difference(
    store: &Store,
    today: Date,
    outlook: &Outlook,
) -> Result<Option<[i32; 4]>, TargetError> {
    let of = |target: Target| [target.kcal, target.protein, target.carbs, target.fat];
    let after = of(outlook.mean);
    Ok(basis(store.conn(), today)?.map(|basis| {
        let before = of(basis.mean());
        std::array::from_fn(|at| after[at] as i32 - before[at] as i32)
    }))
}

/// What the target follows from after `choice`, and the expenditure of today. A new goal or floor
/// takes that expenditure and the weight of today. Any other change keeps those of the target, so
/// that it does not accept a proposal on the way.
fn decide(store: &Store, today: Date, choice: Choice) -> Result<(Basis, Expenditure), TargetError> {
    if !choice.is_valid() {
        return Err(TargetError::OutOfRange);
    }
    let current = start(store.conn(), today)?.ok_or(TargetError::NoExpenditure)?;
    let same_target = basis(store.conn(), today)?
        .filter(|old| old.choice.goal == choice.goal && old.choice.floor == choice.floor);
    let basis = if let Some(old) = same_target {
        Basis { choice, ..old }
    } else {
        Basis {
            choice,
            expenditure: current.kcal,
            kg: trend_kg(store)?.ok_or(TargetError::NoWeight)?,
        }
    };
    Ok((basis, current))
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
    let tx = store.transaction()?;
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
    /// How much of the target is eaten, from 0 to 1.
    pub share: f64,
    /// The same of protein, carbs and fat.
    pub macro_shares: [f64; 3],
}

/// None before the first goal.
pub fn day(store: &Store, day: Date) -> Result<Option<Day>, TargetError> {
    day_with(store, day, None)
}

/// The day as if `plate` were logged to it.
pub fn day_after(store: &Store, day: Date, plate: &Totals) -> Result<Option<Day>, TargetError> {
    day_with(store, day, Some(*plate))
}

fn day_with(store: &Store, day: Date, more: Option<Totals>) -> Result<Option<Day>, TargetError> {
    let Some(basis) = basis(store.conn(), day)? else {
        return Ok(None);
    };
    let training = training::kcal(store.conn(), day)?;
    let target = basis.with_training(day.weekday(), training);
    let eaten = [log::summary(store, day)?, more];
    let sum = |value: fn(&Totals) -> f64| eaten.iter().flatten().map(value).fold(0.0, |a, b| a + b);
    let (kcal, protein) = (sum(|t| t.kcal), sum(|t| t.protein));
    let (carbs, fat) = (sum(|t| t.carbs), sum(|t| t.fat));
    Ok(Some(Day {
        target,
        left: target.kcal as i32 - kcal.round() as i32,
        share: share_of(kcal, target.kcal),
        macro_shares: [
            share_of(protein, target.protein),
            share_of(carbs, target.carbs),
            share_of(fat, target.fat),
        ],
    }))
}

fn share_of(eaten: f64, target: u32) -> f64 {
    if target == 0 {
        return if eaten > 0.0 { 1.0 } else { 0.0 };
    }
    (eaten / f64::from(target)).min(1.0)
}

/// The weight the target of `today` was decided with, in kg. None before the first goal.
pub fn target_kg(store: &Store, today: Date) -> Result<Option<f64>, TargetError> {
    Ok(basis(store.conn(), today)?.map(|basis| basis.kg))
}

/// Whether there is a goal, also for days before the first.
pub fn has_goal(store: &Store, today: Date) -> Result<bool, TargetError> {
    Ok(basis(store.conn(), today)?.is_some())
}

/// What a choice leads to.
#[derive(Debug, PartialEq)]
pub struct Outlook {
    /// The mean of the week.
    pub mean: Target,
    pub limit: Option<Limit>,
    /// The change the goal means at the weight of today, to 0.01 kg and below 0 for a loss.
    pub goal_kg: f64,
    /// Whether `weekly_kg` is another one: by a limit, or by as much as makes a new proposal.
    pub is_off_goal: bool,
    /// The change the target leads to with the expenditure of today, to 0.01 kg and below 0 for a
    /// loss.
    pub weekly_kg: f64,
    pub given_up: GivenUp,
    /// How much more the higher days get in percent, if the floor allows less than chosen.
    pub higher_limit: Option<u32>,
    /// From Monday on.
    pub week: [(Weekday, Target); 7],
}

impl Outlook {
    /// `kg` is the weight of today.
    fn of(basis: &Basis, expenditure: f64, kg: f64) -> Self {
        let (kcal, limit) = basis.kcal();
        let weekly_kg = weekly_kg(kcal, expenditure);
        let goal_kg = basis.choice.goal.weekly_kg(kg);
        let mut weekday = Weekday::Monday.cycle_forward();
        Self {
            mean: basis.mean(),
            limit,
            goal_kg: hundredths(goal_kg),
            is_off_goal: limit.is_some()
                || (goal_kg - weekly_kg).abs() * KCAL_PER_WEEKLY_KG >= f64::from(LEAST_CHANGE),
            weekly_kg: hundredths(weekly_kg),
            given_up: basis.given_up(),
            higher_limit: Some(basis.higher_percent())
                .filter(|percent| *percent < basis.choice.higher_percent),
            week: std::array::from_fn(|_| {
                let day = weekday.next().unwrap_or(Weekday::Monday);
                (day, basis.on(day))
            }),
        }
    }
}

/// The targets screen.
#[derive(Debug, PartialEq)]
pub struct Screen {
    pub choice: Choice,
    pub outlook: Outlook,
    /// The one of today.
    pub expenditure: Expenditure,
    pub chart: expenditure::Chart,
    /// Why the expenditure cannot be learned right now.
    pub hold: Option<Hold>,
    /// Whether the goal changed in the last four weeks.
    pub is_goal_new: bool,
}

/// None before the first goal.
pub fn screen(store: &Store, today: Date) -> Result<Option<Screen>, TargetError> {
    let all = all(store.conn(), today)?;
    let mut course = expenditure::course(store.conn(), today)?;
    let chart = expenditure::chart(&course, today);
    let (Some((_, basis)), Some(expenditure), Some(chart)) = (all.last(), course.pop(), chart)
    else {
        return Ok(None);
    };
    Ok(Some(Screen {
        choice: basis.choice.clone(),
        outlook: Outlook::of(
            basis,
            expenditure.kcal,
            trend_kg(store)?.unwrap_or(basis.kg),
        ),
        expenditure,
        chart,
        hold: expenditure::hold(store, today)?,
        is_goal_new: goal_since(&all)
            .is_some_and(|since| today < since.saturating_add(WATER_DAYS.days())),
    }))
}

/// Since when the latest goal holds.
fn goal_since(all: &[(Date, Basis)]) -> Option<Date> {
    let goal = all.last()?.1.choice.goal;
    let same = all.iter().rev();
    let same = same.take_while(|(_, basis)| basis.choice.goal == goal);
    same.last().map(|(day, _)| *day)
}

/// Why another target is proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    BurnsLess,
    BurnsMore,
    /// The expenditure alone would change the target the other way.
    Weight,
}

impl Reason {
    pub(crate) fn of(is_less: bool, burns_less: bool) -> Self {
        match (is_less, burns_less) {
            (true, true) => Self::BurnsLess,
            (false, false) => Self::BurnsMore,
            _ => Self::Weight,
        }
    }
}

/// Another target, from the check of this week's Monday.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub kcal: u32,
    pub limit: Option<Limit>,
    /// The target it replaces.
    pub kcal_before: u32,
    /// From that one to the new, below 0 when it is less.
    pub change: i32,
    /// Whether they are the mean of a week with higher days.
    pub is_mean: bool,
    pub reason: Reason,
}

/// None when there is nothing to answer: the check was held, is answered or changes the target
/// too little.
pub fn proposal(store: &Store, today: Date) -> Result<Option<Proposal>, TargetError> {
    Ok(proposed(store.conn(), today)?.map(|(proposal, _)| proposal))
}

/// Makes the proposed target that of `today` and later days. Does nothing without a proposal.
pub fn accept(store: &Store, id: Uuid, now: i64, today: Date) -> Result<(), TargetError> {
    let tx = store.transaction()?;
    if let Some((_, basis)) = proposed(&tx, today)? {
        write(&tx, id, now, today, &basis)?;
        question::answer(&tx, now, today, Answer::Accepted)?;
    }
    Ok(tx.commit()?)
}

/// Declines the proposal: the target stays.
pub fn keep(store: &Store, now: i64, today: Date) -> Result<(), TargetError> {
    let tx = store.transaction()?;
    tx.execute(
        "UPDATE expenditure SET is_kept = 1, updated_at = ?1
         WHERE day = ?2 AND kg IS NOT NULL AND deleted_at IS NULL",
        (now, expenditure::monday(today)),
    )?;
    question::answer(&tx, now, today, Answer::Kept)?;
    Ok(tx.commit()?)
}

pub(crate) fn proposed(
    conn: &Connection,
    today: Date,
) -> Result<Option<(Proposal, Basis)>, TargetError> {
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
    let is_mean = !old.choice.higher_days.is_empty();
    let new = Basis {
        expenditure: check.kcal,
        kg,
        ..old
    };
    let (kcal, limit) = new.kcal();
    let change = kcal as i32 - kcal_before as i32;
    let proposal = Proposal {
        kcal,
        limit,
        kcal_before,
        change,
        is_mean,
        reason: Reason::of(change < 0, check.kcal < expenditure_before),
    };
    Ok((change.unsigned_abs() >= LEAST_CHANGE).then_some((proposal, new)))
}

/// What the target of `day` follows from, None before the first.
pub(crate) fn basis(conn: &Connection, day: Date) -> Result<Option<Basis>, TargetError> {
    Ok(all(conn, day)?.pop().map(|(_, basis)| basis))
}

/// Up to `day`, oldest first, each with the day it holds from.
pub(crate) fn all(conn: &Connection, day: Date) -> Result<Vec<(Date, Basis)>, TargetError> {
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

/// Writes the target from `day` on, and what training changes on top of it. Later ones, from a clock
/// that was ahead, are dropped.
pub(crate) fn write(
    conn: &Connection,
    id: Uuid,
    now: i64,
    day: Date,
    basis: &Basis,
) -> Result<(), TargetError> {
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
    training::refresh(conn, day)
}

/// Drops the targets from `day` on.
pub(crate) fn remove(conn: &Connection, now: i64, day: Date) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE target SET updated_at = ?1, deleted_at = ?1 WHERE day >= ?2 AND deleted_at IS NULL",
        (now, day),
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

    fn kcal(f: &Fixture, n: i32) -> u32 {
        day(&f.store, date(n)).unwrap().unwrap().target.kcal
    }

    fn proposed_kcal(f: &Fixture, today: i32) -> Option<u32> {
        proposal(&f.store, date(today)).unwrap().map(|p| p.kcal)
    }

    #[test]
    fn an_accepted_proposal_holds_from_that_day() {
        let f = Fixture::checked();
        // 2400 - 0.4 * 1100 = 1960, and 2337.857 - 0.3995 * 1100 = 1898.4.
        let proposal = proposal(&f.store, date(22)).unwrap().unwrap();
        assert_eq!((proposal.kcal, proposal.kcal_before), (1900, 1960));
        assert_eq!(proposal.change, -60);
        assert_eq!(
            (proposal.reason, proposal.is_mean),
            (Reason::BurnsLess, false)
        );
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
        let f = Fixture::checked();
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
            let proposal = proposal(&f.store, date(n)).unwrap()?;
            let up = proposal.kcal > proposal.kcal_before;
            assert_eq!(proposal.reason == Reason::BurnsMore, up);
            assert!(proposal.is_mean);
            Some(proposal.kcal)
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
    fn a_lighter_body_can_outweigh_a_lower_expenditure() {
        let f = Fixture::new(3800.0);
        f.weigh(0, 90.0);
        f.choose(0, Choice::new(Goal::Lose(1.0)));
        let checked = Expenditure {
            kg: Some(80.0),
            ..set_by_hand(date(7), 3790.0, Origin::Learned)
        };
        expenditure::write(f.store.conn(), Uuid::now_v7(), 1, &checked).unwrap();
        // Three quarters of 3800, more than 3800 - 0.9 * 1100; then 3790 - 0.8 * 1100.
        let proposal = proposal(&f.store, date(7)).unwrap().unwrap();
        assert_eq!((proposal.kcal_before, proposal.kcal), (2850, 2910));
        assert_eq!(proposal.reason, Reason::Weight);
    }

    #[test]
    fn an_unanswered_proposal_ends_with_its_week() {
        let f = Fixture::checked();
        assert_eq!(proposed_kcal(&f, 27), Some(1900));
        f.catch_up(28);
        assert_eq!((proposed_kcal(&f, 28), kcal(&f, 28)), (None, 1960));
    }

    #[test]
    fn a_typed_expenditure_moves_the_target_and_ends_the_proposal() {
        let f = Fixture::checked();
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
        let f = Fixture::checked();
        let mut choice = Choice::new(Goal::Lose(0.5));
        choice.higher_days = vec![Weekday::Tuesday];
        f.choose(22, choice);
        // Tuesday and Wednesday, a week before and now: 1960 * (7 - 1.2) / 6 = 1894.7.
        let week = [15, 16, 22, 23].map(|n| kcal(&f, n));
        assert_eq!(week, [1960, 1960, 2350, 1890]);
        let left = |n| day(&f.store, date(n)).unwrap().unwrap().left;
        assert_eq!((left(15), left(22)), (-340, 2350));
        let share = |n| day(&f.store, date(n)).unwrap().unwrap().share;
        assert_eq!((share(15), share(22)), (1.0, 0.0));
        assert_eq!((share_of(50.0, 200), share_of(0.0, 0)), (0.25, 0.0));
        assert_eq!(share_of(1.0, 0), 1.0);
        assert!(has_goal(&f.store, date(0)).unwrap() && !has_goal(&f.store, date(-1)).unwrap());
    }

    #[test]
    fn a_decision_after_the_clock_was_ahead_replaces_the_later_ones() {
        let f = Fixture::checked();
        f.choose(400, Choice::new(Goal::Hold));
        f.choose(22, Choice::new(Goal::Gain(0.25)));
        assert_eq!(kcal(&f, 22), kcal(&f, 500));
    }

    #[test]
    fn a_preview_is_what_the_choice_then_leads_to() {
        let f = Fixture::checked();
        let mut same_goal = Choice::new(Goal::Lose(0.5));
        same_goal.higher_days = vec![Weekday::Sunday];
        for (choice, kcal) in [(same_goal, 1960), (Choice::new(Goal::Hold), 2340)] {
            let preview = preview(&f.store, date(21), choice.clone()).unwrap();
            assert_eq!(preview.mean.kcal, kcal);
            f.choose(21, choice);
            let screen = screen(&f.store, date(21)).unwrap().unwrap();
            assert_eq!(screen.outlook, preview);
        }
    }

    #[test]
    fn the_screen_shows_the_resulting_rate_and_a_new_goal() {
        let f = Fixture::checked();
        let at = |n| screen(&f.store, date(n)).unwrap().unwrap();
        let Screen { outlook, .. } = at(21);
        assert_eq!((outlook.mean.kcal, outlook.limit), (1960, None));
        assert_eq!(at(21).expenditure.kcal.round(), 2338.0);
        // (1960 - 2337.857) / 1100
        assert_eq!(outlook.weekly_kg, -0.34);
        // 0.5 % of 79.9 kg, 62 kcal a day away from that.
        assert_eq!((outlook.goal_kg, outlook.is_off_goal), (-0.4, true));
        assert_eq!(
            (outlook.given_up, outlook.higher_limit),
            (GivenUp::default(), None)
        );
        let today = day(&f.store, date(21)).unwrap().unwrap().target;
        assert_eq!(outlook.week[0].1, today);
        assert_eq!(at(21).hold, None);

        let mut choice = Choice::new(Goal::Lose(0.5));
        choice.fat_percent = 40;
        f.choose(23, choice.clone());
        assert!(at(27).is_goal_new && !at(28).is_goal_new);
        let outlook = at(23).outlook;
        assert_eq!((outlook.goal_kg, outlook.is_off_goal), (-0.4, true));
        choice.goal = Goal::Hold;
        f.choose(40, choice);
        let outlook = at(40).outlook;
        assert_eq!((outlook.goal_kg, outlook.is_off_goal), (0.0, false));
        assert!(at(67).is_goal_new && !at(68).is_goal_new);
    }
}
