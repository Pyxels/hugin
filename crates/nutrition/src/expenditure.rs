//! The expenditure: how many kcal a day the user burns, learned from the food log and the weight.

use std::ops::RangeInclusive;

use hugin_store::{Store, metric};
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::days::{self, Counted};
use crate::plan::TargetError;
use crate::question;
use crate::weight::{self, Entry, Trend, days_between};

/// An expenditure that is believed, in kcal.
pub const KCAL: RangeInclusive<f64> = 1000.0..=6000.0;

const KCAL_PER_KG: f64 = 7700.0;

const WINDOW_DAYS: i32 = 28;

/// How far one check moves the expenditure, in kcal.
const MOST_MOVED: f64 = 150.0;

/// How old the last weight can be, in days.
const FRESH_WEIGHT_DAYS: i32 = 7;

/// The days of Garmin a start needs, of the last 28.
const LEAST_GARMIN_DAYS: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The average of Garmin's total calories.
    Garmin,
    Typed,
    /// From a weekly check.
    Learned,
}

impl Origin {
    const ALL: [Self; 3] = [Self::Garmin, Self::Typed, Self::Learned];

    fn name(self) -> &'static str {
        match self {
            Self::Garmin => "garmin",
            Self::Typed => "typed",
            Self::Learned => "learned",
        }
    }
}

impl ToSql for Origin {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        self.name().to_sql(a)
    }
}

impl FromSql for Origin {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let stored = value.as_str()?;
        let origin = Self::ALL.into_iter().find(|origin| origin.name() == stored);
        origin.ok_or(FromSqlError::InvalidType)
    }
}

/// The expenditure from `day` on.
#[derive(Debug, Clone, PartialEq)]
pub struct Expenditure {
    pub day: Date,
    pub kcal: f64,
    pub origin: Origin,
    /// The trend weight at a check, for the target it proposes.
    pub(crate) kg: Option<f64>,
    /// Whether the proposal of this check was declined.
    pub(crate) is_kept: bool,
}

/// Why the expenditure cannot be learned from the days so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// None at all.
    NeverWeighed,
    /// None in the last 7 days.
    NoWeight,
    /// Too few of the days count.
    FewDays { counted: u32, needed: u32 },
    /// The food log and the weights do not go back far enough: `days` is the span from where both
    /// have begun to the last weigh-in, whatever is logged in it.
    ShortWindow { days: u32, needed: u32 },
    /// Too few of the last 7 days count.
    FewRecentDays { counted: u32, needed: u32 },
}

/// What the expenditure is learned from.
#[derive(Debug, PartialEq)]
struct Evidence {
    /// The days before the last weigh-in, in which the trend moved by `trend_change` kg.
    days: u32,
    trend_change: f64,
    /// The trend at the last weigh-in.
    kg: f64,
    counted: Vec<Date>,
}

/// What is known on `day` from these weights and the food of the days before it.
fn evidence(food: &Counted, weights: &[Entry], day: Date) -> Result<Evidence, Hold> {
    let (Some(first), Some(last)) = (weights.first(), weights.last()) else {
        return Err(Hold::NeverWeighed);
    };
    if days_between(last.day, day) > FRESH_WEIGHT_DAYS {
        return Err(Hold::NoWeight);
    }
    let start = last.day.saturating_sub(WINDOW_DAYS.days()).max(first.day);
    let start = food.first_logged.map_or(last.day, |food| food.max(start));
    let days = days_between(start, last.day).max(0) as u32;
    let counted = food.between(start, last.day);
    let recent = food.between(day.saturating_sub(7.days()), day).len() as u32;
    match counted.len() as u32 {
        _ if days < 14 => Err(Hold::ShortWindow { days, needed: 14 }),
        counted @ ..10 => Err(Hold::FewDays {
            counted,
            needed: 10,
        }),
        _ if recent < 4 => Err(Hold::FewRecentDays {
            counted: recent,
            needed: 4,
        }),
        _ => {
            // There is at least one weight.
            let trend = Trend::of(weights).ok_or(Hold::NeverWeighed)?;
            Ok(Evidence {
                days,
                trend_change: trend.change_since(start),
                kg: trend.current(),
                counted,
            })
        }
    }
}

/// The expenditure after a check, from the one before and the mean kcal of the counted days.
fn learned(before: f64, mean: f64, evidence: &Evidence) -> f64 {
    let raw = mean - KCAL_PER_KG * evidence.trend_change / f64::from(evidence.days);
    let trust = evidence.counted.len() as f64 / f64::from(WINDOW_DAYS);
    let moved = (trust * (raw - before)).clamp(-MOST_MOVED, MOST_MOVED);
    (before + moved).clamp(*KCAL.start(), *KCAL.end())
}

/// What a check was made with, for the question it asks.
pub(crate) struct Check {
    pub eaten: f64,
    pub trend_change: f64,
    pub days: u32,
    pub counted: u32,
}

/// The check of `monday` again. None if it does not lead to `kcal` any more, as after a change of
/// the days before it.
pub(crate) fn check_again(
    store: &Store,
    monday: Date,
    kcal: f64,
) -> Result<Option<Check>, TargetError> {
    let mut weights = weight::entries(store)?;
    weights.retain(|entry| entry.day < monday);
    let before = latest(store.conn(), monday.saturating_sub(1.days()))?;
    let evidence = evidence(&Counted::load(store)?, &weights, monday);
    let (Some(before), Ok(evidence)) = (before, evidence) else {
        return Ok(None);
    };
    let eaten = eaten(store, &evidence)?;
    let is_same = (learned(before.kcal, eaten, &evidence) - kcal).abs() < 0.01;
    Ok(is_same.then_some(Check {
        eaten,
        trend_change: evidence.trend_change,
        days: evidence.days,
        counted: evidence.counted.len() as u32,
    }))
}

/// The mean kcal of the counted days.
fn eaten(store: &Store, evidence: &Evidence) -> Result<f64, TargetError> {
    let mut sum = 0.0;
    for day in &evidence.counted {
        sum += days::kcal(store, *day)?;
    }
    Ok(sum / evidence.counted.len() as f64)
}

/// Why a check on `today` would hold the expenditure, None if it would not.
pub(crate) fn hold(store: &Store, today: Date) -> Result<Option<Hold>, TargetError> {
    let mut weights = weight::entries(store)?;
    weights.retain(|entry| entry.day <= today);
    Ok(evidence(&Counted::load(store)?, &weights, today).err())
}

/// Checks the expenditure for every Monday since it last changed, in order and each with what is
/// known of the days before it. Called when the app opens and when a new day begins, before
/// anything else. A Monday that changed it is never checked again.
pub fn catch_up(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
) -> Result<(), TargetError> {
    let tx = store.conn().unchecked_transaction()?;
    let weights = weight::entries(store)?;
    let (Some(last), Some(weighed)) = (latest(&tx, today)?, weights.last()) else {
        return Ok(());
    };
    // Every later check would be held.
    let end = today.min(weighed.day.saturating_add(FRESH_WEIGHT_DAYS.days()));
    let food = Counted::load(store)?;
    let mut kcal = last.kcal;
    let mut day = monday(last.day).saturating_add(7.days());
    while day <= end {
        // Not that of the Monday itself: the result would depend on when the app was opened.
        let known = &weights[..weights.partition_point(|entry| entry.day < day)];
        if let Ok(evidence) = evidence(&food, known, day) {
            kcal = learned(kcal, eaten(store, &evidence)?, &evidence);
            let checked = Expenditure {
                day,
                kcal,
                origin: Origin::Learned,
                kg: Some(evidence.kg),
                is_kept: false,
            };
            write(&tx, new_id(), now, &checked)?;
        }
        day = day.saturating_add(7.days());
    }
    question::store_open(store, new_id(), now, today)?;
    Ok(tx.commit()?)
}

/// The Monday of the week of `day`.
pub(crate) fn monday(day: Date) -> Date {
    day.saturating_sub(day.weekday().to_monday_zero_offset().days())
}

/// The average of Garmin's total calories over the 28 days before `today`, None if there are too
/// few of them or it is not believed. A day the watch has not finished uploading does not count.
pub(crate) fn from_garmin(conn: &Connection, today: Date) -> Result<Option<f64>, TargetError> {
    let Some(complete) = metric::complete(conn, metric::TOTAL_KCAL)? else {
        return Ok(None);
    };
    let from = today.saturating_sub(WINDOW_DAYS.days());
    let to = today.min(complete.end).saturating_sub(1.days());
    let days = metric::values(conn, metric::TOTAL_KCAL, from, to)?;
    if days.len() < LEAST_GARMIN_DAYS {
        return Ok(None);
    }
    let mean = days.iter().sum::<f64>() / days.len() as f64;
    Ok(Some(mean).filter(|mean| KCAL.contains(mean)))
}

/// The one that holds on `day`, None before the first.
pub(crate) fn latest(conn: &Connection, day: Date) -> Result<Option<Expenditure>, TargetError> {
    let sql = "SELECT * FROM expenditure WHERE deleted_at IS NULL AND day <= ?1
         ORDER BY day DESC LIMIT 1";
    Ok(conn.query_row(sql, [day], read).optional()?)
}

/// Its course up to `today`, oldest first.
pub(crate) fn course(conn: &Connection, today: Date) -> Result<Vec<Expenditure>, TargetError> {
    let sql = "SELECT * FROM expenditure WHERE deleted_at IS NULL AND day <= ?1 ORDER BY day";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([today], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The course as one value per day, for a chart.
#[derive(Debug, PartialEq)]
pub struct Chart {
    pub start: Date,
    pub values: Vec<f64>,
    /// The hundreds its scale runs between.
    pub low: f64,
    pub high: f64,
}

/// `course` is what [`course`] returned for `today`.
pub(crate) fn chart(course: &[Expenditure], today: Date) -> Option<Chart> {
    let start = course.first()?.day;
    let ends = course.iter().skip(1).map(|next| next.day);
    let ends = ends.chain([today.saturating_add(1.days())]);
    let held = course.iter().zip(ends);
    let values = held.flat_map(|(from, end)| {
        std::iter::repeat_n(from.kcal, days_between(from.day, end).max(0) as usize)
    });
    let kcal = || course.iter().map(|e| e.kcal / 100.0);
    let mut low = kcal().fold(f64::INFINITY, f64::min).floor() * 100.0;
    let mut high = kcal().fold(f64::NEG_INFINITY, f64::max).ceil() * 100.0;
    if low == high {
        low -= 100.0;
        high += 100.0;
    }
    Some(Chart {
        start,
        values: values.collect(),
        low,
        high,
    })
}

fn read(row: &Row<'_>) -> rusqlite::Result<Expenditure> {
    Ok(Expenditure {
        day: row.get("day")?,
        kcal: row.get("kcal")?,
        origin: row.get("origin")?,
        kg: row.get("kg")?,
        is_kept: row.get("is_kept")?,
    })
}

/// Drops the one of `day`, if nothing changed it since it was written `at` that time.
pub(crate) fn remove_unchanged(
    conn: &Connection,
    now: i64,
    day: Date,
    at: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE expenditure SET updated_at = ?1, deleted_at = ?1
         WHERE day = ?2 AND updated_at = ?3 AND deleted_at IS NULL",
        (now, day, at),
    )?;
    Ok(())
}

/// Writes the expenditure from its day on. Later ones, from a clock that was ahead, are dropped.
pub(crate) fn write(
    conn: &Connection,
    id: Uuid,
    now: i64,
    new: &Expenditure,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE expenditure SET updated_at = ?1, deleted_at = ?1
         WHERE day > ?2 AND deleted_at IS NULL",
        (now, new.day),
    )?;
    question::drop_after(conn, now, new.day)?;
    conn.execute(
        "INSERT INTO expenditure (id, day, kcal, origin, kg, is_kept, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (day) DO UPDATE SET
            kcal = excluded.kcal, origin = excluded.origin, kg = excluded.kg,
            is_kept = excluded.is_kept, updated_at = excluded.updated_at, deleted_at = NULL",
        (
            id.to_string(),
            new.day,
            new.kcal,
            new.origin,
            new.kg,
            new.is_kept,
            now,
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days::Mark;
    use crate::fixture::{Fixture, day};
    use crate::plan::{self, Setup};
    use crate::target::{Choice, Goal};

    fn close(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() < 0.001
    }

    #[test]
    fn a_check_by_hand() {
        let f = Fixture::new(2400.0);
        // 80 kg on days 6 to 19, 79 kg on day 20: the trend moves 0.1 * (79 - 80) = -0.1 kg.
        f.weigh_daily(6..20, 80.0);
        f.weigh(20, 79.0);
        // 12 of the 14 days before it count, with a mean of 2200 kcal.
        f.eat_daily(6..12, 2100.0);
        f.eat_daily(14..20, 2300.0);
        // The day of the last weight is not part of it.
        f.eat(20, 9000.0);

        let weights = weight::entries(&f.store).unwrap();
        let evidence = evidence(&Counted::load(&f.store).unwrap(), &weights, day(21)).unwrap();
        assert_eq!((evidence.days, evidence.counted.len()), (14, 12));
        assert!(close(evidence.trend_change, -0.1));
        assert!(close(evidence.kg, 79.9));

        // raw = 2200 - 7700 * -0.1 / 14 = 2200 + 55 = 2255
        // new E = 2400 + 12 / 28 * (2255 - 2400) = 2400 - 62.143 = 2337.857
        assert!(close(learned(2400.0, 2200.0, &evidence), 2337.857));
        // Nor is what is weighed on the Monday.
        f.weigh(21, 90.0);
        f.catch_up(21);
        assert!(close(f.expenditure(21), 2337.857));
        assert_eq!(f.expenditure(20), 2400.0);
    }

    #[test]
    fn a_check_moves_by_150_at_most_and_stays_believable() {
        let evidence = |trend_change, counted| Evidence {
            days: 28,
            trend_change,
            kg: 80.0,
            counted: vec![day(0); counted],
        };
        // raw = 2000 + 7700 * 4 / 28 = 3100; half of it counts: 2400 + 350.
        assert_eq!(learned(2400.0, 2000.0, &evidence(-4.0, 14)), 2550.0);
        assert_eq!(learned(2400.0, 2000.0, &evidence(4.0, 14)), 2250.0);
        assert_eq!(learned(1050.0, 0.0, &evidence(0.0, 28)), 1000.0);
        assert_eq!(learned(5900.0, 9000.0, &evidence(0.0, 28)), 6000.0);
    }

    /// What holds a check on day 28, with a good log until then but for the changes.
    fn held(change: impl Fn(&Fixture)) -> Option<Hold> {
        let f = Fixture::new(2400.0);
        change(&f);
        let hold = hold(&f.store, day(28)).unwrap();
        f.catch_up(28);
        let is_checked = latest(f.store.conn(), day(28)).unwrap().unwrap().day == day(28);
        assert_eq!(is_checked, hold.is_none());
        hold
    }

    #[test]
    fn a_check_is_held_without_enough_days_or_weights() {
        let food = |f: &Fixture, days| f.eat_daily(days, 2000.0);
        let weights = |f: &Fixture, days| f.weigh_daily(days, 80.0);
        assert_eq!(held(|f| food(f, 0..28)), Some(Hold::NeverWeighed));

        // The last weight is 8 days old, then 7.
        let weighed_until = |end| {
            held(move |f| {
                food(f, 0..28);
                weights(f, 0..end);
            })
        };
        assert_eq!(weighed_until(21), Some(Hold::NoWeight));
        assert_eq!(weighed_until(22), None);

        // 13 days between the first and the last weight, then 14.
        let weighed_from = |start| {
            held(move |f| {
                food(f, 0..28);
                weights(f, start..28);
            })
        };
        let short = Hold::ShortWindow {
            days: 13,
            needed: 14,
        };
        assert_eq!(weighed_from(14), Some(short));
        assert_eq!(weighed_from(13), None);
        // Weighed once on day 21: the weights are what is missing, not logged days.
        let weighed_once = held(|f| {
            food(f, 20..28);
            weights(f, 21..22);
        });
        let none = Hold::ShortWindow {
            days: 0,
            needed: 14,
        };
        assert_eq!(weighed_once, Some(none));
        // The food log can be the shorter one.
        let new_log = held(|f| {
            food(f, 14..28);
            weights(f, 0..28);
        });
        assert_eq!(new_log, Some(short));

        let eaten = |early, late| {
            held(move |f| {
                food(f, 0..early);
                food(f, (28 - late)..28);
                weights(f, 0..28);
            })
        };
        // The day of the last weight, 27, is not in the window, but one of the last 7.
        let few = Hold::FewDays {
            counted: 9,
            needed: 10,
        };
        assert_eq!(eaten(6, 4), Some(few));
        assert_eq!(eaten(7, 4), None);
        let few_recent = Hold::FewRecentDays {
            counted: 3,
            needed: 4,
        };
        assert_eq!(eaten(10, 3), Some(few_recent));
    }

    #[test]
    fn incomplete_days_do_not_count_and_fasted_ones_do() {
        let mean = |mark: Option<Mark>| {
            let f = Fixture::new(2000.0);
            f.weigh_daily(0..28, 80.0);
            // Day 25 has only a breakfast, day 26 no entry.
            f.eat_daily(0..25, 2000.0);
            f.eat(25, 300.0);
            if let Some(mark) = mark {
                f.mark(if mark == Mark::Fasted { 26 } else { 25 }, mark);
            }
            f.catch_up(28);
            f.expenditure(28)
        };
        // 26 days count: 2000 + 26 / 28 * (-1700 / 26).
        assert!(close(mean(None), 2000.0 - 1700.0 / 28.0));
        assert!(close(mean(Some(Mark::Complete)), 2000.0 - 1700.0 / 28.0));
        assert!(close(mean(Some(Mark::Incomplete)), 2000.0));
        assert!(close(mean(Some(Mark::Fasted)), 2000.0 - 3700.0 / 28.0));
    }

    #[test]
    fn a_missed_monday_is_checked_as_if_the_app_had_been_opened() {
        let diary = |opened: &[i32]| {
            let f = Fixture::new(2400.0);
            for n in 0..60 {
                if opened.contains(&n) {
                    f.catch_up(n);
                    f.catch_up(n);
                }
                f.weigh(n, 80.0 - 0.05 * f64::from(n));
                if n < 31 {
                    f.eat(n, 2000.0);
                }
            }
            f.catch_up(60);
            let course = course(f.store.conn(), day(60)).unwrap();
            course.iter().map(|e| (e.day, e.kcal)).collect::<Vec<_>>()
        };
        let mondays: Vec<i32> = (0..60).step_by(7).collect();
        let weekly = diary(&mondays);
        // Food stops on day 30, a Wednesday: the Monday after it has 3 days, too few.
        let days: Vec<Date> = weekly.iter().map(|(day, _)| *day).collect();
        assert_eq!(days, [day(0), day(21), day(28)]);
        for opened in [vec![], vec![16, 40], (0..60).collect::<Vec<_>>()] {
            assert_eq!(diary(&opened), weekly);
        }
    }

    #[test]
    fn a_checked_monday_stays_whatever_changes_later() {
        let f = Fixture::new(2400.0);
        f.weigh_daily(0..29, 80.0);
        f.eat_daily(0..28, 2000.0);
        f.catch_up(28);
        let before = course(f.store.conn(), day(28)).unwrap();
        assert_eq!(before.len(), 3);

        f.empty(10);
        f.weigh(20, 180.0);
        f.catch_up(28);
        assert_eq!(course(f.store.conn(), day(28)).unwrap(), before);
        // Nor does a clock set back and forth.
        for n in [27, 10, 28] {
            f.catch_up(n);
        }
        assert_eq!(course(f.store.conn(), day(28)).unwrap(), before);

        // The next check sees the correction, but moves by no more than any other.
        f.weigh(29, 80.0);
        f.eat_daily(28..35, 2000.0);
        f.catch_up(35);
        assert_eq!(f.expenditure(28) - f.expenditure(35), 150.0);
    }

    #[test]
    fn the_chart_holds_a_value_until_the_next_one() {
        let at = |n, kcal| Expenditure {
            day: day(n),
            kcal,
            origin: Origin::Learned,
            kg: None,
            is_kept: false,
        };
        let course = [at(0, 2400.0), at(3, 2337.9)];
        let chart = |course, today| chart(course, day(today)).unwrap();
        assert_eq!(
            chart(&course, 4),
            Chart {
                start: day(0),
                values: vec![2400.0, 2400.0, 2400.0, 2337.9, 2337.9],
                low: 2300.0,
                high: 2400.0,
            }
        );
        let flat = chart(&course[..1], 0);
        assert_eq!(
            (flat.values, flat.low, flat.high),
            (vec![2400.0], 2300.0, 2500.0)
        );
    }

    #[test]
    fn garmin_starts_it_with_the_complete_days_of_four_weeks() {
        let f = Fixture::empty_store();
        let publish = |n, kcal| {
            let key = metric::TOTAL_KCAL;
            metric::publish(f.store.conn(), day(n), key, Some(kcal)).unwrap();
        };
        let complete_until = |n| {
            let days = day(-1)..day(n);
            metric::set_complete(f.store.conn(), metric::TOTAL_KCAL, days).unwrap();
        };
        let setup = || plan::setup(&f.store, day(28)).unwrap();
        let nothing = Setup {
            trend_kg: None,
            expenditure: None,
        };
        assert_eq!(setup(), nothing);
        // Today and the day before the four weeks.
        publish(28, 900.0);
        publish(-1, 9000.0);
        for n in 0..13 {
            publish(n, 2400.0);
        }
        complete_until(28);
        assert_eq!(setup().expenditure, None);
        // The watch has not uploaded yesterday to its end.
        publish(27, 700.0);
        complete_until(27);
        assert_eq!(setup().expenditure, None);
        publish(13, 2400.0);
        assert_eq!(setup().expenditure, Some((2400.0, Origin::Garmin)));
        metric::publish(f.store.conn(), day(13), metric::TOTAL_KCAL, None).unwrap();

        publish(27, 2540.0);
        complete_until(28);
        // (13 * 2400 + 2540) / 14
        assert_eq!(setup().expenditure, Some((2410.0, Origin::Garmin)));

        let choose = || f.try_choose(28, Choice::new(Goal::Hold));
        assert!(matches!(choose(), Err(TargetError::NoWeight)));
        f.weigh(20, 80.0);
        choose().unwrap();
        assert_eq!(f.expenditure(28), 2410.0);
        // It is the start only: later days of Garmin change nothing.
        publish(26, 5000.0);
        assert_eq!(setup().expenditure, Some((2410.0, Origin::Garmin)));
    }
}
