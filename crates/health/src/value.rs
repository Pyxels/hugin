//! One value over weeks and a year, with the times it was outside and the mornings after.

use jiff::civil::Date;

use crate::after::{mornings_after, three_months};
use crate::chart::{Scale, ends};
use crate::history::{before, days, monday_of};
use crate::needed::{need_bars, scale, sleep_needed};
use crate::{After, Growth, History, Judged, Measure, Point, Range, Short, Side, SleepNeeded};
use crate::{average, history::Streak};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    FourWeeks,
    ThreeMonths,
    /// As averages per week.
    Year,
}

const FOUR_WEEKS: i32 = 28;
/// The weeks of a year, so that the year before begins on the same weekday.
const YEAR: i32 = 52 * 7;

/// Enough days before a page for a time outside that began before it.
const RUN_UP: i32 = 60;

impl Span {
    fn first_day(self, until: Date) -> Date {
        match self {
            Self::FourWeeks => before(until, FOUR_WEEKS - 1),
            Self::ThreeMonths => three_months(until),
            Self::Year => before(monday_of(until), YEAR - 7),
        }
    }

    /// The first day a history needs for a page that ends with `until`.
    pub fn needs_from(self, until: Date) -> Date {
        match self {
            Self::FourWeeks | Self::ThreeMonths => before(three_months(until), RUN_UP),
            Self::Year => before(self.first_day(until), YEAR),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct ValuePage {
    /// The last one there is, with what is usual and normal then. None without any in the span.
    pub latest: Option<Judged>,
    pub chart: Chart,
    /// Of the values and the ranges, also of the year before.
    pub scale: Option<Scale>,
    /// From the lowest to the highest value shown.
    pub reach: Option<Scale>,
    /// Of the days shown, over a year of the last four weeks.
    pub average: Option<f64>,
    /// Over a year: the average of the same four weeks a year ago.
    pub year_ago: Option<f64>,
    /// How much more than a year ago, less below 0.
    pub change: Option<f64>,
    /// For sleep: the average need of the nights `average` is of.
    pub needed: Option<f64>,
    /// For sleep: what the last 7 nights were short.
    pub sleep_needed: Option<SleepNeeded>,
    /// The newest first.
    pub outside: Vec<TimeOutside>,
    /// All of their days.
    pub days_outside: u32,
    /// By the hardest workout of the day before, over the last three months whatever the span.
    pub after: Vec<After>,
}

#[derive(Debug, PartialEq)]
pub enum Chart {
    /// Every day.
    Days(Vec<Point>),
    /// Every week from its Monday on.
    Weeks {
        weeks: Vec<WeekPoint>,
        /// The averages of the same weeks a year before. Empty if there is none.
        year_before: Vec<Option<f64>>,
    },
}

/// The averages of a week, of the days that have one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeekPoint {
    pub monday: Date,
    pub value: Option<f64>,
    pub normal: Option<Range>,
    /// For sleep: what a night was short of the sleep needed.
    pub short: Option<Short>,
}

/// A time outside, with what may have to do with it.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeOutside {
    pub first: Date,
    pub last: Date,
    pub days: u32,
    pub side: Side,
    /// Of the evenings from the one before it on, each once, the most frequent first.
    pub tags: Vec<String>,
    /// The highest load of its days, if that was not steady. None on the page of the load.
    pub load: Option<Growth>,
    /// How many of its nights were short. 0 on the page of sleep.
    pub short_nights: u32,
}

/// `history` begins with [`Span::needs_from`].
pub fn value(history: &History, measure: Measure, span: Span) -> ValuePage {
    let until = history.known.until();
    let first = span.first_day(until);
    let latest = history.last_with(measure, until);
    let latest = latest.filter(|day| *day >= first);
    let recent = match span {
        Span::Year => before(until, FOUR_WEEKS - 1),
        Span::FourWeeks | Span::ThreeMonths => first,
    };
    let average = history.average(measure, recent, until);
    let is_year = span == Span::Year;
    let year_ago = history.average(measure, before(recent, YEAR), before(until, YEAR));
    let year_ago = year_ago.filter(|_| is_year);
    let outside: Vec<_> = history.times_outside(measure, first, until);
    let is_sleep = measure == Measure::Sleep;
    let nights = history.nights.iter();
    let nights = nights.filter(|night| is_sleep && (recent..=until).contains(&night.day));
    let needed = nights.filter_map(|night| night.needed.map(|m| m as f64));
    let chart = history.chart(measure, first, until, is_year);
    ValuePage {
        latest: latest.map(|day| history.judged(measure, day)),
        scale: chart.scale(),
        reach: Scale::of(chart.values()),
        chart,
        change: average
            .zip(year_ago)
            .map(|(now, then)| measure.round(now - then)),
        average,
        year_ago,
        needed: crate::average(needed).map(f64::round),
        sleep_needed: sleep_needed(history, until).filter(|_| is_sleep),
        days_outside: outside.iter().map(|time| time.days).sum(),
        outside,
        after: mornings_after(history, measure, until),
    }
}

impl History {
    fn values(&self, measure: Measure, from: Date, to: Date) -> impl Iterator<Item = f64> {
        let days = days(from, to).filter_map(|day| self.day(day));
        days.filter_map(move |day| day.reading(measure).value)
    }

    /// As it is shown.
    pub(crate) fn average(&self, measure: Measure, from: Date, to: Date) -> Option<f64> {
        average(self.values(measure, from, to)).map(|value| measure.round(value))
    }

    fn chart(&self, measure: Measure, first: Date, until: Date, is_year: bool) -> Chart {
        let is_sleep = measure == Measure::Sleep;
        if !is_year {
            let mut points = self.points(measure, first, until);
            if is_sleep {
                let bars = need_bars(self, first, until);
                for (point, bar) in points.iter_mut().zip(bars) {
                    point.short = bar.short;
                }
            }
            return Chart::Days(points);
        }
        let mondays = || days(first, until).step_by(7);
        let mut weeks: Vec<_> = mondays()
            .map(|monday| self.week_point(measure, monday))
            .collect();
        scale(weeks.iter_mut().filter_map(|week| week.short.as_mut()));
        let year_before = mondays().map(|monday| {
            let monday = before(monday, YEAR);
            average(self.values(measure, monday, before(monday, -6)))
        });
        let year_before: Vec<_> = year_before.collect();
        Chart::Weeks {
            weeks,
            year_before: if year_before.iter().any(Option::is_some) {
                year_before
            } else {
                Vec::new()
            },
        }
    }

    fn week_point(&self, measure: Measure, monday: Date) -> WeekPoint {
        let sunday = before(monday, -6);
        let ranges = || {
            let days = days(monday, sunday).filter_map(|day| self.day(day));
            days.filter_map(|day| day.reading(measure).normal)
        };
        let normal = Range {
            low: average(ranges().filter_map(|range| range.low)),
            high: average(ranges().filter_map(|range| range.high)),
        };
        let nights = days(monday, sunday).filter_map(|day| self.night(day)?.short());
        let short = average(nights.map(|minutes| minutes as f64));
        WeekPoint {
            monday,
            value: average(self.values(measure, monday, sunday)),
            normal: Some(normal).filter(|range| range.low.or(range.high).is_some()),
            short: short
                .filter(|_| measure == Measure::Sleep)
                .map(|minutes| Short {
                    minutes: minutes.round() as i64,
                    share: 0.0,
                }),
        }
    }

    fn times_outside(&self, measure: Measure, from: Date, to: Date) -> Vec<TimeOutside> {
        let streaks = self.streaks(measure, to).into_iter().rev();
        let shown = streaks.filter(|streak| streak.last >= from);
        shown
            .map(|streak| self.explained(measure, streak))
            .collect()
    }

    fn explained(&self, measure: Measure, streak: Streak) -> TimeOutside {
        let Streak {
            first,
            last,
            days: count,
            side,
        } = streak;
        let evenings = days(before(first, 1), last).filter_map(|day| self.day(day));
        let mut tags: Vec<(String, u32)> = Vec::new();
        for tag in evenings.flat_map(|day| &day.tags) {
            match tags.iter_mut().find(|(name, _)| name == tag) {
                Some((_, times)) => *times += 1,
                None => tags.push((tag.clone(), 1)),
            }
        }
        tags.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        let of_streak = || days(first, last).filter_map(|day| self.day(day));
        let load = of_streak().filter_map(|day| day.growth).max();
        let short = of_streak()
            .filter(|day| self.outside(Measure::Sleep, day.day).is_some())
            .count();
        TimeOutside {
            first,
            last,
            days: count,
            side,
            tags: tags.into_iter().map(|(name, _)| name).collect(),
            load: load.filter(|load| *load > Growth::Steady && measure != Measure::Load),
            short_nights: if measure == Measure::Sleep {
                0
            } else {
                short as u32
            },
        }
    }
}

impl Chart {
    fn values(&self) -> Vec<f64> {
        match self {
            Self::Days(points) => points.iter().filter_map(|point| point.value).collect(),
            Self::Weeks { weeks, .. } => weeks.iter().filter_map(|week| week.value).collect(),
        }
    }

    fn scale(&self) -> Option<Scale> {
        match self {
            Self::Days(points) => Scale::of_points(points),
            Self::Weeks { weeks, year_before } => {
                let years_before = year_before.iter().flatten().copied();
                let has_values = weeks.iter().any(|week| week.value.is_some());
                let of_weeks = weeks.iter().flat_map(|week| ends(week.value, week.normal));
                let all = of_weeks.chain(years_before);
                Scale::of(all.filter(|_| has_values || !year_before.is_empty()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{TODAY, ago, from, hrv, night, only};

    fn weeks(page: &ValuePage) -> (&[WeekPoint], &[Option<f64>]) {
        match &page.chart {
            Chart::Weeks { weeks, year_before } => (weeks, year_before),
            Chart::Days(_) => panic!("days"),
        }
    }

    #[test]
    fn a_span_has_its_days() {
        let history = only(Measure::Hrv, (0..800).map(|n| (n, hrv(60.0))).collect());
        for (span, count, first) in [
            (Span::FourWeeks, 28, ago(27)),
            (Span::ThreeMonths, 90, date(2026, 12, 5)),
        ] {
            let page = value(&history, Measure::Hrv, span);
            let Chart::Days(points) = &page.chart else {
                panic!("weeks");
            };
            assert_eq!((points.len(), points[0].day), (count, first));
            assert_eq!(points[count - 1].day, TODAY);
            assert_eq!(page.year_ago, None);
        }
        let page = value(&history, Measure::Hrv, Span::Year);
        let (weeks, year_before) = weeks(&page);
        assert_eq!((weeks.len(), year_before.len()), (52, 52));
        // This week began on Monday 1 March.
        assert_eq!(weeks[51].monday, date(2027, 3, 1));
        assert_eq!(weeks[0].monday, date(2026, 3, 9));
    }

    #[test]
    fn a_week_is_the_average_of_the_days_that_have_a_value() {
        // Thursday is today. The week before has two values and two ranges.
        let mut wide = hrv(50.0);
        wide.normal = Some(Range {
            low: Some(50.0),
            high: None,
        });
        // The same weekday a year before, and one in the week before that.
        let a_year = 364;
        let readings = vec![
            (0, hrv(58.0)),
            (3, hrv(63.0)),
            (4, wide),
            (10, hrv(60.0)),
            (a_year, hrv(54.0)),
            (a_year + 3, hrv(57.0)),
            (a_year + 4, hrv(40.0)),
            (a_year + 40, hrv(90.0)),
        ];
        let page = value(&only(Measure::Hrv, readings), Measure::Hrv, Span::Year);
        let (weeks, year_before) = weeks(&page);
        let value = |index: usize| weeks[index].value;
        assert_eq!(
            (value(51), value(50), value(49)),
            (Some(60.5), Some(55.0), None)
        );
        let normal = weeks[50].normal.unwrap();
        assert_eq!((normal.low, normal.high), (Some(51.0), Some(68.0)));
        assert_eq!(year_before[50..], [Some(40.0), Some(55.5)]);
        // Of four weeks: 58, 63, 50 and 60 against 54, 57 and 40.
        let numbers = (page.average, page.year_ago, page.change);
        assert_eq!(numbers, (Some(58.0), Some(50.0), Some(8.0)));
        let scale = page.scale.unwrap();
        assert_eq!((scale.low, scale.high), (40.0, 90.0));
        // Without the ranges and the year before.
        let reach = page.reach.unwrap();
        assert_eq!((reach.low, reach.high), (55.0, 60.5));
    }

    #[test]
    fn a_first_year_has_none_before() {
        let history = only(Measure::Hrv, (0..300).map(|n| (n, hrv(60.0))).collect());
        let page = value(&history, Measure::Hrv, Span::Year);
        let (weeks, year_before) = weeks(&page);
        assert!(year_before.is_empty());
        assert_eq!((weeks[0].value, weeks[0].normal), (None, None));
        assert_eq!((page.year_ago, page.change), (None, None));

        let empty = value(&only(Measure::Hrv, vec![]), Measure::Hrv, Span::Year);
        assert_eq!(
            (empty.latest, empty.scale, empty.average),
            (None, None, None)
        );
    }

    #[test]
    fn times_outside_have_what_was_going_on() {
        let low = [0, 1, 2, 3, 40, 200, 201];
        let readings = (0..230).map(|n| {
            let value = if low.contains(&n) { 45.0 } else { 60.0 };
            (n, hrv(if n == 20 { 75.0 } else { value }))
        });
        let mut history = only(Measure::Hrv, readings.collect());
        let mut change = |days_ago, change: &dyn Fn(&mut crate::Day)| {
            change(
                history
                    .days
                    .iter_mut()
                    .find(|d| d.day == ago(days_ago))
                    .unwrap(),
            );
        };
        for (days_ago, minutes) in [(4, 300.0), (3, 300.0), (2, 360.0), (1, 359.0), (0, 300.0)] {
            change(days_ago, &|day| {
                day.readings[Measure::Sleep as usize] = from(360.0, minutes)
            });
        }
        change(3, &|day| day.growth = Some(Growth::Rising));
        change(1, &|day| day.growth = Some(Growth::TooFast));
        change(40, &|day| day.growth = Some(Growth::Steady));
        let tag = |names: &'static [&str]| {
            move |day: &mut crate::Day| day.tags = names.iter().map(|n| n.to_string()).collect()
        };
        // The evening before, and one too early.
        change(41, &tag(&["Alcohol", "Late meal"]));
        change(42, &tag(&["Travel"]));
        change(2, &tag(&["Sick"]));
        change(1, &tag(&["Stress", "Sick"]));

        let page = value(&history, Measure::Hrv, Span::ThreeMonths);
        let shown = page.outside.iter().map(|time| {
            let tags = time.tags.join(", ");
            (
                time.first,
                time.days,
                time.side,
                tags,
                time.load,
                time.short_nights,
            )
        });
        let expected = [
            (
                ago(3),
                4,
                Side::Low,
                "Sick, Stress",
                Some(Growth::TooFast),
                3,
            ),
            (ago(20), 1, Side::High, "", None, 0),
            (ago(40), 1, Side::Low, "Alcohol, Late meal", None, 0),
        ]
        .map(|(first, days, side, tags, load, short)| {
            (first, days, side, tags.to_owned(), load, short)
        });
        assert_eq!(shown.collect::<Vec<_>>(), expected);
        assert_eq!(page.days_outside, 6);
        // The same as on the main screen.
        assert_eq!(page.latest.unwrap().streak.unwrap().days, 4);
        assert_eq!(value(&history, Measure::Hrv, Span::Year).outside.len(), 4);
        // Sleep does not explain itself.
        let sleep = value(&history, Measure::Sleep, Span::FourWeeks);
        assert_eq!(sleep.outside[0].short_nights, 0);
    }

    #[test]
    fn a_time_that_began_before_the_span_is_whole() {
        let readings = (0..60).map(|n| (n, hrv(if (25..31).contains(&n) { 45.0 } else { 60.0 })));
        let history = only(Measure::Hrv, readings.collect());
        let page = value(&history, Measure::Hrv, Span::FourWeeks);
        assert_eq!((page.outside[0].first, page.days_outside), (ago(30), 6));
    }

    #[test]
    fn sleep_has_what_was_needed() {
        let readings = vec![(0, from(360.0, 420.0)), (9, from(360.0, 400.0))];
        let mut history = only(Measure::Sleep, readings);
        history.nights = vec![night(ago(9), 23, 7, 400), night(TODAY, 23, 7, 440)];
        let page = value(&history, Measure::Sleep, Span::FourWeeks);
        assert_eq!((page.needed, page.average), (Some(480.0), Some(410.0)));
        assert_eq!(page.sleep_needed.as_ref().unwrap().minutes, 40);
        let Chart::Days(points) = &page.chart else {
            panic!("weeks");
        };
        assert_eq!(
            points[18].short.map(|s| (s.minutes, s.share)),
            Some((80, 1.0))
        );
        assert_eq!(points[27].short.map(|s| s.share), Some(0.5));
        let year = value(&history, Measure::Sleep, Span::Year);
        assert_eq!(weeks(&year).0[51].short.map(|s| s.minutes), Some(40));
    }
}
