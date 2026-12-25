//! One night: its stages and its times against those of the nights before.

use jiff::civil::{Date, DateTime, Time};

use crate::chart::Scale;
use crate::history::{before, days};
use crate::needed::sleep_needed;
use crate::{Gauge, History, SleepNeeded, median, quantile};

/// Normal is where the middle 80 % lie.
const LOWER: f64 = 0.1;
const UPPER: f64 = 0.9;
const DAYS: i32 = 28;
const NEEDS: usize = 14;

/// How many nights are drawn.
const DRAWN: i32 = 14;

/// How much of a bar its longest part takes, so that the mark at its end stays inside.
const FILLED: f64 = 0.95;

const NOON: Time = Time::constant(12, 0, 0, 0);
const DAY_MINUTES: i64 = 24 * 60;

/// In minutes, as Garmin gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Night {
    /// Of waking up.
    pub day: Date,
    /// The start and end on the local clock.
    pub times: Option<(DateTime, DateTime)>,
    /// Without naps.
    pub asleep: i64,
    /// Of naps on that day.
    pub nap: Option<i64>,
    pub deep: Option<i64>,
    pub light: Option<i64>,
    pub rem: Option<i64>,
    pub awake: Option<i64>,
    pub score: Option<i64>,
    pub needed: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Deep,
    Light,
    Rem,
    Awake,
}

impl Night {
    /// Less than needed with the naps, below 0 for more. None without a need.
    pub fn short(&self) -> Option<i64> {
        Some(self.needed? - self.asleep - self.nap.unwrap_or(0))
    }

    fn stage(&self, stage: Stage) -> Option<i64> {
        match stage {
            Stage::Deep => self.deep,
            Stage::Light => self.light,
            Stage::Rem => self.rem,
            Stage::Awake => self.awake,
        }
    }

    pub fn bar(&self) -> NightBar {
        let nap = self.nap.unwrap_or(0);
        let longest = (self.asleep + nap).max(self.needed.unwrap_or(0));
        let share = |minutes: i64| FILLED * minutes as f64 / longest.max(1) as f64;
        NightBar {
            asleep: share(self.asleep),
            deep: self.deep.map(share),
            light: self.light.map(share),
            rem: self.rem.map(share),
            nap: self.nap.map(share),
            needed: self.needed.map(share),
        }
    }
}

/// The parts of a night on one bar, from 0 to 1, and the mark of the sleep needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightBar {
    pub asleep: f64,
    pub deep: Option<f64>,
    pub light: Option<f64>,
    pub rem: Option<f64>,
    pub nap: Option<f64>,
    pub needed: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct NightPage {
    pub night: Night,
    /// Those Garmin gave.
    pub stages: Vec<StageRow>,
    /// None without the times of this night.
    pub bed_times: Option<BedTimes>,
    /// As of this night.
    pub sleep_needed: Option<SleepNeeded>,
    pub before: Option<Date>,
    pub after: Option<Date>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageRow {
    pub stage: Stage,
    pub minutes: i64,
    /// None with too few nights before.
    pub gauge: Option<Gauge>,
}

/// The nights up to this one from the earliest time, 0, to the latest, 1.
#[derive(Debug, PartialEq)]
pub struct BedTimes {
    pub started: Time,
    pub ended: Time,
    /// How many minutes later to bed than usual, below 0 for earlier. None with too few nights.
    pub later: Option<i64>,
    pub bed: Option<Middle>,
    pub wake: Option<Middle>,
    pub bars: Vec<BedBar>,
}

/// Where the middle 80 % of the nights before lie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Middle {
    pub from: Time,
    pub to: Time,
    pub from_share: f64,
    pub to_share: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedBar {
    pub day: Date,
    /// The shares of its start and its end. None without the night.
    pub shares: Option<(f64, f64)>,
}

impl History {
    pub(crate) fn night(&self, day: Date) -> Option<&Night> {
        let nights = &self.nights;
        let index = nights.binary_search_by_key(&day, |night| night.day).ok()?;
        Some(&nights[index])
    }
}

/// The night to `day`. None if there is none.
pub fn night(history: &History, day: Date) -> Option<NightPage> {
    let night = *history.night(day)?;
    let of_stage = |stage| {
        let minutes = night.stage(stage)?;
        let others = nights_before(&history.nights, day);
        let normal = middle(others.filter_map(|n| n.stage(stage)));
        let gauge = |(low, high)| Gauge::between(Some(minutes as f64), low, high);
        Some(StageRow {
            stage,
            minutes,
            gauge: normal.map(gauge),
        })
    };
    let stages = [Stage::Deep, Stage::Light, Stage::Rem, Stage::Awake];
    let days = || history.nights.iter().map(|night| night.day);
    Some(NightPage {
        stages: stages.into_iter().filter_map(of_stage).collect(),
        bed_times: bed_times(history, &night),
        sleep_needed: sleep_needed(history, day),
        before: days().rfind(|other| *other < day),
        after: days().find(|other| *other > day),
        night,
    })
}

fn bed_times(history: &History, night: &Night) -> Option<BedTimes> {
    let (started, ended) = night.times?;
    let nights = || nights_before(&history.nights, night.day);
    let (beds, wakes) = (|| nights().filter_map(bed), || nights().filter_map(wake));
    let (normal_bed, normal_wake) = (middle(beds()), middle(wakes()));
    let usual = median(&beds().map(|bed| bed as f64).collect::<Vec<_>>());
    let usual = usual.filter(|_| normal_bed.is_some());
    let drawn = days(before(night.day, DRAWN - 1), night.day);
    let drawn = drawn.map(|day| {
        let times = history.night(day).and_then(|n| bed(n).zip(wake(n)));
        (day, times.map(|(from, to)| (from as f64, to as f64)))
    });
    let drawn: Vec<_> = drawn.collect();
    let times = drawn.iter().filter_map(|(_, times)| *times);
    let ends = times.chain(normal_bed).chain(normal_wake);
    let scale = Scale::of(ends.flat_map(|(from, to)| [from, to]))?;
    let middle = |(from, to): (f64, f64)| Middle {
        from: time_of(from),
        to: time_of(to),
        from_share: scale.share(from),
        to_share: scale.share(to),
    };
    Some(BedTimes {
        started: started.time(),
        ended: ended.time(),
        later: usual
            .zip(bed(night))
            .map(|(usual, bed)| bed - usual.round() as i64),
        bed: normal_bed.map(middle),
        wake: normal_wake.map(middle),
        bars: drawn
            .into_iter()
            .map(|(day, times)| BedBar {
                day,
                shares: times.map(|(from, to)| (scale.share(from), scale.share(to))),
            })
            .collect(),
    })
}

/// Those of the 28 days before.
fn nights_before(nights: &[Night], day: Date) -> impl Iterator<Item = &Night> {
    let days = before(day, DAYS)..day;
    nights.iter().filter(move |night| days.contains(&night.day))
}

/// None with fewer than 14 values.
fn middle(values: impl Iterator<Item = i64>) -> Option<(f64, f64)> {
    let values: Vec<_> = values.map(|value| value as f64).collect();
    if values.len() < NEEDS {
        return None;
    }
    quantile(&values, LOWER).zip(quantile(&values, UPPER))
}

/// In minutes since noon of the day before, for midnight lies between them.
fn bed(night: &Night) -> Option<i64> {
    Some(since_noon(night, night.times?.0))
}

fn wake(night: &Night) -> Option<i64> {
    Some(since_noon(night, night.times?.1))
}

fn since_noon(night: &Night, at: DateTime) -> i64 {
    let noon = before(night.day, 1).to_datetime(NOON);
    at.duration_since(noon).as_mins()
}

fn time_of(since_noon: f64) -> Time {
    let minutes = (since_noon.round() as i64 + DAY_MINUTES / 2).rem_euclid(DAY_MINUTES);
    Time::constant((minutes / 60) as i8, (minutes % 60) as i8, 0, 0)
}

/// The median of the nights before `today`. None with too few of them.
pub(crate) fn usual_wake_time(nights: &[Night], today: Date) -> Option<Time> {
    let wakes = nights_before(nights, today).filter_map(wake);
    let wakes: Vec<_> = wakes.map(|minutes| minutes as f64).collect();
    let usual = median(&wakes).filter(|_| wakes.len() >= NEEDS)?;
    Some(time_of(usual))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Measure;
    use crate::fixture::{TODAY, ago, hrv, night as made, only};

    fn with(nights: Vec<Night>) -> History {
        let mut history = only(Measure::Hrv, vec![(0, hrv(60.0))]);
        history.nights = nights;
        history
    }

    /// `count` nights before today, whose deep sleep and start grow by a minute each.
    fn growing(count: i32) -> History {
        let mut nights: Vec<_> = (1..=count)
            .rev()
            .map(|n| {
                let step = i64::from(count - n);
                let day = ago(n);
                let started = before(day, 1).at(23, 50, 0, 0);
                Night {
                    deep: Some(60 + step),
                    times: Some((
                        started.saturating_add(jiff::Span::new().minutes(step)),
                        day.at(7, 0, 0, 0),
                    )),
                    ..made(day, 23, 7, 420)
                }
            })
            .collect();
        nights.push(Night {
            deep: Some(62),
            times: Some((TODAY.at(1, 30, 0, 0), TODAY.at(8, 0, 0, 0))),
            ..made(TODAY, 1, 8, 390)
        });
        with(nights)
    }

    #[test]
    fn normal_is_the_middle_80_percent_of_at_least_14_nights() {
        let bed = |count| {
            let page = night(&growing(count), TODAY).unwrap();
            assert_eq!(page.stages.len(), 1, "those Garmin gave");
            let times = page.bed_times.unwrap();
            let has_gauge = page.stages[0].gauge.is_some();
            assert_eq!(has_gauge, times.bed.is_some());
            times.bed.map(|bed| (bed.from, bed.to, times.later))
        };
        let time = |hour, minute| Time::constant(hour, minute, 0, 0);
        assert_eq!(bed(13), None);
        // 23:50 to 0:03: 1.3 and 11.7 minutes into them.
        assert_eq!(bed(14), Some((time(23, 51), time(0, 2), Some(93))));
        // 23:50 to 0:17 of 28 nights, and older ones do not count.
        assert_eq!(bed(28), Some((time(23, 53), time(0, 14), Some(86))));
        assert_eq!(bed(38), Some((time(0, 3), time(0, 24), Some(76))));
    }

    #[test]
    fn a_stage_lies_on_its_gauge() {
        // 60 to 80 minutes, of which 62 and 78 are the ends.
        let page = night(&growing(21), TODAY).unwrap();
        let gauge = page.stages[0].gauge.unwrap();
        assert_eq!((gauge.from, gauge.to, gauge.at), (0.25, 0.75, Some(0.25)));
    }

    #[test]
    fn the_chart_has_14_nights_from_the_earliest_to_the_latest_time() {
        let mut nights = vec![made(ago(13), 22, 6, 420), made(ago(3), 23, 7, 420)];
        nights.push(made(TODAY, 0, 8, 420));
        let page = night(&with(nights), TODAY).unwrap();
        assert_eq!((page.before, page.after), (Some(ago(3)), None));
        let times = page.bed_times.unwrap();
        assert_eq!((times.later, times.bed, times.bars.len()), (None, None, 14));
        let shares = |index: usize| times.bars[index].shares;
        assert_eq!(shares(0), Some((0.0, 0.8)));
        assert_eq!(shares(10), Some((0.1, 0.9)));
        assert_eq!(shares(12), None);
        assert_eq!(shares(13), Some((0.2, 1.0)));
    }

    #[test]
    fn a_night_is_short_with_its_nap() {
        let night = Night {
            nap: Some(25),
            needed: Some(470),
            ..made(TODAY, 0, 7, 340)
        };
        let page = super::night(&with(vec![night]), TODAY).unwrap();
        assert_eq!(page.night.short(), Some(105));
        assert_eq!(page.night.bar().needed, Some(0.95));
        assert_eq!(super::night(&with(vec![night]), ago(1)), None);
    }
}
