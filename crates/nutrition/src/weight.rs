//! Body weight: one entry per day, and the trend calculated from the entries on every read.

use std::ops::RangeInclusive;

use hugin_store::{Holding, Store};
use jiff::ToSpan;
use jiff::civil::Date;
use uuid::Uuid;

/// How much of the gap to the day's weight the trend closes each day.
const SMOOTHING: f64 = 0.1;

const SPARKLINE_DAYS: i32 = 30;

/// The weights that can be saved, in tenths of a kilogram.
const TENTHS: RangeInclusive<i64> = 200..=3000;

#[derive(Debug, thiserror::Error)]
pub enum WeightError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a weight is between 20 and 300 kg")]
    OutOfRange,
    #[error("a weight cannot be logged for a future day")]
    FutureDay,
    #[error("the day has a weight already")]
    DayTaken { kg: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub day: Date,
    pub kg: f64,
}

/// What the entry sheet shows for a day.
#[derive(Debug, PartialEq)]
pub struct Form {
    /// The day's weight, else the latest one.
    pub kg: Option<f64>,
    /// Whether the day has an entry.
    pub logged: bool,
}

#[derive(Debug)]
pub struct Summary {
    pub trend_kg: f64,
    /// To one decimal. None until the entries span a week.
    pub weekly_change_kg: Option<f64>,
    pub sparkline: Line,
}

#[derive(Debug)]
pub struct History {
    pub trend_kg: f64,
    pub weekly_change_kg: Option<f64>,
    pub chart: Chart,
    /// Newest first.
    pub entries: Vec<Entry>,
}

/// One value per day, and the whole kilograms its scale runs between.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub values: Vec<f64>,
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, PartialEq)]
pub struct Chart {
    pub start: Date,
    pub end: Date,
    /// The trend from `start` to `end`; the scale also holds the dots.
    pub trend: Line,
    pub dots: Vec<Dot>,
}

/// An entry in a chart, `index` days after its start.
#[derive(Debug, PartialEq)]
pub struct Dot {
    pub index: u32,
    pub kg: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum Range {
    Month,
    ThreeMonths,
    Year,
    All,
}

impl Range {
    fn days(self) -> Option<i32> {
        match self {
            Self::Month => Some(30),
            Self::ThreeMonths => Some(90),
            Self::Year => Some(365),
            Self::All => None,
        }
    }
}

/// The next weight 0.1 kg up or down that can be saved, None past the last one.
pub fn step(kg: f64, up: bool) -> Option<f64> {
    let from = tenths(kg);
    let to = from
        .saturating_add(if up { 1 } else { -1 })
        .clamp(*TENTHS.start(), *TENTHS.end());
    let moved = if up { to > from } else { to < from };
    moved.then_some(to as f64 / 10.0)
}

fn tenths(kg: f64) -> i64 {
    (kg * 10.0).round() as i64
}

/// Logs the weight of `day`, replacing the one it has. `id` is used if the day has no row yet.
pub fn save(
    store: &Store,
    id: Uuid,
    now: i64,
    today: Date,
    day: Date,
    kg: f64,
) -> Result<(), WeightError> {
    let tenths = tenths(kg);
    if !TENTHS.contains(&tenths) {
        return Err(WeightError::OutOfRange);
    }
    if day > today {
        return Err(WeightError::FutureDay);
    }
    store.conn().execute(
        "INSERT INTO weight_entry (id, day, grams, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (day) DO UPDATE SET
            grams = excluded.grams, updated_at = excluded.updated_at, deleted_at = NULL",
        (id.to_string(), day, tenths * 100, now),
    )?;
    Ok(())
}

/// Changes the entry of the day `from` and moves it to `to`. Refuses a day with another entry
/// unless it `replaces` that.
pub fn change(
    store: &Store,
    id: Uuid,
    now: i64,
    today: Date,
    from: Date,
    to: Entry,
    replaces: bool,
) -> Result<(), WeightError> {
    let tx = store.conn().unchecked_transaction()?;
    let taken = entries(store)?.into_iter().find(|e| e.day == to.day);
    save(store, id, now, today, to.day, to.kg)?;
    if from != to.day {
        if let Some(Entry { kg, .. }) = taken.filter(|_| !replaces) {
            return Err(WeightError::DayTaken { kg });
        }
        delete(store, now, from)?;
    }
    Ok(tx.commit()?)
}

pub fn delete(store: &Store, now: i64, day: Date) -> Result<(), WeightError> {
    store.conn().execute(
        "UPDATE weight_entry SET updated_at = ?1, deleted_at = ?1
         WHERE day = ?2 AND deleted_at IS NULL",
        (now, day),
    )?;
    Ok(())
}

pub fn form(store: &Store, day: Date) -> Result<Form, WeightError> {
    let entries = entries(store)?;
    let logged = entries.iter().find(|e| e.day == day);
    Ok(Form {
        kg: logged.or(entries.last()).map(|e| e.kg),
        logged: logged.is_some(),
    })
}

/// The trend at a glance, None without entries.
pub fn summary(store: &Store, today: Date) -> Result<Option<Summary>, WeightError> {
    Ok(Trend::of(&entries(store)?).map(|trend| Summary {
        trend_kg: trend.current(),
        weekly_change_kg: trend.weekly_change(),
        sparkline: line(trend.window(Some(SPARKLINE_DAYS), today).1, &[]),
    }))
}

/// The trend and the entries over `range`, None without entries.
pub fn history(store: &Store, range: Range, today: Date) -> Result<Option<History>, WeightError> {
    let mut entries = entries(store)?;
    Ok(Trend::of(&entries).map(|trend| {
        let chart = chart(&entries, &trend, range, today);
        entries.reverse();
        History {
            trend_kg: trend.current(),
            weekly_change_kg: trend.weekly_change(),
            chart,
            entries,
        }
    }))
}

/// The days with a weight.
pub fn holding(store: &Store) -> Result<Holding, WeightError> {
    Ok(store.conn().query_row(
        "SELECT count(*), min(day) FROM weight_entry WHERE deleted_at IS NULL",
        (),
        |row| {
            Ok(Holding {
                count: row.get(0)?,
                since: row.get(1)?,
            })
        },
    )?)
}

/// Every entry, oldest first.
pub(crate) fn entries(store: &Store) -> Result<Vec<Entry>, WeightError> {
    let mut stmt = store
        .conn()
        .prepare("SELECT day, grams FROM weight_entry WHERE deleted_at IS NULL ORDER BY day")?;
    let rows = stmt.query_map((), |row| {
        Ok(Entry {
            day: row.get(0)?,
            kg: row.get::<_, i64>(1)? as f64 / 1000.0,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The smoothed weight: one value per day from the first entry to the last.
pub(crate) struct Trend {
    first: Date,
    last: Date,
    values: Vec<f64>,
}

impl Trend {
    /// None without entries. `entries` are oldest first.
    pub(crate) fn of(entries: &[Entry]) -> Option<Self> {
        let (first, last) = (entries.first()?, entries.last()?);
        let mut trend = first.kg;
        let mut values = vec![trend];
        for pair in entries.windows(2) {
            let days = days_between(pair[0].day, pair[1].day);
            for day in 1..=days {
                // A day without an entry weighs what the straight line between its neighbours says.
                let share = f64::from(day) / f64::from(days);
                let weight = pair[0].kg + (pair[1].kg - pair[0].kg) * share;
                trend += SMOOTHING * (weight - trend);
                values.push(trend);
            }
        }
        Some(Self {
            first: first.day,
            last: last.day,
            values,
        })
    }

    pub(crate) fn current(&self) -> f64 {
        self.values[self.values.len() - 1]
    }

    /// How far the trend moved from `day`, which is within the entries, to the last of them.
    pub(crate) fn change_since(&self, day: Date) -> f64 {
        self.current() - self.values[days_between(self.first, day) as usize]
    }

    fn weekly_change(&self) -> Option<f64> {
        let week_ago = self.values.len().checked_sub(8)?;
        let change = self.current() - self.values[week_ago];
        Some((change * 10.0).round() / 10.0)
    }

    /// The last `days` days up to `today` (all of them for None), but never before the first
    /// entry: the first day and one value per day. The trend stays as it is after the last entry.
    fn window(&self, days: Option<i32>, today: Date) -> (Date, Vec<f64>) {
        // A trip west across time zones can put today before the last entry.
        let end = today.max(self.last);
        let start = days.map_or(self.first, |days| {
            end.saturating_sub((days - 1).days()).max(self.first)
        });
        let skipped = days_between(self.first, start) as usize;
        let count = days_between(start, end) as usize + 1;
        let values = self.values.iter().copied().skip(skipped);
        let flat = std::iter::repeat(self.current());
        (start, values.chain(flat).take(count).collect())
    }
}

fn chart(entries: &[Entry], trend: &Trend, range: Range, today: Date) -> Chart {
    let (start, values) = trend.window(range.days(), today);
    let dots: Vec<Dot> = entries
        .iter()
        .filter(|e| e.day >= start)
        .map(|e| Dot {
            index: days_between(start, e.day) as u32,
            kg: e.kg,
        })
        .collect();
    Chart {
        start,
        end: today.max(trend.last),
        trend: line(values, &dots),
        dots,
    }
}

/// `values` on a scale of whole kilograms that also holds `dots`.
fn line(values: Vec<f64>, dots: &[Dot]) -> Line {
    let all = || values.iter().copied().chain(dots.iter().map(|d| d.kg));
    let mut low = all().fold(f64::INFINITY, f64::min).floor();
    let mut high = all().fold(f64::NEG_INFINITY, f64::max).ceil();
    if low == high {
        low -= 1.0;
        high += 1.0;
    }
    Line { values, low, high }
}

pub(crate) fn days_between(from: Date, to: Date) -> i32 {
    from.duration_until(to).as_hours() as i32 / 24
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn store() -> Store {
        Store::open_in_memory(&[hugin_store::setting::MIGRATIONS, crate::MIGRATIONS]).unwrap()
    }

    fn day(n: i32) -> Date {
        date(2026, 2, 20).saturating_add(n.days())
    }

    fn log(store: &Store, n: i32, kg: f64) {
        save(store, Uuid::now_v7(), 1, day(1000), day(n), kg).unwrap();
    }

    fn assert_close(actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-9, "{actual:?} is not {expected:?}");
        }
    }

    #[test]
    fn no_entries_have_no_trend() {
        let store = store();
        assert!(summary(&store, day(0)).unwrap().is_none());
        assert!(history(&store, Range::All, day(0)).unwrap().is_none());
        let empty = Form {
            kg: None,
            logged: false,
        };
        assert_eq!(form(&store, day(0)).unwrap(), empty);
    }

    #[test]
    fn one_entry_is_the_trend_and_stays() {
        let store = store();
        log(&store, 0, 80.0);
        let summary = summary(&store, day(9)).unwrap().unwrap();
        assert_eq!(summary.trend_kg, 80.0);
        assert_eq!(summary.weekly_change_kg, None);
        assert_eq!(summary.sparkline.values, vec![80.0; 10]);
        assert_eq!(
            (summary.sparkline.low, summary.sparkline.high),
            (79.0, 81.0)
        );
    }

    #[test]
    fn a_gap_follows_the_straight_line() {
        let store = store();
        log(&store, 0, 80.0);
        log(&store, 1, 81.0);
        // Days 2 and 3 count as 80 and 79.
        log(&store, 4, 78.0);
        let chart = history(&store, Range::All, day(5)).unwrap().unwrap().chart;
        assert_close(
            &chart.trend.values,
            &[80.0, 80.1, 80.09, 79.981, 79.7829, 79.7829],
        );
        assert_eq!((chart.trend.low, chart.trend.high), (78.0, 81.0));
        assert_eq!((chart.start, chart.end), (day(0), day(5)));
        let dots: Vec<_> = chart.dots.iter().map(|d| (d.index, d.kg)).collect();
        assert_eq!(dots, [(0, 80.0), (1, 81.0), (4, 78.0)]);
    }

    #[test]
    fn the_weekly_change_needs_entries_that_span_a_week() {
        let store = store();
        log(&store, 0, 80.0);
        log(&store, 6, 74.0);
        let change = |store| {
            let summary = summary(store, day(30)).unwrap().unwrap();
            summary.weekly_change_kg
        };
        assert_eq!(change(&store), None);
        // Losing 1 kg a day, the trend lags the weight by 9 * (1 - 0.9^n) kg on day n:
        // from 80 to 77.695.
        log(&store, 7, 73.0);
        assert_eq!(change(&store), Some(-2.3));
        // The week ends at the last entry: from day 1 (79.9) to day 8.
        log(&store, 8, 72.0);
        assert_eq!(change(&store), Some(-2.8));
    }

    #[test]
    fn a_range_cuts_the_chart_but_not_the_trend() {
        let store = store();
        log(&store, 0, 90.0);
        log(&store, 100, 80.0);
        let chart = |range| history(&store, range, day(110)).unwrap().unwrap().chart;
        let all = chart(Range::All);
        assert_eq!(all.trend.values.len(), 111);
        for (range, days) in [(Range::Month, 30), (Range::ThreeMonths, 90)] {
            let cut = chart(range);
            assert_eq!((cut.start, cut.end), (day(111 - days), day(110)));
            assert_eq!(cut.trend.values, all.trend.values[111 - days as usize..]);
            assert_eq!(cut.dots.len(), 1);
            assert_eq!(cut.dots[0].index as i32, 100 - (111 - days));
        }
        assert_eq!(chart(Range::Year), all);
    }

    #[test]
    fn a_changed_day_moves_the_entry() {
        let store = store();
        log(&store, 0, 80.0);
        log(&store, 1, 81.0);
        let change = |from, to, kg, replaces| {
            let entry = Entry { day: day(to), kg };
            let id = Uuid::now_v7();
            super::change(&store, id, 1, day(5), day(from), entry, replaces)
        };
        let logged = || {
            let entries = entries(&store).unwrap().into_iter();
            entries.map(|e| (e.day, e.kg)).collect::<Vec<_>>()
        };
        change(1, 3, 82.0, false).unwrap();
        assert_eq!(logged(), [(day(0), 80.0), (day(3), 82.0)]);
        change(3, 3, 82.5, false).unwrap();
        assert_eq!(logged(), [(day(0), 80.0), (day(3), 82.5)]);

        let taken = change(3, 0, 82.5, false);
        assert!(matches!(taken, Err(WeightError::DayTaken { kg: 80.0 })));
        assert!(matches!(
            change(3, 0, 10.0, false),
            Err(WeightError::OutOfRange)
        ));
        // What cannot be saved leaves the entry where it was.
        assert!(change(3, 6, 82.5, false).is_err());
        assert!(change(3, 2, 10.0, false).is_err());
        assert_eq!(logged(), [(day(0), 80.0), (day(3), 82.5)]);
        change(3, 0, 82.5, true).unwrap();
        assert_eq!(logged(), [(day(0), 82.5)]);
    }

    #[test]
    fn a_day_keeps_one_row_when_replaced_deleted_and_added_again() {
        let store = store();
        log(&store, 0, 80.0);
        log(&store, 0, 79.44);
        log(&store, -3, 82.0);
        let kg = |n| form(&store, day(n)).unwrap();
        let entry = |kg, logged| Form {
            kg: Some(kg),
            logged,
        };
        assert_eq!(kg(0), entry(79.4, true));
        assert_eq!(kg(-3), entry(82.0, true));

        delete(&store, 2, day(0)).unwrap();
        assert_eq!(kg(0), entry(82.0, false));
        assert_eq!(summary(&store, day(0)).unwrap().unwrap().trend_kg, 82.0);

        log(&store, 0, 78.0);
        assert_eq!(kg(0), entry(78.0, true));
        let rows: i64 = store
            .conn()
            .query_row("SELECT count(*) FROM weight_entry", (), |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 2);
    }

    #[test]
    fn a_step_is_an_exact_tenth_within_the_limits() {
        let mut kg = 78.9;
        for _ in 0..1000 {
            kg = step(kg, false).unwrap_or(kg);
        }
        assert_eq!(kg, 20.0);
        for _ in 0..589 {
            kg = step(kg, true).unwrap();
        }
        assert_eq!(kg, 78.9);
        assert_eq!(step(20.0, false), None);
        assert_eq!(step(300.0, true), None);
        // From outside only towards the limits.
        assert_eq!((step(5.0, true), step(5.0, false)), (Some(20.0), None));
        assert_eq!((step(400.0, true), step(400.0, false)), (None, Some(300.0)));
    }

    #[test]
    fn only_a_plausible_weight_up_to_today_is_saved() {
        let store = store();
        let try_save = |n, kg| save(&store, Uuid::now_v7(), 1, day(0), day(n), kg);
        for kg in [19.9, 300.1, f64::NAN] {
            assert!(matches!(try_save(0, kg), Err(WeightError::OutOfRange)));
        }
        assert!(matches!(try_save(1, 80.0), Err(WeightError::FutureDay)));
        try_save(0, 20.0).unwrap();
        try_save(-1, 300.0).unwrap();
    }
}
