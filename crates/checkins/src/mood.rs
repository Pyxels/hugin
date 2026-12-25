//! How the ratings move over time, and what goes with good and bad ones.

use std::collections::{BTreeMap, HashMap};

use hugin_store::{Store, metric};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::{CheckInError, Level, Part, signal, tag, tags};

const DAYS: i32 = 28;
/// How far back the comparisons look.
const COMPARED_DAYS: i32 = 90;
const ENOUGH_SLEEP: f64 = 7.0 * 60.0;
/// The fewest days of each side.
const SIDE_NEEDS: u32 = 7;
/// The smallest difference that is shown, in tenths of a step.
const TENTHS_APART: u32 = 4;
const MOST: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Span {
    FourWeeks,
    ThreeMonths,
    Year,
}

/// A day, or a week from Monday to Sunday, with the average of its ratings from 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub first: Date,
    pub last: Date,
    pub morning: Option<f64>,
    pub evening: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct Mood {
    /// The last one has today.
    pub points: Vec<Point>,
    /// The averages of all ratings in the span.
    pub morning: Option<f64>,
    pub evening: Option<f64>,
}

/// What a rating can go with. The names are those of habits and tags.
#[derive(Debug, Clone, PartialEq)]
pub enum Topic {
    /// Seven hours or more.
    Sleep,
    /// Amber or red.
    Signal,
    Workout,
    Habit(String),
    /// A habit to avoid that happened.
    Avoided(String),
    Tag(String),
}

/// The days that say whether they had the topic. One that does not say is not among them.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub topic: Topic,
    pub days: Vec<(Date, bool)>,
}

/// An average and of how many days it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    pub average: f64,
    pub days: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub topic: Topic,
    pub with: Side,
    pub without: Side,
}

/// The ratings of each part by day.
#[derive(Default)]
struct Ratings {
    morning: BTreeMap<Date, u8>,
    evening: BTreeMap<Date, u8>,
}

impl Topic {
    /// The first check-in after it.
    fn answer(&self, day: Date) -> (Date, Part) {
        match self {
            Self::Sleep | Self::Signal => (day, Part::Morning),
            Self::Workout | Self::Habit(_) | Self::Avoided(_) => (day, Part::Evening),
            Self::Tag(_) => (day.saturating_add(1.day()), Part::Morning),
        }
    }
}

pub fn mood(store: &Store, span: Span, today: Date) -> Result<Mood, CheckInError> {
    let monday = today.saturating_sub(i32::from(today.weekday().to_monday_zero_offset()).days());
    let (first, step) = match span {
        Span::FourWeeks => (today.saturating_sub((DAYS - 1).days()), 1),
        Span::ThreeMonths => (monday.saturating_sub(12.weeks()), 7),
        Span::Year => (monday.saturating_sub(51.weeks()), 7),
    };
    let ratings = ratings(store, first, today)?;
    let average = |of: &BTreeMap<Date, u8>, first: Date, last: Date| {
        let (sum, count) = of
            .range(first..=last)
            .fold((0, 0), |(sum, count), (_, rating)| {
                (sum + u32::from(*rating), count + 1)
            });
        (count > 0).then(|| f64::from(sum) / f64::from(count))
    };
    let points = first.series(step.days()).take_while(|day| *day <= today);
    let points = points.map(|first| {
        let last = first.saturating_add((step - 1).days());
        Point {
            first,
            last,
            morning: average(&ratings.morning, first, last),
            evening: average(&ratings.evening, first, last),
        }
    });
    Ok(Mood {
        points: points.collect(),
        morning: average(&ratings.morning, first, today),
        evening: average(&ratings.evening, first, today),
    })
}

/// The days that count for the comparisons of `today`: a tag of the day before them goes with a
/// morning too.
pub fn compared_days(today: Date) -> std::ops::RangeInclusive<Date> {
    today.saturating_sub(COMPARED_DAYS.days())..=today
}

/// What goes with the ratings of the last 90 days, the largest difference first. The `habits` are
/// of the [`compared_days`].
pub fn comparisons(
    store: &Store,
    today: Date,
    habits: Vec<Group>,
) -> Result<Vec<Comparison>, CheckInError> {
    let (before, today) = compared_days(today).into_inner();
    let ratings = ratings(store, before.saturating_add(1.day()), today)?;
    let conn = store.conn();
    let sleep = metric::days(conn, metric::SLEEP_MINUTES, before, today)?;
    // Garmin's 0 means not measured, as on a day with only a nap.
    let sleep = sleep
        .into_iter()
        .filter(|(_, min)| *min > 0.0)
        .map(|(day, min)| (day, min >= ENOUGH_SLEEP));
    let mut signals = Vec::new();
    for day in ratings.morning.keys() {
        if let Some(signal) = signal(store, *day)? {
            signals.push((*day, signal.level != Level::Green));
        }
    }
    let group = |topic, days| Group { topic, days };
    let mut groups = vec![
        group(Topic::Sleep, sleep.collect()),
        group(Topic::Signal, signals),
        group(Topic::Workout, workouts(store, before, today)?),
    ];
    groups.extend(habits);
    groups.extend(tagged(store, before, today)?);
    Ok(compare(&ratings, groups))
}

/// A day without one says so only once the watch has uploaded it to its end.
fn workouts(store: &Store, from: Date, to: Date) -> Result<Vec<(Date, bool)>, CheckInError> {
    let conn = store.conn();
    let mut days: BTreeMap<_, _> = metric::complete(conn, metric::WORKOUT)?
        .map(|days| days.start.max(from)..days.end.min(to))
        .into_iter()
        .flat_map(|days| {
            days.start
                .series(1.day())
                .take_while(move |day| *day < days.end)
        })
        .map(|day| (day, false))
        .collect();
    for (day, _) in metric::days(conn, metric::WORKOUT, from, to)? {
        days.insert(day, true);
    }
    Ok(days.into_iter().collect())
}

/// The tags on offer. An evening without one says so only when it is finished, and for one of the
/// user's own from the first evening that ever had it on.
fn tagged(store: &Store, from: Date, to: Date) -> Result<Vec<Group>, CheckInError> {
    let mut stmt = store.conn().prepare(
        "SELECT day, id, finished FROM checkin
         WHERE part = ?1 AND day BETWEEN ?2 AND ?3 AND deleted_at IS NULL ORDER BY day",
    )?;
    let evenings = stmt.query_map((Part::Evening.name(), from, to), |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let evenings = evenings.collect::<rusqlite::Result<Vec<(Date, String, bool)>>>()?;
    let mut chosen = Vec::new();
    for (day, id, finished) in evenings {
        chosen.push((day, tag::chosen(store.conn(), &id)?, finished));
    }
    let mut stmt = store.conn().prepare(
        "SELECT t.tag_id, min(c.day) FROM checkin_chosen_tag t JOIN checkin c ON c.id = t.checkin_id
         WHERE t.deleted_at IS NULL AND c.deleted_at IS NULL GROUP BY t.tag_id",
    )?;
    let first = stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?)))?;
    let first = first.collect::<rusqlite::Result<HashMap<String, Date>>>()?;
    let offered = tags(store)?.into_iter().filter(|tag| !tag.hidden);
    Ok(offered
        .map(|tag| {
            let mut days: Vec<_> = chosen
                .iter()
                .map(|(day, tags, finished)| (*day, tags.contains(&tag), *finished))
                .filter(|(_, has, finished)| *has || *finished)
                .map(|(day, has, _)| (day, has))
                .collect();
            if tag.is_own() {
                let first = first.get(&tag.id);
                days.retain(|(day, _)| first.is_some_and(|first| day >= first));
            }
            Group {
                topic: Topic::Tag(tag.name),
                days,
            }
        })
        .collect())
}

fn compare(ratings: &Ratings, groups: Vec<Group>) -> Vec<Comparison> {
    let mut found: Vec<_> = groups
        .into_iter()
        .filter_map(|group| {
            // The sums and counts without and with it.
            let mut sides = [(0, 0); 2];
            for (day, has) in group.days {
                let (day, part) = group.topic.answer(day);
                let of = match part {
                    Part::Morning => &ratings.morning,
                    Part::Evening => &ratings.evening,
                };
                if let Some(rating) = of.get(&day) {
                    let (sum, count) = &mut sides[usize::from(has)];
                    *sum += u32::from(*rating);
                    *count += 1;
                }
            }
            let [without, with] = sides;
            // In whole numbers, or a difference of just the limit would be missed.
            let apart = (with.0 * without.1).abs_diff(without.0 * with.1);
            let is_shown = with.1.min(without.1) >= SIDE_NEEDS
                && apart * 10 >= TENTHS_APART * with.1 * without.1;
            let side = |(sum, days): (u32, u32)| Side {
                average: f64::from(sum) / f64::from(days),
                days,
            };
            is_shown.then(|| Comparison {
                topic: group.topic,
                with: side(with),
                without: side(without),
            })
        })
        .collect();
    let apart = |c: &Comparison| (c.with.average - c.without.average).abs();
    found.sort_by(|a, b| apart(b).total_cmp(&apart(a)));
    found.truncate(MOST);
    found
}

fn ratings(store: &Store, from: Date, to: Date) -> Result<Ratings, CheckInError> {
    let mut stmt = store.conn().prepare(
        "SELECT day, part, rating FROM checkin
         WHERE day BETWEEN ?1 AND ?2 AND rating > 0 AND deleted_at IS NULL",
    )?;
    let rows = stmt.query_map((from, to), |row| {
        Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?))
    })?;
    let mut ratings = Ratings::default();
    for row in rows {
        let (day, part, rating) = row?;
        if part == Part::Morning.name() {
            ratings.morning.insert(day, rating);
        } else {
            ratings.evening.insert(day, rating);
        }
    }
    Ok(ratings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ALCOHOL, TODAY, publish, rated, store};
    use crate::{add_tag, finish, hide_tag, set_tag};
    use jiff::civil::date;
    use uuid::Uuid;

    fn ago(days: i32) -> Date {
        TODAY.saturating_sub(days.days())
    }

    /// The rating `with` on days that had it, `without` on the others, `n` of each in turn.
    fn alternating(n: u8, with: u8, without: u8) -> (BTreeMap<Date, u8>, Vec<(Date, bool)>) {
        let days = (0..n * 2).map(|i| (ago(i.into()), i % 2 == 0));
        let days: Vec<_> = days.collect();
        let rated = days
            .iter()
            .map(|(day, has)| (*day, if *has { with } else { without }));
        (rated.collect(), days)
    }

    fn mornings(morning: BTreeMap<Date, u8>) -> Ratings {
        Ratings {
            morning,
            evening: BTreeMap::new(),
        }
    }

    fn one(ratings: &Ratings, topic: Topic, days: Vec<(Date, bool)>) -> Option<Comparison> {
        compare(ratings, vec![Group { topic, days }]).pop()
    }

    #[test]
    fn four_weeks_have_every_day_and_keep_their_gaps() {
        let store = store();
        rated(&store, TODAY, Part::Morning, 4);
        rated(&store, ago(27), Part::Evening, 2);
        rated(&store, ago(28), Part::Evening, 5);
        let mood = mood(&store, Span::FourWeeks, TODAY).unwrap();
        assert_eq!(mood.points.len(), 28);
        let shown = |i: usize| (mood.points[i].morning, mood.points[i].evening);
        assert_eq!(shown(0), (None, Some(2.0)));
        assert_eq!(shown(1), (None, None));
        assert_eq!(shown(27), (Some(4.0), None));
        assert_eq!((mood.morning, mood.evening), (Some(4.0), Some(2.0)));
    }

    #[test]
    fn weeks_average_their_days_over_the_end_of_a_year() {
        let store = store();
        let today = date(2026, 1, 6);
        // Monday to Sunday, 29 December to 4 January.
        for (day, rating) in [
            (date(2025, 12, 28), 1),
            (date(2025, 12, 31), 3),
            (date(2026, 1, 1), 4),
            (date(2026, 1, 4), 4),
        ] {
            rated(&store, day, Part::Evening, rating);
        }
        let mood = mood(&store, Span::ThreeMonths, today).unwrap();
        assert_eq!(mood.points.len(), 13);
        let week = mood.points[11];
        assert_eq!(
            (week.first, week.last),
            (date(2025, 12, 29), date(2026, 1, 4))
        );
        assert_eq!(week.evening, Some(11.0 / 3.0));
        assert_eq!(mood.points[10].evening, Some(1.0));
        assert_eq!(mood.points[12].evening, None);
        // Of all days, not of the weeks.
        assert_eq!(mood.evening, Some(3.0));
        let year = super::mood(&store, Span::Year, today).unwrap();
        assert_eq!(year.points.len(), 52);
        assert_eq!(year.evening, Some(3.0));
    }

    #[test]
    fn a_topic_goes_with_the_first_answer_after_it() {
        let (morning, days) = alternating(7, 5, 3);
        let ratings = mornings(morning);
        let sleep = one(&ratings, Topic::Sleep, days.clone()).unwrap();
        assert_eq!((sleep.with.average, sleep.without.average), (5.0, 3.0));
        assert_eq!((sleep.with.days, sleep.without.days), (7, 7));
        // It would need the evenings.
        assert_eq!(one(&ratings, Topic::Workout, days.clone()), None);
        // The mornings after are those of the other days. The one of tomorrow is not there.
        let before = days
            .iter()
            .map(|(day, has)| (day.saturating_sub(1.day()), *has));
        let tag = one(&ratings, Topic::Tag("Stress".to_owned()), before.collect()).unwrap();
        assert_eq!(tag.with.average, 5.0);
        assert_eq!(one(&ratings, Topic::Tag("Stress".to_owned()), days), None);
    }

    #[test]
    fn both_limits_hold() {
        let (morning, days) = alternating(6, 5, 1);
        assert_eq!(one(&mornings(morning), Topic::Sleep, days), None);

        // Averages of 3.4 and 3.0, then of 3.3 and 3.0.
        for (more, shown) in [(4, true), (3, false)] {
            let (mut morning, days) = alternating(10, 3, 3);
            for (day, _) in days.iter().filter(|(_, has)| *has).take(more) {
                morning.insert(*day, 4);
            }
            let found = one(&mornings(morning), Topic::Sleep, days);
            assert_eq!(found.is_some(), shown);
        }
    }

    #[test]
    fn the_largest_difference_comes_first_and_six_are_enough() {
        let mut ratings = Ratings::default();
        // Every group has 14 days of its own.
        let groups = (0..8).map(|n| {
            let days = (0..14).map(|i| (ago(n * 14 + i), i % 2 == 0));
            let days: Vec<_> = days.collect();
            for (i, (day, has)) in days.iter().enumerate() {
                // The n-th has n better days, so that the difference grows.
                let better = *has && i / 2 < n as usize;
                ratings.evening.insert(*day, if better { 4 } else { 3 });
            }
            Group {
                topic: Topic::Habit(n.to_string()),
                days,
            }
        });
        let groups: Vec<_> = groups.collect();
        let mut names: Vec<_> = compare(&ratings, groups.clone())
            .into_iter()
            .map(|found| found.topic)
            .collect();
        let expected = ["7", "6", "5", "4", "3"].map(|n| Topic::Habit(n.to_owned()));
        assert_eq!(names, expected);
        // A worse mood counts as much.
        for rating in ratings.evening.values_mut() {
            *rating = 6 - *rating;
        }
        let twice = groups.iter().chain(&groups).cloned().collect();
        names = compare(&ratings, twice)
            .into_iter()
            .map(|c| c.topic)
            .collect();
        assert_eq!(names.len(), 6);
        assert_eq!(names[0], Topic::Habit("7".to_owned()));
    }

    #[test]
    fn days_without_data_are_left_out() {
        let store = store();
        for i in 0..40 {
            let (is_long, has_night) = (i % 2 == 0, i < 30);
            rated(&store, ago(i), Part::Morning, if is_long { 5 } else { 3 });
            rated(&store, ago(i), Part::Evening, if is_long { 5 } else { 3 });
            if has_night {
                let minutes = if is_long { 420 } else { 419 };
                publish(&store, ago(i), metric::SLEEP_MINUTES, minutes);
            } else {
                // Only a nap.
                publish(&store, ago(i), metric::SLEEP_MINUTES, 0);
            }
            if is_long && has_night {
                publish(&store, ago(i), metric::WORKOUT, 30);
            }
        }
        let topics = |habits| comparisons(&store, TODAY, habits).unwrap();
        // The signal is green on all of them, and of no day it is known that it had no workout.
        let found = topics(Vec::new());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].topic, Topic::Sleep);
        assert_eq!((found[0].with.days, found[0].without.days), (15, 15));

        metric::set_complete(store.conn(), metric::WORKOUT, ago(20)..ago(1)).unwrap();
        let found = topics(Vec::new());
        assert_eq!(found[1].topic, Topic::Workout);
        assert_eq!((found[1].with.days, found[1].without.days), (15, 9));
    }

    #[test]
    fn a_red_or_amber_signal_is_the_side_with_it() {
        let store = store();
        for i in 0..14 {
            let is_short = i % 2 == 0;
            rated(&store, ago(i), Part::Morning, if is_short { 2 } else { 4 });
            let minutes = if is_short { 359 } else { 400 };
            publish(&store, ago(i), metric::SLEEP_MINUTES, minutes);
        }
        // All of them slept less than 7 h.
        let found = comparisons(&store, TODAY, Vec::new()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].topic, Topic::Signal);
        let sides = (found[0].with.average, found[0].without.average);
        assert_eq!(sides, (2.0, 4.0));
    }

    #[test]
    fn a_tag_of_the_user_counts_from_its_first_use_ever() {
        let store = store();
        let own = add_tag(&store, Uuid::now_v7(), 1, "Late film").unwrap();
        for i in (1..=40).chain(100..=120) {
            let has = i <= 10 || i >= 100;
            rated(&store, ago(i), Part::Evening, 3);
            rated(&store, ago(i - 1), Part::Morning, if has { 2 } else { 4 });
            set_tag(&store, Uuid::now_v7(), 1, ago(i), &own, has).unwrap();
            finish(&store, 1, ago(i), Part::Evening).unwrap();
        }
        let found = comparisons(&store, TODAY, Vec::new()).unwrap();
        assert_eq!((found[0].with.days, found[0].without.days), (10, 30));
    }

    #[test]
    fn tags_say_nothing_before_they_were_there_or_once_hidden() {
        let store = store();
        let own = add_tag(&store, Uuid::now_v7(), 1, "Late film").unwrap();
        for i in 1..=40 {
            let has = i % 2 == 0;
            rated(&store, ago(i), Part::Evening, 3);
            rated(&store, ago(i - 1), Part::Morning, if has { 2 } else { 4 });
            for id in [ALCOHOL, &own] {
                // The user's own came 20 days ago.
                let chosen = has && (id == ALCOHOL || i <= 20);
                set_tag(&store, Uuid::now_v7(), 1, ago(i), id, chosen).unwrap();
            }
            // Four evenings are never finished.
            if i > 8 {
                finish(&store, 1, ago(i), Part::Evening).unwrap();
            }
        }
        let shown = || {
            let found = comparisons(&store, TODAY, Vec::new()).unwrap();
            let shown = found
                .into_iter()
                .map(|c| (c.topic, c.with.days, c.without.days));
            shown.collect::<Vec<_>>()
        };
        let alcohol = (Topic::Tag("Alcohol".to_owned()), 20, 16);
        assert_eq!(shown(), std::slice::from_ref(&alcohol));
        for i in 3..=8 {
            finish(&store, 1, ago(i), Part::Evening).unwrap();
        }
        let film = (Topic::Tag("Late film".to_owned()), 10, 9);
        assert_eq!(shown(), [(alcohol.0, 20, 19), film]);
        hide_tag(&store, 1, &own, true).unwrap();
        assert_eq!(shown().len(), 1);
    }
}
