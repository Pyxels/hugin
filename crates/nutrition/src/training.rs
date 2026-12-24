//! More calories in a week with harder training than usual, fewer in a lighter one. The learned
//! expenditure holds the usual training, so only the difference to it counts.

use std::cmp::Reverse;
use std::ops::RangeInclusive;

use hugin_store::{Store, StoreError, metric, setting};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use rusqlite::{Connection, OptionalExtension};

use crate::expenditure::monday;
use crate::plan::{self, TargetError};
use crate::target::{Basis, Target, tens};

/// Of the difference to a usual week.
const SUGGESTED_SHARE: f64 = 0.5;

/// Fewer kcal in the week suggest nothing.
const LEAST_KCAL: f64 = 350.0;

/// A smaller difference suggests nothing, in percent of the usual week.
const LEAST_PERCENT: f64 = 15.0;

/// Fewer kcal on a day go to the other days.
const LEAST_KCAL_OF_DAY: u32 = 50;

/// Whether the user wants it. Unset until the question is answered.
const FOLLOWS: &str = "calories_follow_training";

/// What the training of a week burns, beyond what the body does at rest.
struct Burn {
    /// In kcal, from Monday on.
    planned: [f64; 7],
    usual: f64,
    planned_minutes: f64,
    usual_minutes: f64,
}

impl Burn {
    /// None if the plan does not have the week, or as long as nobody knows what is usual.
    fn load(conn: &Connection, monday: Date) -> rusqlite::Result<Option<Self>> {
        let of_week = |key| metric::values(conn, key, monday, sunday(monday));
        let on_monday = |key| metric::values(conn, key, monday, monday);
        let planned = of_week(metric::PLANNED_KCAL)?.try_into();
        let (Ok(planned), Some(usual)) = (planned, on_monday(metric::USUAL_KCAL)?.pop()) else {
            return Ok(None);
        };
        Ok(Some(Self {
            planned,
            usual,
            planned_minutes: of_week(metric::PLANNED_MINUTES)?.iter().sum(),
            usual_minutes: on_monday(metric::USUAL_MINUTES)?.iter().sum(),
        }))
    }

    /// How many kcal more or fewer the week should have, 0 for too few.
    fn suggested(&self) -> f64 {
        let difference = self.planned.iter().sum::<f64>() - self.usual;
        let suggested = difference * SUGGESTED_SHARE;
        let is_clear = difference.abs() * 100.0 >= self.usual * LEAST_PERCENT;
        if is_clear && suggested.abs() >= LEAST_KCAL {
            suggested
        } else {
            0.0
        }
    }

    /// What each day gets of it, from Monday on and rounded to 10. The same on every day of the week,
    /// so that no share comes or goes only because a day has passed.
    fn shares(&self, basis: &Basis) -> [i32; 7] {
        let suggested = self.suggested();
        let ranges = days_of_week().map(|day| basis.training_range(day));
        let (weights, shares, limits) = if suggested > 0.0 {
            let above = self.planned.map(|kcal| (kcal - self.usual / 7.0).max(0.0));
            let most = ranges.map(|range| *range.end());
            (above, share_out(suggested, above, most), most)
        } else {
            let most = ranges.map(|range| -range.start());
            let same = most.map(|most| most.min(-suggested / 7.0));
            ([1.0; 7], same, most)
        };
        let shares = without_small(shares, weights, limits);
        shares.map(|kcal| tens(kcal.copysign(suggested)) as i32)
    }
}

/// Gives the shares too small for a day of their own to the other days.
fn without_small(mut shares: [f64; 7], mut weights: [f64; 7], mut limits: [f64; 7]) -> [f64; 7] {
    let mut small = 0.0;
    for day in 0..7 {
        if tens(shares[day]) < f64::from(LEAST_KCAL_OF_DAY) {
            small += std::mem::take(&mut shares[day]);
            weights[day] = 0.0;
        }
        limits[day] -= shares[day];
    }
    let added = share_out(small, weights, limits);
    std::array::from_fn(|day| shares[day] + added[day])
}

/// Shares `kcal` in proportion to the `weights`. What is over the limit of a day goes to the
/// others, else it is left out.
fn share_out(kcal: f64, weights: [f64; 7], limits: [f64; 7]) -> [f64; 7] {
    let mut shares = [0.0; 7];
    let mut left = kcal;
    let mut open: Vec<usize> = (0..7).filter(|day| weights[*day] > 0.0).collect();
    while !open.is_empty() {
        let sum: f64 = open.iter().map(|day| weights[*day]).sum();
        for day in &open {
            shares[*day] = left * weights[*day] / sum;
        }
        let (full, rest): (Vec<_>, Vec<_>) = open
            .into_iter()
            .partition(|day| shares[*day] > limits[*day]);
        if full.is_empty() {
            break;
        }
        for day in full {
            shares[day] = limits[day];
            left -= shares[day];
        }
        open = rest;
    }
    shares
}

fn sunday(monday: Date) -> Date {
    monday.saturating_add(6.days())
}

fn days_of_week() -> [Weekday; 7] {
    std::array::from_fn(|offset| Weekday::Monday.wrapping_add(offset as i8))
}

/// What the training would change in the rest of this week.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// Of all sports, in the whole week.
    pub planned_minutes: u32,
    pub usual_minutes: u32,
    /// The sum of the days, below 0 for fewer.
    pub kcal: i32,
    /// Those that change, from today on. The largest change first.
    pub days: Vec<(Date, i32)>,
}

/// With what the question whether calories should follow training is asked: only until it is
/// answered, in a week that has something to suggest. None without a goal.
pub fn suggestion(store: &Store, today: Date) -> Result<Option<Suggestion>, TargetError> {
    let conn = store.conn();
    if follows(store)?.is_some() {
        return Ok(None);
    }
    let Some(burn) = Burn::load(conn, monday(today))?.filter(|burn| burn.suggested() != 0.0) else {
        return Ok(None);
    };
    let mut days = worked_out(conn, today)?;
    days.retain(|(_, kcal)| *kcal != 0);
    days.sort_by_key(|(_, kcal)| Reverse(kcal.abs()));
    Ok((!days.is_empty()).then(|| Suggestion {
        planned_minutes: burn.planned_minutes.round() as u32,
        usual_minutes: burn.usual_minutes.round() as u32,
        kcal: days.iter().map(|(_, kcal)| kcal).sum(),
        days,
    }))
}

/// What the training of this week changes on `today` and the days to come, 0 for nothing.
fn worked_out(conn: &Connection, today: Date) -> Result<Vec<(Date, i32)>, TargetError> {
    let start = monday(today);
    let burn = Burn::load(conn, start)?;
    let shares = plan::basis(conn, today)?
        .zip(burn)
        .map_or([0; 7], |(basis, burn)| burn.shares(&basis));
    let days = (0..7).map(|offset| start.saturating_add(offset.days()));
    Ok(days.zip(shares).filter(|(day, _)| *day >= today).collect())
}

/// None as long as nobody said.
pub fn follows(store: &Store) -> Result<Option<bool>, TargetError> {
    Ok(read(store.conn())?)
}

fn read(conn: &Connection) -> Result<Option<bool>, StoreError> {
    setting::read(conn, FOLLOWS, |follows| follows.parse().ok())
}

/// Changes the targets from `today` on, past days keep theirs. Nothing is asked any more.
pub fn set_follows(store: &Store, follows: bool, today: Date) -> Result<(), TargetError> {
    let tx = store.transaction()?;
    setting::write(&tx, FOLLOWS, &follows.to_string())?;
    refresh(&tx, today)?;
    Ok(tx.commit()?)
}

/// Works out this week anew. Called before the targets are read, once the plan of this week
/// is worked out and published.
pub fn follow(store: &Store, today: Date) -> Result<(), TargetError> {
    let tx = store.transaction()?;
    let days = outdated(&tx, today)?;
    // It can fail on a full phone. The targets then stay as they were.
    let _ = write(&tx, &days).and_then(|()| tx.commit());
    Ok(())
}

/// Like [`follow`], as a part of another change.
pub(crate) fn refresh(conn: &Connection, today: Date) -> Result<(), TargetError> {
    Ok(write(conn, &outdated(conn, today)?)?)
}

/// The days from `today` on that change. Without a yes they have nothing for training.
fn outdated(conn: &Connection, today: Date) -> Result<Vec<(Date, i32)>, TargetError> {
    let follows = read(conn)?.unwrap_or(false);
    let mut days = Vec::new();
    for (day, kcal) in worked_out(conn, today)? {
        let kcal = if follows { kcal } else { 0 };
        if self::kcal(conn, day)? != kcal {
            days.push((day, kcal));
        }
    }
    Ok(days)
}

fn write(conn: &Connection, days: &[(Date, i32)]) -> rusqlite::Result<()> {
    for (day, kcal) in days {
        if *kcal == 0 {
            conn.execute("DELETE FROM training_day WHERE day = ?1", [day])?;
        } else {
            conn.execute(
                "INSERT OR REPLACE INTO training_day (day, kcal) VALUES (?1, ?2)",
                (day, kcal),
            )?;
        }
    }
    Ok(())
}

/// How many kcal more or fewer `day` has for training.
pub(crate) fn kcal(conn: &Connection, day: Date) -> rusqlite::Result<i32> {
    let sql = "SELECT kcal FROM training_day WHERE day = ?1";
    let kcal = conn.query_row(sql, [day], |row| row.get(0)).optional()?;
    Ok(kcal.unwrap_or(0))
}

/// The days with calories for training, below 0 for fewer.
pub fn days(store: &Store, range: RangeInclusive<Date>) -> Result<Vec<(Date, i32)>, TargetError> {
    let sql = "SELECT day, kcal FROM training_day WHERE day BETWEEN ?1 AND ?2 ORDER BY day";
    let mut stmt = store.conn().prepare(sql)?;
    let days = stmt.query_map((range.start(), range.end()), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(days.collect::<Result<_, _>>()?)
}

/// This week with the calories for its training.
#[derive(Debug, Clone, PartialEq)]
pub struct Week {
    pub monday: Date,
    /// The sum of what the days have for training, also the past ones. Below 0 for fewer.
    pub kcal: i32,
    /// From Monday on.
    pub days: [Bar; 7],
}

/// A day of the week. Its shares are of the highest bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub day: Weekday,
    /// As it holds on that day, or before the first goal that of today, without training.
    pub target: Target,
    /// What it has with and without training alike.
    pub share: f64,
    /// What training adds on top, or takes away there.
    pub training_share: f64,
}

/// None if no day of this week has calories for training, and without a goal.
pub fn week(store: &Store, today: Date) -> Result<Option<Week>, TargetError> {
    let conn = store.conn();
    let start = monday(today);
    let all = plan::all(conn, today)?;
    let Some((_, latest)) = all.last() else {
        return Ok(None);
    };
    let mut trainings = [0; 7];
    for (offset, training) in (0_i32..).zip(&mut trainings) {
        *training = kcal(conn, start.saturating_add(offset.days()))?;
    }
    if trainings == [0; 7] {
        return Ok(None);
    }
    let targets = days_of_week().map(|weekday| {
        let offset = weekday.to_monday_zero_offset();
        let day = start.saturating_add(offset.days());
        let holding = all.iter().rev().find(|(from, _)| *from <= day);
        let basis = holding.map_or(latest, |(_, basis)| basis);
        (
            weekday,
            basis.with_training(weekday, trainings[offset as usize]),
        )
    });
    let height = |target: &Target| target.kcal.max(without_training(target));
    let highest = targets.iter().map(|(_, target)| height(target)).max();
    // No target is 0.
    let share = |kcal: u32| f64::from(kcal) / f64::from(highest.unwrap_or(1));
    Ok(Some(Week {
        monday: start,
        kcal: trainings.iter().sum(),
        days: targets.map(|(day, target)| Bar {
            day,
            target,
            share: share(target.kcal.min(without_training(&target))),
            training_share: share(target.training.unsigned_abs()),
        }),
    }))
}

fn without_training(target: &Target) -> u32 {
    target.kcal.saturating_add_signed(-target.training)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::fixture::{Fixture, day as date};
    use crate::target::{Choice, Goal};

    /// 5300 kcal, of which Saturday has the most. A usual week has 3500 or 500 a day.
    const HARD: [f64; 7] = [0.0, 800.0, 1100.0, 500.0, 0.0, 2900.0, 0.0];
    /// 2100 kcal.
    const LIGHT: [f64; 7] = [0.0, 700.0, 0.0, 700.0, 0.0, 700.0, 0.0];
    const USUAL: f64 = 3500.0;

    fn holding(kcal: f64) -> Fixture {
        let f = Fixture::new(kcal);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Hold));
        f
    }

    /// As `training` does, for the week that begins with day `monday`. An hour burns 500 kcal.
    fn plan_week(f: &Fixture, monday: i32, planned: [f64; 7], usual: f64) {
        let publish = |n, key, value| {
            metric::publish(f.store.conn(), date(n), key, Some(value)).unwrap();
        };
        for (n, kcal) in (monday..).zip(planned) {
            publish(n, metric::PLANNED_KCAL, kcal);
            publish(n, metric::PLANNED_MINUTES, kcal / 500.0 * 60.0);
        }
        publish(monday, metric::USUAL_KCAL, usual);
        publish(monday, metric::USUAL_MINUTES, usual / 500.0 * 60.0);
    }

    fn suggested(f: &Fixture, today: i32) -> Option<Suggestion> {
        suggestion(&f.store, date(today)).unwrap()
    }

    fn accept(f: &Fixture, today: i32) {
        set_follows(&f.store, true, date(today)).unwrap();
    }

    fn decline(f: &Fixture, today: i32) {
        set_follows(&f.store, false, date(today)).unwrap();
    }

    fn follow(f: &Fixture, today: i32) {
        super::follow(&f.store, date(today)).unwrap();
    }

    /// The targets of the week that begins with day `monday`.
    fn targets(f: &Fixture, monday: i32) -> [u32; 7] {
        std::array::from_fn(|offset| {
            let day = date(monday + offset as i32);
            plan::day(&f.store, day).unwrap().unwrap().target.kcal
        })
    }

    /// 5300 - 3500 = 1800 kcal more, of which half are 900. Tuesday is 300 above a day of the usual
    /// week, Wednesday 600 and Saturday 2400: 900 * 300 / 3300 = 81.8, 163.6 and 654.5.
    #[test]
    fn a_hard_week_worked_out_by_hand() {
        let f = holding(2000.0);
        plan_week(&f, 0, HARD, USUAL);
        let hard = Suggestion {
            planned_minutes: 636,
            usual_minutes: 420,
            kcal: 890,
            days: vec![(date(5), 650), (date(2), 160), (date(1), 80)],
        };
        assert_eq!(suggested(&f, 0), Some(hard));
        assert_eq!(targets(&f, 0), [2000; 7]);
        accept(&f, 0);
        assert_eq!(targets(&f, 0), [2000, 2080, 2160, 2000, 2000, 2650, 2000]);
        assert_eq!((suggested(&f, 0), targets(&f, 7)), (None, [2000; 7]));
        let saturday = plan::day(&f.store, date(5)).unwrap().unwrap().target;
        // Protein and fat are those of 2000 kcal, and 650 / 4 = 162.5 g go to the carbs.
        let macros = [saturday.protein, saturday.carbs, saturday.fat];
        assert_eq!((macros, saturday.training), ([144, 368, 67], 650));
    }

    /// 2100 - 3500 = 1400 kcal less, of which half are 700 or 100 a day.
    #[test]
    fn a_light_week_worked_out_by_hand() {
        let f = holding(2000.0);
        plan_week(&f, 0, LIGHT, USUAL);
        let light = suggested(&f, 0).unwrap();
        assert_eq!((light.kcal, light.days.len()), (-700, 7));
        assert_eq!(light.days[0], (date(0), -100));
        accept(&f, 0);
        assert_eq!(targets(&f, 0), [1900; 7]);

        // 2000 - 440 = 1560, and no day goes below 1500.
        f.choose(0, Choice::new(Goal::Lose(0.5)));
        assert_eq!(targets(&f, 0), [1500; 7]);
        // At the floor there is nothing to give.
        f.choose(0, Choice::new(Goal::Lose(1.0)));
        assert_eq!(targets(&f, 0), [1500; 7]);
        assert_eq!(week(&f.store, date(0)).unwrap(), None);
        let f = holding(1500.0);
        plan_week(&f, 0, LIGHT, USUAL);
        assert_eq!(suggested(&f, 0), None);
    }

    #[test]
    fn small_differences_suggest_nothing() {
        let is_suggested = |planned: f64, usual| {
            let f = holding(2000.0);
            plan_week(&f, 0, [0.0, 0.0, planned, 0.0, 0.0, 0.0, 0.0], usual);
            suggested(&f, 0).is_some()
        };
        // Half of 700 are 350.
        assert!(is_suggested(2700.0, 2000.0) && !is_suggested(2699.0, 2000.0));
        assert!(is_suggested(1300.0, 2000.0) && !is_suggested(1301.0, 2000.0));
        // 15 % of 8000 are 1200.
        assert!(is_suggested(9200.0, 8000.0) && !is_suggested(9199.0, 8000.0));
        assert!(is_suggested(6800.0, 8000.0) && !is_suggested(6801.0, 8000.0));
        // After weeks without any training all of it is more.
        assert!(is_suggested(700.0, 0.0) && !is_suggested(0.0, 0.0));
    }

    #[test]
    fn a_day_gets_half_more_at_most_and_the_others_the_rest() {
        let accepted = |planned| {
            let f = holding(2000.0);
            plan_week(&f, 0, planned, USUAL);
            accept(&f, 0);
            targets(&f, 0).map(|kcal| kcal - 2000)
        };
        // 8400 - 3500 = 4900, half are 2450. Saturday would get 2450 * 5500 / 6400 = 2105, and the
        // 1450 it leaves go to the others: 1450 * 300 / 900 = 483 and 967.
        let long = [0.0, 800.0, 1100.0, 500.0, 0.0, 6000.0, 0.0];
        assert_eq!(accepted(long), [0, 480, 970, 0, 0, 1000, 0]);
        // Of 3750 only 2000 fit.
        let two = [0.0, 0.0, 5000.0, 0.0, 0.0, 6000.0, 0.0];
        assert_eq!(accepted(two), [0, 0, 1000, 0, 0, 1000, 0]);
        // 700 to 1800 kcal: Saturday is full only once it has what Wednesday leaves.
        let shares = share_out(1800.0, [0.0, 1.0, 5.0, 0.0, 0.0, 3.0, 0.0], [700.0; 7]);
        assert_eq!(shares, [0.0, 400.0, 700.0, 0.0, 0.0, 700.0, 0.0]);
    }

    #[test]
    fn a_share_under_50_goes_to_the_other_days() {
        let f = holding(2000.0);
        // 4600 - 3500, half are 550. Tuesday is 100 of 3100 above and would get 17.7. Wednesday gets
        // 550 * 600 / 3000 = 110 instead of 106.5, and Saturday 440.
        let hard = [0.0, 600.0, 1100.0, 0.0, 0.0, 2900.0, 0.0];
        plan_week(&f, 0, hard, USUAL);
        let shown = suggested(&f, 0).unwrap();
        assert_eq!(
            (shown.kcal, shown.days),
            (550, vec![(date(5), 440), (date(2), 110)])
        );
        accept(&f, 0);
        let accepted = [2000, 2000, 2110, 2000, 2000, 2440, 2000];
        assert_eq!(targets(&f, 0), accepted);
        // The days that pass change nothing.
        for today in 1..7 {
            follow(&f, today);
            assert_eq!(targets(&f, 0), accepted);
        }

        // 2000 - 3500, half are 750 less or 107 a day. The low days have 1700 * 4.5 / 5 = 1530 and
        // could give 30, so the higher ones give 107 + 5 * 30 / 2 = 182.
        let f = holding(1700.0);
        let mut choice = Choice::new(Goal::Hold);
        choice.higher_days = vec![Weekday::Saturday, Weekday::Sunday];
        choice.higher_percent = 25;
        f.choose(0, choice);
        let normal = targets(&f, 0);
        assert_eq!(normal[4], 1530);
        plan_week(&f, 0, [2000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], USUAL);
        assert_eq!(suggested(&f, 0).unwrap().kcal, -360);
        accept(&f, 0);
        assert_eq!(targets(&f, 0)[..5], normal[..5]);
        assert_eq!(targets(&f, 0)[5..], [normal[5] - 180, normal[6] - 180]);

        // Without the higher ones no day can take it.
        let f = holding(1530.0);
        plan_week(&f, 0, LIGHT, USUAL);
        assert_eq!(suggested(&f, 0), None);
    }

    #[test]
    fn it_comes_on_top_of_higher_days() {
        let f = holding(2000.0);
        let mut choice = Choice::new(Goal::Hold);
        choice.higher_days = vec![Weekday::Saturday, Weekday::Sunday];
        f.choose(0, choice);
        assert_eq!(targets(&f, 0)[4..], [1840, 2400, 2400]);
        plan_week(&f, 0, HARD, USUAL);
        accept(&f, 0);
        assert_eq!(targets(&f, 0), [1840, 1920, 2000, 1840, 1840, 3050, 2400]);
    }

    #[test]
    fn an_accepted_week_follows_the_plan_and_past_days_stay() {
        let f = holding(2000.0);
        plan_week(&f, 0, HARD, USUAL);
        // It counts from Wednesday, and Tuesday's share is not made up for.
        let days = suggested(&f, 2).unwrap().days;
        assert_eq!(days, [(date(5), 650), (date(2), 160)]);
        accept(&f, 2);
        assert_eq!(targets(&f, 0), [2000, 2000, 2160, 2000, 2000, 2650, 2000]);

        // On Thursday Saturday's workout moves to Sunday.
        plan_week(&f, 0, [0.0, 800.0, 1100.0, 500.0, 0.0, 0.0, 2900.0], USUAL);
        follow(&f, 3);
        assert_eq!(targets(&f, 0), [2000, 2000, 2160, 2000, 2000, 2000, 2650]);
        // Then it is shortened: 4600 - 3500, half are 550. Sunday has 1700 of the 2600 above.
        plan_week(&f, 0, [0.0, 800.0, 1100.0, 500.0, 0.0, 0.0, 2200.0], USUAL);
        follow(&f, 3);
        assert_eq!(targets(&f, 0)[2..], [2160, 2000, 2000, 2000, 2360]);
        // Then skipped, which leaves a week lighter than usual: 2400 - 3500, half are -550 or 80 a day.
        plan_week(&f, 0, [0.0, 800.0, 1100.0, 500.0, 0.0, 0.0, 0.0], USUAL);
        follow(&f, 3);
        assert_eq!(targets(&f, 0)[2..], [2160, 1920, 1920, 1920, 1920]);
        // Nearly as usual, the normal targets return.
        plan_week(&f, 0, [0.0, 800.0, 1100.0, 500.0, 0.0, 0.0, 1000.0], USUAL);
        follow(&f, 3);
        assert_eq!(targets(&f, 0)[2..], [2160, 2000, 2000, 2000, 2000]);
        // Without a plan as well, and it comes back with one.
        let key = metric::PLANNED_KCAL;
        plan_week(&f, 0, HARD, USUAL);
        metric::publish(f.store.conn(), date(0), key, None).unwrap();
        follow(&f, 3);
        assert_eq!(targets(&f, 0)[2..], [2160, 2000, 2000, 2000, 2000]);
        plan_week(&f, 0, HARD, USUAL);
        follow(&f, 3);
        assert_eq!(targets(&f, 0)[2..], [2160, 2000, 2000, 2650, 2000]);

        // The next week follows its own plan, and nothing of this one changes any more.
        plan_week(&f, 0, LIGHT, USUAL);
        plan_week(&f, 7, HARD, USUAL);
        follow(&f, 7);
        assert_eq!(targets(&f, 0)[2..], [2160, 2000, 2000, 2650, 2000]);
        assert_eq!(targets(&f, 7), [2000, 2080, 2160, 2000, 2000, 2650, 2000]);
    }

    #[test]
    fn it_asks_once_and_a_no_takes_everything_back_from_today_on() {
        let f = holding(2000.0);
        plan_week(&f, 0, HARD, USUAL);
        assert_eq!(week(&f.store, date(0)).unwrap(), None);
        accept(&f, 0);
        let shown = week(&f.store, date(2)).unwrap().unwrap();
        assert_eq!(
            (shown.kcal, shown.days.map(|bar| bar.target.kcal)),
            (890, targets(&f, 0))
        );
        decline(&f, 2);
        follow(&f, 2);
        assert_eq!(targets(&f, 0), [2000, 2080, 2000, 2000, 2000, 2000, 2000]);
        // Never again, and the switch changes that.
        plan_week(&f, 7, LIGHT, USUAL);
        follow(&f, 7);
        assert_eq!((suggested(&f, 7), targets(&f, 7)), (None, [2000; 7]));
        accept(&f, 8);
        assert_eq!(targets(&f, 7)[..2], [2000, 1900]);
        assert_eq!(suggested(&f, 8), None);
    }

    #[test]
    fn the_bars_show_what_training_adds_or_takes() {
        let bars = |planned| {
            let f = holding(2000.0);
            plan_week(&f, 0, planned, USUAL);
            accept(&f, 0);
            let days = week(&f.store, date(0)).unwrap().unwrap().days;
            days.map(|bar| [bar.share, bar.training_share].map(|share| (share * 100.0).round()))
        };
        // Of 2650 kcal, 2000 are 75 % and 650 are 25 %.
        let hard = bars(HARD);
        assert_eq!((hard[0], hard[5]), ([75.0, 0.0], [75.0, 25.0]));
        // Of 2000, 1900 are 95 %.
        assert_eq!(bars(LIGHT), [[95.0, 5.0]; 7]);
    }

    #[test]
    fn it_works_beside_a_proposal_a_new_goal_and_a_typed_expenditure() {
        let f = Fixture::checked();
        plan_week(&f, 21, HARD, USUAL);
        let is_proposed = || plan::proposal(&f.store, date(21)).unwrap().is_some();
        let saturday = || targets(&f, 21)[5];
        assert!(is_proposed() && suggested(&f, 21).is_some());
        accept(&f, 21);
        assert!(is_proposed());
        assert_eq!(saturday(), 1960 + 650);
        plan::accept(&f.store, Uuid::now_v7(), 1, date(21)).unwrap();
        assert_eq!((is_proposed(), saturday()), (false, 1900 + 650));
        // The learned expenditure stays.
        assert_eq!(f.expenditure(27).round(), 2338.0);

        // 2338 + 0.2 * 1100, then 3000 + 220.
        f.choose(22, Choice::new(Goal::Gain(0.25)));
        assert_eq!(saturday(), 2560 + 650);
        plan::set_expenditure(&f.store, Uuid::now_v7, 1, date(23), 3000.0).unwrap();
        assert_eq!(saturday(), 3220 + 650);
        assert_eq!(targets(&f, 21)[..3], [1900, 2560 + 80, 3220 + 160]);
        // The limits are those of the new target: 1500 * 1.5.
        let set = |kcal| plan::set_expenditure(&f.store, Uuid::now_v7, 1, date(24), kcal);
        f.choose(24, Choice::new(Goal::Hold));
        set(1000.0).unwrap();
        plan_week(&f, 21, [0.0, 0.0, 0.0, 0.0, 0.0, 9000.0, 0.0], USUAL);
        follow(&f, 24);
        assert_eq!(saturday(), 1500 + 750);
    }

    #[test]
    fn nothing_is_suggested_without_a_goal_or_what_is_usual() {
        let f = Fixture::new(2000.0);
        f.weigh(0, 80.0);
        plan_week(&f, 0, HARD, USUAL);
        assert_eq!(suggested(&f, 0), None);
        assert_eq!(week(&f.store, date(0)).unwrap(), None);
        f.choose(2, Choice::new(Goal::Hold));
        assert_eq!(suggested(&f, 2).unwrap().days.len(), 2);
        accept(&f, 2);
        // Monday had no target yet.
        let days = week(&f.store, date(2)).unwrap().unwrap().days;
        assert_eq!((days[0].target.kcal, days[2].target.kcal), (2000, 2160));
        assert_eq!(plan::day(&f.store, date(0)).unwrap(), None);

        let f = holding(2000.0);
        plan_week(&f, 0, HARD, USUAL);
        metric::publish(f.store.conn(), date(0), metric::USUAL_KCAL, None).unwrap();
        assert_eq!(suggested(&f, 0), None);
    }

    #[test]
    fn who_accepted_the_last_suggestion_has_said_yes() {
        let steps = crate::MIGRATIONS.steps;
        let dropped = |sql: &&str| sql.contains("DROP TABLE training_week");
        let steps = &steps[..steps.iter().position(dropped).unwrap()];
        let old = || hugin_store::Migrations {
            module: crate::MIGRATIONS.module,
            steps,
        };
        for (answers, expected) in [
            (
                "('1', '2026-12-14', 'declined', 0), ('2', '2026-12-21', 'less', 0)",
                Some(true),
            ),
            (
                "('1', '2026-12-14', 'more', 0), ('2', '2026-12-21', 'declined', 0)",
                None,
            ),
        ] {
            let path = std::env::temp_dir().join(format!("hugin-follow-{}", Uuid::now_v7()));
            let store = Store::open(&path, &[setting::MIGRATIONS, old()]).unwrap();
            let sql = "INSERT INTO training_week (id, monday, answer, updated_at) VALUES ";
            store
                .conn()
                .execute_batch(&format!("{sql}{answers}"))
                .unwrap();
            drop(store);
            let store = Store::open(&path, &[setting::MIGRATIONS, crate::MIGRATIONS]).unwrap();
            std::fs::remove_file(&path).unwrap();
            assert_eq!(follows(&store).unwrap(), expected);
        }
    }
}
