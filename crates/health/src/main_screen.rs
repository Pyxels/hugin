//! The main screen of Health: this morning against what is normal.

use jiff::civil::{Date, DateTime};

use crate::chart::Scale;
use crate::history::before;
use crate::needed::sleep_needed;
use crate::{Gap, Growth, History, Judged, Known, Measure, Point, Side, SleepNeeded};

/// How many days every row shows.
const DAYS: i32 = 14;

/// In the first nights nothing is normal yet.
const LEARNING_NIGHTS: u32 = 14;

/// From so many rows on it is marked where the first one began.
const MARKED_ROWS: usize = 3;

const YEAR: i32 = 365;

const NOON: i8 = 12;

/// Those with a place of their own, in the order of the lines. The score shows only outside.
const ALWAYS: [Measure; 4] = [
    Measure::Sleep,
    Measure::Hrv,
    Measure::RestingHeartRate,
    Measure::BodyBattery,
];

#[derive(Debug, PartialEq)]
pub struct Main {
    /// The day the values are of: today, or while last night is missing the last one with a night.
    pub day: Date,
    /// Why there is no last night.
    pub missing: Option<Gap>,
    pub values: Values,
    /// None without a night in the last seven.
    pub sleep_needed: Option<SleepNeeded>,
    /// None in the first 28 days, and when it is one of the rows outside.
    pub load: Option<Row>,
    pub growth: Option<Growth>,
}

#[derive(Debug, PartialEq)]
pub enum Values {
    /// Always the same four, while the check-in is on offer. Nothing says how they are.
    Open(Vec<Judged>),
    /// The first nights, with dots and no ranges.
    Learning {
        nights: u32,
        of: u32,
        rows: Vec<Dots>,
    },
    /// The watch was not worn, so the four are empty.
    NotWorn {
        rows: Vec<Judged>,
        /// None if there is no night before.
        before: Option<Before>,
    },
    Judged {
        /// In the order of [`Measure::ALL`].
        outside: Vec<Row>,
        inside: Vec<Judged>,
        /// Where the first of three rows and more began, if that is one of their days.
        began: Option<Date>,
    },
}

/// A value with where those of the last 14 days lie between their ends, from 0 to 1.
#[derive(Debug, PartialEq)]
pub struct Dots {
    pub judged: Judged,
    pub dots: Vec<f64>,
}

/// How the last morning with a night was.
#[derive(Debug, PartialEq)]
pub struct Before {
    pub day: Date,
    /// Empty if all was normal.
    pub outside: Vec<(Measure, Side)>,
}

/// A value with its last 14 days.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub judged: Judged,
    pub points: Vec<Point>,
    pub scale: Option<Scale>,
}

/// The first day a history needs for [`main_screen`]: a value can be outside for a long time.
pub fn main_needs_from(known: &Known) -> Date {
    before(known.last_night.unwrap_or(known.today), YEAR)
}

/// None before the first night.
pub fn main_screen(history: &History) -> Option<Main> {
    let known = history.known;
    let until = history.known.until();
    let last = known.last_night?;
    let missing = history.gap(until);
    let day = if missing == Some(Gap::NotWorn) {
        until
    } else {
        last
    };
    let load = history.row(Measure::Load, until);
    let is_load_outside = load.judged.streak.is_some();
    let always = || ALWAYS.map(|measure| history.judged(measure, day)).into();
    let is_judged =
        !known.is_check_in_open && known.nights > LEARNING_NIGHTS && missing != Some(Gap::NotWorn);
    let values = if known.nights <= LEARNING_NIGHTS && missing != Some(Gap::NotWorn) {
        Values::Learning {
            nights: known.nights,
            of: LEARNING_NIGHTS,
            rows: ALWAYS
                .map(|measure| history.row(measure, day).into_dots())
                .into(),
        }
    } else if missing == Some(Gap::NotWorn) {
        Values::NotWorn {
            rows: always(),
            before: (!known.is_check_in_open).then_some(last).map(|day| Before {
                day,
                outside: history.all_outside(day),
            }),
        }
    } else if known.is_check_in_open {
        let open = |judged: Judged| Judged {
            streak: None,
            ..judged
        };
        Values::Open(always().into_iter().map(open).collect())
    } else {
        let rows = Measure::ALL.map(|measure| {
            let day = if measure == Measure::Load { until } else { day };
            history.judged(measure, day)
        });
        let outside = rows.iter().filter(|judged| judged.streak.is_some());
        let outside: Vec<_> = outside.map(|j| history.row(j.measure, j.day)).collect();
        let first = outside.iter().filter_map(|row| row.judged.streak);
        let first = first.map(|streak| streak.first).min();
        Values::Judged {
            began: first
                .filter(|first| outside.len() >= MARKED_ROWS && *first >= before(until, DAYS - 1)),
            inside: always()
                .into_iter()
                .filter(|judged: &Judged| judged.streak.is_none())
                .collect(),
            outside,
        }
    };
    Some(Main {
        day,
        missing,
        values,
        sleep_needed: sleep_needed(history, until),
        growth: history.day(until).and_then(|day| day.growth),
        load: Some(load)
            .filter(|load| load.judged.value.is_some() && !(is_judged && is_load_outside)),
    })
}

impl History {
    /// The value of `day` with the 14 days all rows have.
    pub(crate) fn row(&self, measure: Measure, day: Date) -> Row {
        let until = self.known.until();
        let points = self.points(measure, before(until, DAYS - 1), until);
        Row {
            judged: self.judged(measure, day),
            scale: Scale::of_points(&points),
            points,
        }
    }

    /// All values of the morning of `day` that are outside.
    pub(crate) fn all_outside(&self, day: Date) -> Vec<(Measure, Side)> {
        let of_morning = Measure::ALL.into_iter().filter(|m| *m != Measure::Load);
        of_morning
            .filter_map(|measure| Some((measure, self.outside(measure, day)?)))
            .collect()
    }
}

impl Row {
    fn into_dots(self) -> Dots {
        let values = || self.points.iter().filter_map(|point| point.value);
        let share = |scale: Scale, value| match scale.high - scale.low {
            0.0 => 0.5,
            _ => scale.share(value),
        };
        Dots {
            dots: Scale::of(values())
                .map(|scale| values().map(|value| share(scale, value)).collect())
                .unwrap_or_default(),
            judged: Judged {
                normal: None,
                gauge: None,
                streak: None,
                ..self.judged
            },
        }
    }
}

/// Whether the Body Battery of now is shown: from noon on, or after a workout.
pub fn body_battery_shows(now: DateTime, today: Date, has_worked_out: bool) -> bool {
    now.date() > today || now.hour() >= NOON || has_worked_out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, ago, from, hrv, known, only};
    use crate::{Range, Reading};

    fn load(value: f64) -> Reading {
        Reading {
            value: Some(value),
            normal: Some(Range {
                low: None,
                high: Some(1.3),
            }),
            usual: None,
        }
    }

    /// 21 normal days up to today, then changed.
    fn normal(change: impl Fn(&mut crate::Day, i32)) -> History {
        let mut history = only(Measure::Hrv, (0..21).map(|n| (n, hrv(60.0))).collect());
        for (day, days_ago) in history.days.iter_mut().zip((0..21).rev()) {
            for (measure, reading) in [
                (Measure::Load, load(1.0)),
                (Measure::Sleep, from(360.0, 420.0)),
                (Measure::SleepScore, from(60.0, 80.0)),
                (Measure::BodyBattery, from(50.0, 80.0)),
                (Measure::RestingHeartRate, load(1.0)),
            ] {
                day.readings[measure as usize] = reading;
            }
            change(day, days_ago);
        }
        history.known = Known {
            first_night: Some(ago(20)),
            ..known(TODAY)
        };
        history
    }

    fn judged(history: &History) -> (Vec<Measure>, Vec<Measure>, Option<Date>) {
        let Values::Judged {
            outside,
            inside,
            began,
        } = main_screen(history).unwrap().values
        else {
            panic!("not judged");
        };
        let outside = outside.iter().map(|row| row.judged.measure).collect();
        (outside, inside.iter().map(|j| j.measure).collect(), began)
    }

    #[test]
    fn what_is_outside_leaves_the_line_and_the_lower_card() {
        let history = normal(|_, _| ());
        assert_eq!(judged(&history), (vec![], ALWAYS.to_vec(), None));
        assert!(main_screen(&history).unwrap().load.is_some());

        let two = normal(|day, ago| {
            if ago < 2 {
                day.readings[Measure::SleepScore as usize] = from(60.0, 59.0);
                day.readings[Measure::Hrv as usize] = hrv(51.0);
            }
        });
        let (outside, inside, began) = judged(&two);
        assert_eq!(outside, [Measure::Hrv, Measure::SleepScore]);
        let rest = [
            Measure::Sleep,
            Measure::RestingHeartRate,
            Measure::BodyBattery,
        ];
        assert_eq!((inside, began), (rest.to_vec(), None));

        for (days, expected) in [(5, Some(ago(4))), (14, Some(ago(13))), (15, None)] {
            let three = normal(|day, ago| {
                if ago < days {
                    day.readings[Measure::Load as usize] = load(1.31);
                }
                if ago < 2 {
                    day.readings[Measure::Hrv as usize] = hrv(51.0);
                    day.readings[Measure::Sleep as usize] = from(360.0, 359.0);
                }
            });
            let (outside, _, began) = judged(&three);
            assert_eq!(outside, [Measure::Load, Measure::Hrv, Measure::Sleep]);
            assert_eq!(began, expected, "{days}");
            assert_eq!(main_screen(&three).unwrap().load, None);
        }
    }

    #[test]
    fn an_open_check_in_shows_the_same_four_without_a_word() {
        let mut history = normal(|day, ago| {
            if ago < 3 {
                day.readings[Measure::Hrv as usize] = hrv(44.0);
                day.readings[Measure::Load as usize] = load(1.6);
            }
        });
        history.known.is_check_in_open = true;
        // Also of yesterday, while last night is not here yet.
        for is_here in [true, false] {
            if !is_here {
                let today = history.days.last_mut().unwrap();
                today.readings[1..].fill(Reading::default());
                history.known.last_night = Some(ago(1));
                history.known.watch_until = Some(ago(1).at(22, 0, 0, 0));
            }
            let main = main_screen(&history).unwrap();
            assert_eq!(main.missing.is_none(), is_here);
            assert_eq!(main.day, ago(i32::from(!is_here)));
            assert!(main.load.is_some());
            let Values::Open(rows) = main.values else {
                panic!("not open");
            };
            let measures: Vec<_> = rows.iter().map(|row| row.measure).collect();
            assert_eq!(measures, ALWAYS);
            assert!(rows.iter().all(|row| row.streak.is_none()));
            assert_eq!((rows[1].value, rows[1].day), (Some(44.0), main.day));
        }
    }

    #[test]
    fn a_missing_night_shows_the_day_before_or_nothing() {
        let mut history = normal(|day, ago| {
            if ago == 0 {
                day.readings[1..].fill(Reading::default());
            } else if ago < 3 {
                day.readings[Measure::Hrv as usize] = hrv(44.0);
            }
        });
        history.known.last_night = Some(ago(1));
        history.known.watch_until = Some(TODAY.at(6, 0, 0, 0));
        let main = main_screen(&history).unwrap();
        assert_eq!((main.day, main.missing), (ago(1), Some(Gap::NotHereYet)));
        assert_eq!(judged(&history).0, [Measure::Hrv]);

        history.known.watch_until = Some(TODAY.at(11, 0, 0, 0));
        let main = main_screen(&history).unwrap();
        assert_eq!(main.day, TODAY);
        let Values::NotWorn { rows, before } = main.values else {
            panic!("worn");
        };
        assert!(rows.iter().all(|row| row.value.is_none()));
        let before = before.unwrap();
        assert_eq!(before.outside, [(Measure::Hrv, Side::Low)]);
        assert_eq!(before.day, ago(1));

        // A key that is gone: all of it is as of the last day.
        history.known.has_key = false;
        let main = main_screen(&history).unwrap();
        assert_eq!((main.day, main.missing), (ago(1), None));
        assert_eq!(main.load.unwrap().judged.day, ago(1));

        // Also a load that is outside until today.
        for day in history.days.iter_mut().rev().take(5) {
            day.readings[Measure::Load as usize] = load(1.31);
        }
        let main = main_screen(&history).unwrap();
        assert_eq!(judged(&history).0, [Measure::Load, Measure::Hrv]);
        assert_eq!(main.load, None);
    }

    #[test]
    fn the_first_14_nights_have_no_ranges() {
        let mut history = normal(|day, days_ago| {
            day.readings[1] = hrv([44.0, 52.0, 60.0][days_ago.min(2) as usize]);
        });
        for (nights, is_learning) in [(1, true), (14, true), (15, false)] {
            history.known.nights = nights;
            let main = main_screen(&history).unwrap();
            match main.values {
                Values::Learning { rows, .. } => {
                    assert!(is_learning);
                    assert!(rows.iter().all(|row| row.judged.normal.is_none()));
                    assert_eq!(rows[1].judged.value, Some(44.0));
                    // All alike, and falling to the lowest.
                    assert!(rows[0].dots.iter().all(|dot| *dot == 0.5));
                    assert_eq!(rows[1].dots[11..], [1.0, 0.5, 0.0]);
                }
                _ => assert!(!is_learning),
            }
        }
        history.known.last_night = None;
        assert_eq!(main_screen(&history), None);
    }

    #[test]
    fn body_battery_shows_from_noon_or_after_a_workout() {
        for (hour, has_worked_out, shows) in
            [(11, false, false), (11, true, true), (12, false, true)]
        {
            let now = TODAY.at(hour, 59, 0, 0);
            assert_eq!(body_battery_shows(now, TODAY, has_worked_out), shows);
        }
        let night = ago(-1).at(1, 0, 0, 0);
        assert!(body_battery_shows(night, TODAY, false));
    }
}
