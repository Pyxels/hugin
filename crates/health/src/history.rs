//! The mornings in a row, each judged by the range it had then: what is outside, since when, and
//! why a night is missing.

use jiff::ToSpan;
use jiff::civil::{Date, DateTime, Time};

use crate::night::{Night, latest_wake_time};
use crate::{Effort, Gauge, Growth, Level, Measure, Reading, Short, Side};

/// So many days without a value in a row still belong to the time outside around them.
const LONGEST_GAP: u32 = 3;

/// When a night should be here if too few nights say when.
const LATE: Time = Time::constant(10, 0, 0, 0);

/// What the modules know of a day.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub day: Date,
    /// In the order of [`Measure::ALL`]. Without the night only the load.
    pub readings: [Reading; Measure::ALL.len()],
    pub growth: Option<Growth>,
    /// Once the morning check-in is finished.
    pub level: Option<Level>,
    /// The names of the tags of its evening.
    pub tags: Vec<String>,
    /// None while it is not known.
    pub effort: Option<Effort>,
}

impl Day {
    pub fn reading(&self, measure: Measure) -> &Reading {
        &self.readings[measure as usize]
    }

    fn has_night(&self) -> bool {
        let of_night = [Measure::Sleep, Measure::SleepScore, Measure::Hrv];
        of_night.iter().any(|m| self.reading(*m).value.is_some())
    }
}

/// What is known when a page is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Known {
    pub today: Date,
    pub has_key: bool,
    /// Whether the morning check-in is on offer. Until it is finished or dismissed nothing is said
    /// about the values of today.
    pub is_check_in_open: bool,
    /// Until when the watch has sent its data. None if nothing says so.
    pub watch_until: Option<DateTime>,
    /// Whether the nights up to today were asked for.
    pub has_fetched_nights: bool,
    /// Of all nights there are.
    pub nights: u32,
    pub first_night: Option<Date>,
    pub last_night: Option<Date>,
}

impl Known {
    /// The day pages end with: today, or without a key the last one with a night.
    pub fn until(&self) -> Date {
        let last = self.last_night.filter(|_| !self.has_key);
        last.unwrap_or(self.today)
    }
}

/// Why a day has no night.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// The watch has not sent it.
    NotHereYet,
    NotWorn,
}

pub struct History {
    pub(crate) known: Known,
    /// One after the other.
    pub(crate) days: Vec<Day>,
    /// By day, for at least four weeks before what is shown.
    pub(crate) nights: Vec<Night>,
    /// When the night to a day is here at the latest.
    awake_by: Time,
}

/// One value of a day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub day: Date,
    pub value: Option<f64>,
    pub normal: Option<crate::Range>,
    pub outside: Option<Side>,
    /// Why there is no night. None for the load.
    pub gap: Option<Gap>,
    /// For sleep: what the night was short of the sleep needed.
    pub short: Option<Short>,
}

/// One value of a day with all that is said about it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Judged {
    pub measure: Measure,
    pub day: Date,
    pub value: Option<f64>,
    pub normal: Option<crate::Range>,
    pub gauge: Option<Gauge>,
    pub usual: Option<f64>,
    /// How much more than usual, less below 0.
    pub off: Option<f64>,
    /// How long it had been outside on `day`. None if it was inside, and before the check-in.
    pub streak: Option<Streak>,
}

/// "Low for 3 days".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Streak {
    pub side: Side,
    /// Those with a value.
    pub days: u32,
    pub first: Date,
    pub last: Date,
}

impl History {
    /// `days` are one after the other, `nights` by day.
    pub fn new(known: Known, days: Vec<Day>, nights: Vec<Night>) -> Self {
        Self {
            awake_by: latest_wake_time(&nights, known.today).unwrap_or(LATE),
            known,
            days,
            nights,
        }
    }

    pub(crate) fn day(&self, day: Date) -> Option<&Day> {
        let first = self.days.first()?.day;
        let index = usize::try_from((day - first).get_days()).ok()?;
        self.days.get(index)
    }

    pub(crate) fn has_night(&self, day: Date) -> bool {
        self.day(day).is_some_and(Day::has_night)
    }

    pub(crate) fn gap(&self, day: Date) -> Option<Gap> {
        let Known { today, .. } = self.known;
        let since = self.known.first_night?;
        if !self.known.has_key || day < since || day > today || self.has_night(day) {
            return None;
        }
        let is_today = day == today;
        let has_newer = match self.known.watch_until {
            Some(until) => until >= day.to_datetime(self.awake_by),
            None => !is_today,
        };
        Some(
            if has_newer && (!is_today || self.known.has_fetched_nights) {
                Gap::NotWorn
            } else {
                Gap::NotHereYet
            },
        )
    }

    /// None as well while nothing is to be said about it.
    pub(crate) fn outside(&self, measure: Measure, day: Date) -> Option<Side> {
        let is_hidden = self.is_hidden(day) && measure != Measure::Load;
        let day = self.day(day).filter(|_| !is_hidden)?;
        day.reading(measure).outside()
    }

    /// Whether nothing is said about the values of `day` yet.
    pub(crate) fn is_hidden(&self, day: Date) -> bool {
        self.known.is_check_in_open && day == self.known.today
    }

    pub(crate) fn point(&self, measure: Measure, day: Date) -> Point {
        let reading = self.day(day).map(|d| *d.reading(measure));
        let reading = reading.unwrap_or_default();
        Point {
            day,
            value: reading.value,
            normal: reading.normal,
            outside: self.outside(measure, day),
            gap: self.gap(day).filter(|_| measure != Measure::Load),
            short: None,
        }
    }

    pub(crate) fn points(&self, measure: Measure, from: Date, to: Date) -> Vec<Point> {
        days(from, to).map(|day| self.point(measure, day)).collect()
    }

    pub(crate) fn judged(&self, measure: Measure, day: Date) -> Judged {
        let reading = self.day(day).map(|d| *d.reading(measure));
        let Reading {
            value,
            normal,
            usual,
        } = reading.unwrap_or_default();
        let usual = usual.map(|usual| measure.round(usual));
        let streak = self.streaks(measure, day).pop();
        Judged {
            measure,
            day,
            value,
            normal,
            gauge: Gauge::new(measure, value, normal),
            off: value.zip(usual).map(|(value, usual)| value - usual),
            usual,
            streak: streak.filter(|streak| streak.last == day),
        }
    }

    /// Every time outside as it was on `until`, the oldest first.
    pub(crate) fn streaks(&self, measure: Measure, until: Date) -> Vec<Streak> {
        let mut streaks: Vec<Streak> = Vec::new();
        let mut is_on = false;
        let mut missing = 0;
        for Day { day, readings, .. } in self.days.iter().take_while(|d| d.day <= until) {
            if readings[measure as usize].value.is_none() {
                missing += 1;
                continue;
            }
            let goes_on = is_on && missing <= LONGEST_GAP;
            missing = 0;
            let side = self.outside(measure, *day);
            is_on = side.is_some();
            let Some(side) = side else { continue };
            match streaks.last_mut() {
                Some(streak) if goes_on && streak.side == side => {
                    streak.days += 1;
                    streak.last = *day;
                }
                _ => streaks.push(Streak {
                    side,
                    days: 1,
                    first: *day,
                    last: *day,
                }),
            }
        }
        streaks
    }

    /// The last day up to `day` with a value.
    pub(crate) fn last_with(&self, measure: Measure, day: Date) -> Option<Date> {
        let mut days = self.days.iter().rev().filter(|d| d.day <= day);
        days.find(|d| d.reading(measure).value.is_some())
            .map(|d| d.day)
    }
}

pub(crate) fn days(from: Date, to: Date) -> impl Iterator<Item = Date> {
    from.series(1.day()).take_while(move |day| *day <= to)
}

pub(crate) fn before(day: Date, days: i32) -> Date {
    day.saturating_sub(days.days())
}

pub(crate) fn monday_of(day: Date) -> Date {
    before(day, i32::from(day.weekday().to_monday_zero_offset()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, ago, hrv, known, night, only};

    #[test]
    fn a_value_is_outside_only_past_its_ends() {
        for (value, side) in [
            (51.0, Some(Side::Low)),
            (52.0, None),
            (68.0, None),
            (69.0, Some(Side::High)),
        ] {
            assert_eq!(hrv(value).outside(), side, "{value}");
        }
        let unknown = Reading {
            normal: None,
            ..hrv(20.0)
        };
        assert_eq!(unknown.outside(), None);
    }

    #[test]
    fn days_in_a_row_skip_gaps_of_up_to_three() {
        // From the oldest to today: l low, h high, i inside, . without a value.
        for (days, expected) in [
            ("i", None),
            ("il", Some((Side::Low, 1, 0))),
            ("illl", Some((Side::Low, 3, 2))),
            ("lil", Some((Side::Low, 1, 0))),
            ("hhl", Some((Side::Low, 1, 0))),
            ("illhh", Some((Side::High, 2, 1))),
            ("il.l", Some((Side::Low, 2, 2))),
            ("il...l", Some((Side::Low, 2, 4))),
            ("il....l", Some((Side::Low, 1, 0))),
            ("il...l...l", Some((Side::Low, 3, 8))),
            ("i...l", Some((Side::Low, 1, 0))),
            // Today is not here yet.
            ("ill.", None),
        ] {
            let last = days.len() as i32 - 1;
            let values = days.chars().zip(0..).filter_map(|(day, n)| {
                let value = match day {
                    'l' => 40.0,
                    'h' => 80.0,
                    'i' => 60.0,
                    _ => return None,
                };
                Some((last - n, hrv(value)))
            });
            let history = only(Measure::Hrv, values.collect());
            let streak = history.judged(Measure::Hrv, TODAY).streak;
            let found = streak.map(|s| (s.side, s.days, (TODAY - s.first).get_days()));
            assert_eq!(found, expected, "{days}");
        }
    }

    #[test]
    fn a_past_day_counts_the_days_up_to_it() {
        // Inside, low for three days with a gap, inside, low.
        let values = [
            (6, 60.0),
            (5, 40.0),
            (4, 40.0),
            (2, 40.0),
            (1, 60.0),
            (0, 40.0),
        ];
        let values = values.map(|(days, value)| (days, hrv(value)));
        let history = only(Measure::Hrv, values.into());
        for (days_ago, expected) in [
            (6, None),
            (5, Some((1, ago(5)))),
            (4, Some((2, ago(5)))),
            (3, None),
            (2, Some((3, ago(5)))),
            (1, None),
            (0, Some((1, TODAY))),
        ] {
            let streak = history.judged(Measure::Hrv, ago(days_ago)).streak;
            assert_eq!(streak.map(|s| (s.days, s.first)), expected, "{days_ago}");
        }
    }

    #[test]
    fn each_day_is_judged_by_the_range_it_had() {
        let of = |low| Reading {
            normal: Some(crate::Range {
                low: Some(low),
                high: None,
            }),
            ..hrv(50.0)
        };
        let history = only(
            Measure::Hrv,
            vec![(2, of(51.0)), (1, of(50.0)), (0, of(52.0))],
        );
        let points = history.points(Measure::Hrv, ago(2), TODAY);
        let outside: Vec<_> = points.iter().map(|p| p.outside.is_some()).collect();
        assert_eq!(outside, [true, false, true]);
    }

    #[test]
    fn nothing_is_said_about_today_before_its_check_in() {
        let mut history = only(Measure::Hrv, vec![(1, hrv(40.0)), (0, hrv(40.0))]);
        history.known.is_check_in_open = true;
        let today = history.judged(Measure::Hrv, TODAY);
        assert_eq!((today.value, today.streak), (Some(40.0), None));
        assert_eq!(history.point(Measure::Hrv, TODAY).outside, None);
        let yesterday = history.judged(Measure::Hrv, ago(1));
        assert_eq!(yesterday.streak.map(|s| s.days), Some(1));
    }

    #[test]
    fn a_usual_is_rounded_before_it_is_compared() {
        let reading = Reading {
            usual: Some(60.5),
            ..hrv(44.0)
        };
        let judged = only(Measure::Hrv, vec![(0, reading)]).judged(Measure::Hrv, TODAY);
        assert_eq!((judged.usual, judged.off), (Some(61.0), Some(-17.0)));
    }

    #[test]
    fn a_missing_night_is_not_here_yet_or_the_watch_was_not_worn() {
        let at = |day: Date, hour, minute| Some(day.at(hour, minute, 0, 0));
        // The nights end at 6:00 and at 8:00 by turns, so 8:00 is the late end of the usual.
        let nights = |count: i32| {
            let nights = (1..=count).rev();
            nights
                .map(|n| night(ago(n), 23, if n % 2 == 0 { 6 } else { 8 }, 420))
                .collect::<Vec<_>>()
        };
        let not_yet = Some(Gap::NotHereYet);
        let not_worn = Some(Gap::NotWorn);
        for (count, watch_until, has_fetched, expected) in [
            (14, at(ago(1), 22, 40), true, not_yet),
            (14, at(TODAY, 7, 59), true, not_yet),
            (14, at(TODAY, 8, 0), true, not_worn),
            (14, at(TODAY, 9, 4), true, not_worn),
            // Garmin gave the day, but not the night.
            (14, at(TODAY, 9, 4), false, not_yet),
            // Too few nights.
            (13, at(TODAY, 9, 59), true, not_yet),
            (13, at(TODAY, 10, 0), true, not_worn),
            (14, None, true, not_yet),
        ] {
            let known = Known {
                watch_until,
                has_fetched_nights: has_fetched,
                ..known(TODAY)
            };
            let values = (1..15).map(|n| (n, hrv(60.0))).collect();
            let days = only(Measure::Hrv, values).days;
            let history = History::new(known, days, nights(count));
            assert_eq!(history.gap(TODAY), expected, "{count} {watch_until:?}");
            assert_eq!(history.gap(ago(1)), None);
            assert_eq!(history.gap(ago(-1)), None);
        }
    }

    #[test]
    fn older_nights_are_missing_for_the_same_reasons() {
        let mut history = only(Measure::Hrv, vec![(5, hrv(60.0)), (3, hrv(60.0))]);
        history.known.watch_until = Some(ago(2).at(8, 0, 0, 0));
        let gaps: Vec<_> = (0..7).map(|n| history.gap(ago(n))).collect();
        let (not_yet, not_worn) = (Some(Gap::NotHereYet), Some(Gap::NotWorn));
        // With too few nights before, a night is there by 10:00.
        let expected = [not_yet, not_yet, not_yet, None, not_worn, None, None];
        assert_eq!(gaps, expected);
        history.known.has_key = false;
        assert_eq!(history.gap(ago(4)), None);
    }
}
