//! Whether one recovers as fast as one trains: a week day by day, and the last four.

use jiff::civil::Date;

use crate::chart::Scale;
use crate::history::{before, days, monday_of};
use crate::needed::need_bars;
use crate::{Gap, Growth, History, Level, Measure, Point, Range, Short, Side};

/// The week beside its training, which `training` knows.
#[derive(Debug, PartialEq)]
pub struct Week {
    pub monday: Date,
    /// From Monday to Sunday, also those to come.
    pub days: Vec<RecoveryDay>,
    pub hrv_scale: Option<Scale>,
    pub heart_rate_scale: Option<Scale>,
    /// The last ones of the week.
    pub hrv_normal: Option<Range>,
    pub heart_rate_normal: Option<Range>,
    /// What all its nights were short of the sleep needed, below 0 for more.
    pub short: Option<i64>,
    /// At its end, or today.
    pub growth: Option<Growth>,
    /// The values of the mornings that were outside, in the order of [`Measure::ALL`].
    pub outside: Vec<OutsideInWeek>,
    pub has_before: bool,
    pub has_after: bool,
    /// The last four weeks up to today, whichever week this is.
    pub weeks: Vec<WeekRow>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecoveryDay {
    pub day: Date,
    /// Minutes without naps.
    pub sleep: Option<f64>,
    pub short: Option<Short>,
    pub hrv: Point,
    pub heart_rate: Point,
    /// None without a finished check-in or without the night.
    pub level: Option<Level>,
    /// Why there is no night.
    pub gap: Option<Gap>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutsideInWeek {
    pub measure: Measure,
    pub side: Side,
    pub days: Vec<Date>,
}

/// The averages of the nights of a week.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeekRow {
    pub monday: Date,
    /// Minutes without naps.
    pub sleep: Option<f64>,
    pub hrv: Option<f64>,
    /// How many of its `signals` were green.
    pub good: u32,
    pub signals: u32,
}

const ROWS: i32 = 4;

impl Week {
    /// The first day a history needs for the week of `day` and the last four.
    pub fn needs_from(day: Date, today: Date) -> Date {
        monday_of(day).min(before(monday_of(today), 7 * (ROWS - 1)))
    }
}

/// `history` begins with [`Week::needs_from`].
pub fn week(history: &History, day: Date) -> Week {
    let today = history.known.today;
    let monday = monday_of(day);
    let sunday = before(monday, -6);
    let recovery: Vec<_> = need_bars(history, monday, sunday)
        .into_iter()
        .map(|bar| RecoveryDay {
            day: bar.day,
            sleep: history.point(Measure::Sleep, bar.day).value,
            short: bar.short,
            hrv: history.point(Measure::Hrv, bar.day),
            heart_rate: history.point(Measure::RestingHeartRate, bar.day),
            level: history.day(bar.day).and_then(|day| day.level),
            gap: bar.gap,
        })
        .collect();
    let points = |of: fn(&RecoveryDay) -> Point| recovery.iter().map(of).collect::<Vec<_>>();
    let (hrv, heart_rate) = (points(|day| day.hrv), points(|day| day.heart_rate));
    let last = |points: &[Point]| points.iter().rev().find_map(|point| point.normal);
    let short: Vec<_> = recovery.iter().filter_map(|day| day.short).collect();
    let this_monday = monday_of(today);
    Week {
        monday,
        hrv_scale: Scale::of_points(&hrv),
        heart_rate_scale: Scale::of_points(&heart_rate),
        hrv_normal: last(&hrv),
        heart_rate_normal: last(&heart_rate),
        short: (!short.is_empty()).then(|| short.iter().map(|short| short.minutes).sum()),
        growth: history.day(sunday.min(today)).and_then(|day| day.growth),
        outside: history.outside_in(monday, sunday),
        has_before: history
            .known
            .first_night
            .is_some_and(|first| first < monday),
        has_after: monday < this_monday,
        weeks: (0..ROWS)
            .rev()
            .map(|weeks| history.week_row(before(this_monday, 7 * weeks)))
            .collect(),
        days: recovery,
    }
}

impl History {
    fn outside_in(&self, from: Date, to: Date) -> Vec<OutsideInWeek> {
        let mut found: Vec<OutsideInWeek> = Vec::new();
        for measure in Measure::ALL {
            for day in days(from, to) {
                let outside = self.all_outside(day).into_iter();
                let Some((_, side)) = outside.into_iter().find(|(m, _)| *m == measure) else {
                    continue;
                };
                let mut known = found.iter_mut();
                match known.find(|week| (week.measure, week.side) == (measure, side)) {
                    Some(week) => week.days.push(day),
                    None => found.push(OutsideInWeek {
                        measure,
                        side,
                        days: vec![day],
                    }),
                }
            }
        }
        found
    }

    fn week_row(&self, monday: Date) -> WeekRow {
        let sunday = before(monday, -6);
        let levels = days(monday, sunday).filter_map(|day| self.day(day)?.level);
        let levels: Vec<_> = levels.collect();
        WeekRow {
            monday,
            sleep: self.average(Measure::Sleep, monday, sunday),
            hrv: self.average(Measure::Hrv, monday, sunday),
            good: levels
                .iter()
                .filter(|level| **level == Level::Green)
                .count() as u32,
            signals: levels.len() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{TODAY, ago, hrv, night, only};

    /// Of the Thursday `TODAY` and the four weeks before. Monday had no watch, Tuesday no check-in.
    fn history() -> History {
        let readings = (0..40).filter(|n| *n != 3);
        let readings = readings.map(|n| (n, hrv(if n == 1 || n == 4 { 50.0 } else { 60.0 })));
        let mut history = only(Measure::Hrv, readings.collect());
        history.nights = vec![night(ago(1), 23, 7, 420), night(TODAY, 23, 7, 510)];
        for (day, days_ago) in history.days.iter_mut().zip((0..40).rev()) {
            day.level = match days_ago {
                2 | 3 => None,
                1 | 4 => Some(Level::Amber),
                _ => Some(Level::Green),
            };
            day.growth = Some(match days_ago {
                0 => Growth::Rising,
                4 => Growth::TooFast,
                _ => Growth::Steady,
            });
        }
        history
    }

    #[test]
    fn a_week_with_gaps_keeps_them() {
        let week = week(&history(), TODAY);
        assert_eq!(week.monday, date(2027, 3, 1));
        let levels: Vec<_> = week.days.iter().map(|day| day.level).collect();
        let (amber, green) = (Some(Level::Amber), Some(Level::Green));
        assert_eq!(levels, [None, None, amber, green, None, None, None]);
        let gaps: Vec<_> = week.days.iter().map(|day| day.gap).collect();
        let mut expected = [None; 7];
        expected[0] = Some(Gap::NotWorn);
        assert_eq!(gaps, expected);
        let hrv: Vec<_> = week.days.iter().map(|day| day.hrv.value).collect();
        assert_eq!(hrv[..5], [None, Some(60.0), Some(50.0), Some(60.0), None]);
        assert_eq!((week.short, week.growth), (Some(30), Some(Growth::Rising)));
        let outside = OutsideInWeek {
            measure: Measure::Hrv,
            side: Side::Low,
            days: vec![ago(1)],
        };
        assert_eq!(week.outside, [outside]);
        assert_eq!((week.has_before, week.has_after), (true, false));
    }

    #[test]
    fn the_four_weeks_stay_those_up_to_today() {
        let history = history();
        for day in [TODAY, ago(4)] {
            let rows = week(&history, day).weeks;
            let mondays = rows.iter().map(|row| row.monday).collect::<Vec<_>>();
            let first = date(2027, 2, 8);
            assert_eq!(
                mondays,
                [
                    first,
                    before(first, -7),
                    before(first, -14),
                    before(first, -21)
                ]
            );
            let good: Vec<_> = rows.iter().map(|row| (row.good, row.signals)).collect();
            // This week has two signals so far.
            assert_eq!(good, [(7, 7), (7, 7), (6, 7), (1, 2)]);
            assert_eq!(rows[3].hrv, Some(57.0));
            assert_eq!(rows[2].hrv, Some(59.0));
        }
        let past = week(&history, ago(4));
        assert_eq!((past.has_after, past.growth), (true, Some(Growth::TooFast)));
        assert_eq!(Week::needs_from(TODAY, TODAY), date(2027, 2, 8));
        assert_eq!(Week::needs_from(ago(100), TODAY), date(2026, 11, 23));
    }

    #[test]
    fn today_says_nothing_before_its_check_in() {
        let mut history = history();
        history.known.today = ago(1);
        history.known.is_check_in_open = true;
        assert_eq!(week(&history, TODAY).outside, []);
    }
}
