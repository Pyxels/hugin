//! The morning after: the average of a value by the hardest workout of the day before.

use jiff::civil::Date;

use crate::history::before;
use crate::{Effort, Gauge, History, Measure, average};

/// A kind of workout with fewer mornings says nothing yet.
const NEEDS: usize = 7;
const MONTHS: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct After {
    pub effort: Effort,
    pub mornings: u32,
    pub average: f64,
    /// Against what is normal now.
    pub gauge: Option<Gauge>,
}

/// The first day of three months that end with `until`.
pub(crate) fn three_months(until: Date) -> Date {
    use jiff::ToSpan;
    before(until.saturating_sub(MONTHS.months()), -1)
}

/// The kinds of the last three months that have enough mornings, from rest to long. Empty for the
/// load, which is no value of the morning.
pub(crate) fn mornings_after(history: &History, measure: Measure, until: Date) -> Vec<After> {
    if measure == Measure::Load {
        return Vec::new();
    }
    let first = three_months(until);
    let normal = history
        .last_with(measure, until)
        .and_then(|day| history.judged(measure, day).normal);
    let kinds = [Effort::Rest, Effort::Easy, Effort::Hard, Effort::Long];
    let of_kind = |effort| {
        let mornings = history.days.iter();
        let mornings = mornings.filter(|day| (first..=until).contains(&day.day));
        let mornings = mornings.filter(|day| {
            let evening = history.day(before(day.day, 1));
            evening.is_some_and(|evening| evening.effort == Some(effort))
        });
        let values = mornings.filter_map(|day| day.reading(measure).value);
        let values: Vec<_> = values.collect();
        let mornings = values.len();
        let average = measure.round(average(values)?);
        (mornings >= NEEDS).then(|| After {
            effort,
            mornings: mornings as u32,
            average,
            gauge: Gauge::new(measure, Some(average), normal),
        })
    };
    kinds.into_iter().filter_map(of_kind).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, ago, hrv, only};

    #[test]
    fn a_kind_needs_seven_mornings_of_the_last_three_months() {
        // Days ago of the first of some mornings in a row, how many, the day before and the value.
        let set = |runs: &[(i32, i32, Option<Effort>, f64)]| {
            let mornings = runs.iter().flat_map(|(first, count, _, value)| {
                (0..*count).map(move |n| (first - n, hrv(*value)))
            });
            let mut readings: Vec<_> = mornings.collect();
            readings.push((120, hrv(10.0)));
            let mut history = only(Measure::Hrv, readings);
            for (first, count, effort, _) in runs {
                for n in 0..*count {
                    let evening = ago(first - n + 1);
                    let day = history.days.iter_mut().find(|d| d.day == evening);
                    day.unwrap().effort = *effort;
                }
            }
            let found = mornings_after(&history, Measure::Hrv, TODAY).into_iter();
            found
                .map(|after| (after.effort, after.mornings, after.average))
                .collect::<Vec<_>>()
        };
        let (easy, hard, rest) = (Some(Effort::Easy), Some(Effort::Hard), Some(Effort::Rest));
        assert_eq!(set(&[(6, 7, easy, 59.0)]), [(Effort::Easy, 7, 59.0)]);
        assert_eq!(set(&[(5, 6, easy, 59.0)]), []);
        assert_eq!(set(&[(6, 7, None, 59.0)]), []);
        let found = set(&[
            (40, 6, hard, 50.0),
            (30, 2, hard, 58.0),
            (20, 9, rest, 60.0),
        ]);
        assert_eq!(found, [(Effort::Rest, 9, 60.0), (Effort::Hard, 8, 52.0)]);
        // From 5 December on, 89 days ago.
        assert_eq!(set(&[(89, 7, easy, 59.0)]).len(), 1);
        assert_eq!(set(&[(90, 7, easy, 59.0)]), []);
    }
}
