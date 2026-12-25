//! What the screens show of the habits.

use std::ops::RangeInclusive;

use hugin_store::{Store, metric};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::HabitError;
use crate::avoid::Avoided;
use crate::edit::Draft;
use crate::history::{self, Habit, monday};
use crate::rule::{Icon, Kind, Number, Schedule};
use crate::source::{Origin, Source};
use crate::streak::{DayState, Dot, Streak, Streaks};
use crate::timer;

/// The habits of a day, in the order of the user.
#[derive(Debug, PartialEq)]
pub struct Day {
    /// Due or done.
    pub due: Vec<Row>,
    pub not_due: Vec<Row>,
    /// Those to avoid, which are never due. Before the day it was created one is only here if it
    /// is marked.
    pub avoid: Vec<AvoidRow>,
    /// Whether to say that nothing is due: not with only habits to avoid, or none at all.
    pub none_due: bool,
    /// Archived today, whatever the day.
    pub archived: Vec<Listed>,
    /// Whether there is any habit, archived ones too.
    pub any: bool,
    /// Whether there is more than one in [`order`].
    pub can_order: bool,
}

/// The habits of today on their card.
#[derive(Debug, PartialEq)]
pub struct Card {
    /// Due or done, and last one that is neither but has a timer.
    pub habits: Vec<Row>,
    pub avoid: Vec<AvoidRow>,
    /// As in [`Day`], and `habits` is empty.
    pub none_due: bool,
    pub done: u32,
    /// How many are due or done.
    pub total: u32,
    /// Whether there is any habit that is not archived.
    pub any: bool,
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub done: bool,
    pub skipped: bool,
    pub schedule: Schedule,
    /// Counted and timed habits, where it says more than the schedule.
    pub amount: Option<Amount>,
    pub origin: Origin,
    /// None by hand.
    pub source: Option<Source>,
    /// Whether a timer can fill it.
    pub can_be_timed: bool,
    /// Whether it is counted by hand, one by one.
    pub can_add_one: bool,
    /// How far the day is, or the week of a habit due n times a week. None without a bar.
    pub share: Option<f64>,
    /// The last seven days up to today, whatever the day of the row.
    pub dots: Vec<Dot>,
    pub progress: Progress,
}

/// A habit to avoid.
#[derive(Debug, PartialEq)]
pub struct AvoidRow {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub skipped: bool,
    pub avoided: Avoided,
    /// The last seven days up to today, whatever the day of the row.
    pub dots: Vec<Dot>,
    /// Up to today.
    pub streak: Streak,
}

/// How often a habit to avoid happened on a day that counts for its goal.
#[derive(Debug, PartialEq)]
pub struct Mark {
    pub id: String,
    pub name: String,
    pub times: u32,
}

/// What stands next to the dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// Up to today, whatever the day of the row.
    Streak(Streak),
    /// Of a day that is partly done, rounded down.
    Percent(u32),
    /// Of a habit due `times` a week, while the week of the row has fewer done days.
    Week { done: u32, times: u32 },
}

#[derive(Debug, PartialEq)]
pub struct Amount {
    pub amount: u32,
    pub kind: Kind,
}

/// A habit where only its name counts.
#[derive(Debug, PartialEq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub icon: Icon,
}

/// A day of the week strip: how many of its due or done habits are done.
#[derive(Debug, PartialEq)]
pub struct WeekDay {
    pub day: Date,
    pub done: u32,
    pub total: u32,
    /// The part that is done, 0 with none due.
    pub share: f64,
}

/// What a day says about a habit in looking back.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub done: bool,
    /// How often a week it is due, if any day will do.
    pub times_a_week: Option<u32>,
}

/// One habit on one day.
#[derive(Debug, PartialEq)]
pub struct Detail {
    pub name: String,
    pub icon: Icon,
    pub kind: Kind,
    pub schedule: Schedule,
    pub amount: u32,
    /// What the amount is stepped as, None where a day has one or none.
    pub number: Option<Number>,
    pub done: bool,
    pub skipped: bool,
    pub origin: Origin,
    /// Whether a timer can fill it.
    pub can_be_timed: bool,
    /// How far the amount is, up to 1.
    pub share: f64,
    /// None for a habit to do.
    pub avoided: Option<Avoided>,
}

#[derive(Debug, PartialEq)]
pub struct CalendarDay {
    pub day: Date,
    pub state: DayState,
}

#[derive(Debug, PartialEq)]
pub struct Form {
    pub draft: Draft,
    pub archived: bool,
}

pub fn day(store: &Store, day: Date, today: Date) -> Result<Day, HabitError> {
    let habits = history::all(store.conn())?;
    let (archived, active) = habits
        .iter()
        .partition::<Vec<_>, _>(|h| h.rule(today).archived);
    let (avoid, to_do) = habits
        .iter()
        .filter(|h| !h.rule(day).archived)
        .partition::<Vec<_>, _>(|h| h.is_avoided());
    let (due, not_due) = to_do
        .into_iter()
        .partition::<Vec<_>, _>(|h| counts(h, day, today));
    let only_avoid = due.is_empty() && not_due.is_empty() && !avoid.is_empty();
    let rows = |habits: Vec<&Habit>| habits.into_iter().map(|h| row(h, day, today)).collect();
    Ok(Day {
        archived: archived.into_iter().map(listed).collect(),
        any: !habits.is_empty(),
        can_order: active.len() > 1,
        none_due: due.is_empty() && !habits.is_empty() && !only_avoid,
        due: rows(due),
        not_due: rows(not_due),
        avoid: avoid
            .into_iter()
            .filter(|h| day >= h.created || h.is_ticked(day))
            .filter_map(|h| avoid_row(h, day, today))
            .collect(),
    })
}

/// Every habit that is not archived, in the order all lists keep.
pub fn order(store: &Store, today: Date) -> Result<Vec<Listed>, HabitError> {
    let habits = history::all(store.conn())?;
    let active = habits.iter().filter(|h| !h.rule(today).archived);
    Ok(active.map(listed).collect())
}

fn listed(habit: &Habit) -> Listed {
    Listed {
        id: habit.id.clone(),
        name: habit.name.clone(),
        icon: habit.icon,
    }
}

pub fn card(store: &Store, today: Date) -> Result<Card, HabitError> {
    let Day {
        due,
        not_due,
        avoid,
        none_due,
        ..
    } = day(store, today, today)?;
    let timed = timer::current(store.conn())?.map(|timer| timer.habit_id);
    let is_timed = |row: &Row| timed.as_ref() == Some(&row.id);
    Ok(Card {
        none_due: none_due && !not_due.iter().any(is_timed),
        done: due.iter().filter(|row| row.done).count() as u32,
        total: due.len() as u32,
        any: !(due.is_empty() && not_due.is_empty() && avoid.is_empty()),
        avoid,
        habits: due
            .into_iter()
            .chain(not_due.into_iter().filter(is_timed))
            .collect(),
    })
}

/// The week `day` is in, from Monday. The days after `today` are still empty.
pub fn week(store: &Store, day: Date, today: Date) -> Result<Vec<WeekDay>, HabitError> {
    let habits = history::all(store.conn())?;
    let days = (0..7).map(|n| monday(day).saturating_add(n.days()));
    Ok(days
        .map(|day| {
            let counted = habits
                .iter()
                .filter(|h| day <= today && !h.rule(day).archived && counts(h, day, today));
            let (done, open) = counted.partition::<Vec<_>, _>(|h| h.is_done(day));
            let total = done.len() + open.len();
            WeekDay {
                day,
                done: done.len() as u32,
                total: total as u32,
                share: share(done.len() as u32, total.max(1) as u32),
            }
        })
        .collect())
}

/// For each day of a period what was done of the habits and what was missed. One due n times a week
/// is there on each day that counted for it. A day before a habit was created says nothing about it,
/// nor does one that was skipped, that the watch may still fill, or today until it is done.
pub fn records(
    store: &Store,
    days: RangeInclusive<Date>,
    today: Date,
) -> Result<Vec<(Date, Vec<Record>)>, HabitError> {
    let habits = history::all(store.conn())?;
    let (first, last) = days.into_inner();
    let days = first.series(1.day()).take_while(|day| *day <= last);
    let of = |habit: &Habit, day: Date| {
        let rule = habit.rule(day);
        let times_a_week = match rule.schedule {
            Schedule::TimesAWeek(times) => Some(times),
            _ => None,
        };
        let is_over = day < today && !habit.is_pending(day);
        let was_asked = match times_a_week {
            Some(_) => !habit.is_skipped(day),
            None => habit.is_due(day, today),
        };
        let done = habit.is_done(day);
        let counts = day >= habit.created && !rule.archived && (done || is_over && was_asked);
        counts.then(|| Record {
            id: habit.id.clone(),
            name: habit.name.clone(),
            done,
            times_a_week,
        })
    };
    Ok(days
        .map(|day| (day, habits.iter().filter_map(|h| of(h, day)).collect()))
        .collect())
}

/// For each day of a period how often each habit to avoid happened, 0 too. A day is left out as in
/// the goal of its week: one before the habit was created, that was skipped, or to come.
pub fn marks(
    store: &Store,
    days: RangeInclusive<Date>,
    today: Date,
) -> Result<Vec<(Date, Vec<Mark>)>, HabitError> {
    let habits = history::all(store.conn())?;
    let avoided: Vec<_> = habits.iter().filter(|habit| habit.is_avoided()).collect();
    let (first, last) = days.into_inner();
    let days = first.series(1.day()).take_while(|day| *day <= last);
    let of = |habit: &Habit, day: Date| {
        (day <= today && habit.counts_for_goal(day)).then(|| Mark {
            id: habit.id.clone(),
            name: habit.name.clone(),
            times: habit.amount(day),
        })
    };
    Ok(days
        .map(|day| (day, avoided.iter().filter_map(|h| of(h, day)).collect()))
        .collect())
}

/// A habit on the days that say whether it was done, or whether one to avoid happened.
#[derive(Debug, PartialEq)]
pub struct Followed {
    pub name: String,
    pub is_avoided: bool,
    pub days: Vec<(Date, bool)>,
}

/// The habits that are not archived. One to do has only the days on which it was due, without those
/// that are not over or that the watch may still fill, unless it is done; one to avoid those that
/// count for its goal.
pub fn followed(
    store: &Store,
    days: RangeInclusive<Date>,
    today: Date,
) -> Result<Vec<Followed>, HabitError> {
    let (first, last) = days.into_inner();
    let last = last.min(today);
    let habits = history::all(store.conn())?.into_iter();
    let habits = habits.filter(|habit| !habit.rule(today).archived);
    Ok(habits
        .map(|habit| {
            let is_avoided = habit.is_avoided();
            let says = |day: &Date| {
                if is_avoided {
                    habit.counts_for_goal(*day)
                } else {
                    let is_over = *day < today && !habit.is_pending(*day);
                    habit.was_due(*day) && (is_over || habit.is_done(*day))
                }
            };
            let days = first.series(1.day()).take_while(|day| *day <= last);
            let days = days.filter(says).map(|day| (day, habit.is_ticked(day)));
            Followed {
                days: days.collect(),
                is_avoided,
                name: habit.name.clone(),
            }
        })
        .collect())
}

/// None once the habit is deleted.
pub fn detail(
    store: &Store,
    id: &str,
    day: Date,
    today: Date,
) -> Result<Option<Detail>, HabitError> {
    Ok(history::find(store.conn(), id)?.map(|habit| {
        let rule = habit.rule(day);
        Detail {
            kind: rule.kind.clone(),
            schedule: rule.schedule,
            amount: habit.amount(day),
            number: rule.amount_number(),
            done: habit.is_done(day),
            skipped: habit.is_skipped(day),
            origin: habit.origin(day),
            can_be_timed: rule.can_be_timed(),
            share: share(habit.amount(day), rule.kind.target()),
            avoided: habit.avoided(day, today),
            name: habit.name.clone(),
            icon: habit.icon,
        }
    }))
}

/// None once the habit is deleted.
pub fn streaks(store: &Store, id: &str, today: Date) -> Result<Option<Streaks>, HabitError> {
    Ok(history::find(store.conn(), id)?.map(|habit| habit.streaks(today)))
}

/// Every day of the month `day` is in. None once the habit is deleted.
pub fn month(
    store: &Store,
    id: &str,
    day: Date,
    today: Date,
) -> Result<Option<Vec<CalendarDay>>, HabitError> {
    let days = day.first_of_month().series(1.day());
    let days = days.take(day.days_in_month() as usize);
    Ok(history::find(store.conn(), id)?.map(|habit| {
        days.map(|day| CalendarDay {
            day,
            state: habit.state(day, today),
        })
        .collect()
    }))
}

/// The habit as it is today. None once it is deleted.
pub fn form(store: &Store, id: &str, today: Date) -> Result<Option<Form>, HabitError> {
    Ok(history::find(store.conn(), id)?.map(|habit| {
        let rule = habit.rule(today);
        Form {
            archived: rule.archived,
            draft: Draft {
                kind: rule.kind.clone(),
                schedule: rule.schedule,
                source: rule.source.clone(),
                name: habit.name.clone(),
                icon: habit.icon,
            },
        }
    }))
}

/// The imported types of workouts as Garmin names them, those of the most days first, and `chosen`
/// if it is not among them.
pub fn workout_types(store: &Store, chosen: Option<String>) -> Result<Vec<String>, HabitError> {
    let mut types = metric::workout_types(store.conn())?;
    types.extend(chosen.filter(|kind| !types.contains(kind)));
    Ok(types)
}

/// Whether a habit is among those a day is measured by.
fn counts(habit: &Habit, day: Date, today: Date) -> bool {
    habit.is_done(day) || habit.is_due(day, today)
}

fn avoid_row(habit: &Habit, day: Date, today: Date) -> Option<AvoidRow> {
    Some(AvoidRow {
        id: habit.id.clone(),
        name: habit.name.clone(),
        icon: habit.icon,
        skipped: habit.is_skipped(day),
        avoided: habit.avoided(day, today)?,
        dots: habit.dots(today),
        streak: habit.streaks(today).current,
    })
}

fn row(habit: &Habit, day: Date, today: Date) -> Row {
    let rule = habit.rule(day);
    let amount = habit.amount(day);
    let done = habit.is_done(day);
    let started = amount > 0 && !done;
    let measured = rule.kind != Kind::YesNo;
    // Garmin has nothing to say of a day to come.
    let is_ahead = day > today && habit.source(day).is_some();
    let (shows_amount, share) = match rule.schedule {
        // The week is what counts, unless the day has begun.
        Schedule::TimesAWeek(n) if !started => (false, Some(share(habit.done_in_week(day), n))),
        _ => (
            measured && !is_ahead && (started || counts(habit, day, today)),
            measured.then(|| share(amount, rule.kind.target())),
        ),
    };
    let progress = match rule.schedule {
        _ if started => Progress::Percent(amount * 100 / rule.kind.target()),
        Schedule::TimesAWeek(times) if habit.done_in_week(day) < times => Progress::Week {
            done: habit.done_in_week(day),
            times,
        },
        _ => Progress::Streak(habit.streaks(today).current),
    };
    Row {
        id: habit.id.clone(),
        name: habit.name.clone(),
        icon: habit.icon,
        done,
        skipped: habit.is_skipped(day),
        schedule: rule.schedule,
        amount: shows_amount.then(|| Amount {
            amount,
            kind: rule.kind.clone(),
        }),
        origin: habit.origin(day),
        source: rule.source.clone(),
        can_be_timed: rule.can_be_timed(),
        can_add_one: matches!(rule.kind, Kind::Count { .. }) && habit.source(day).is_none(),
        share,
        dots: habit.dots(today),
        progress,
    }
}

fn share(part: u32, whole: u32) -> f64 {
    (f64::from(part) / f64::from(whole)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, draft, pages};
    use crate::rule::Weekdays;
    use crate::{archive, create, delete, restore};
    use jiff::civil::{Weekday, date};
    use uuid::Uuid;

    /// Days count from a Monday.
    fn on(n: i32) -> Date {
        date(2026, 3, 2).saturating_add(n.days())
    }

    impl Fixture {
        /// One mark per day: `x` done, `o` due and open, `.` not due, `-` archived.
        fn days(&self, days: std::ops::Range<i32>, today: i32) -> String {
            days.map(|n| {
                let day = day(&self.store, on(n), on(today)).unwrap();
                match (day.due.first(), day.not_due.first()) {
                    (Some(row), None) if row.done => 'x',
                    (Some(_), None) => 'o',
                    (None, Some(_)) => '.',
                    _ => '-',
                }
            })
            .collect()
        }
    }

    #[test]
    fn daily_and_weekdays_are_due_from_the_day_of_creation() {
        let daily = Fixture::new(on, 2, Kind::YesNo, Schedule::Daily);
        daily.tick(&[0]);
        daily.tick(&[4]);
        assert_eq!(daily.days(0..7, 5), "x.ooxoo");
        daily.clear(4);
        assert_eq!(daily.days(0..7, 5), "x.ooooo");

        let days = Schedule::Weekdays(Weekdays::of(&[
            Weekday::Sunday,
            Weekday::Monday,
            Weekday::Wednesday,
        ]));
        let weekdays = Fixture::new(on, 0, Kind::YesNo, days);
        weekdays.tick(&[1]);
        assert_eq!(weekdays.days(-7..14, 5), ".......oxo...oo.o...o");
    }

    #[test]
    fn times_a_week_are_due_until_the_week_has_them() {
        let habit = Fixture::new(on, 0, Kind::YesNo, Schedule::TimesAWeek(2));
        assert_eq!(habit.days(0..9, 3), "...oooooo");
        habit.tick(&[0]);
        assert_eq!(habit.days(0..9, 3), "x..oooooo");
        habit.tick(&[3]);
        // The next week starts over.
        assert_eq!(habit.days(0..9, 3), "x..x...oo");
        // A Sunday belongs to the week before.
        habit.tick(&[6]);
        habit.tick(&[7]);
        assert_eq!(habit.days(6..11, 8), "xxooo");
        assert_eq!(habit.row(8, 8).share, Some(0.5));
        // The day before is not due any more, but still was as of that day.
        habit.clear(6);
        habit.clear(3);
        assert_eq!(
            (habit.days(6..7, 7), habit.days(6..7, 6)),
            (".".into(), "o".into())
        );
        habit.tick(&[6]);
        // More than asked is still done.
        assert_eq!(habit.row(6, 6).share, Some(1.0));
    }

    #[test]
    fn every_n_days_counts_from_the_last_time() {
        let habit = Fixture::new(on, 1, Kind::YesNo, Schedule::EveryDays(3));
        assert_eq!(habit.days(0..5, 1), ".oooo");
        habit.tick(&[1]);
        // Overdue on days 4 and 5, done late on 6.
        assert_eq!(habit.days(1..8, 7), "x..oooo");
        habit.tick(&[6]);
        assert_eq!(habit.days(1..11, 7), "x..oox..oo");
        // Filling in day 4 leaves day 5 free, and 6 was early.
        habit.tick(&[4]);
        assert_eq!(habit.days(1..11, 7), "x..x.x..oo");
        habit.clear(6);
        assert_eq!(habit.days(1..11, 7), "x..x..oooo");
    }

    #[test]
    fn every_n_days_counts_from_a_day_before_creation_too() {
        let habit = Fixture::new(on, 1, Kind::YesNo, Schedule::EveryDays(3));
        habit.tick(&[-1]);
        assert_eq!(habit.days(-1..4, 1), "x..oo");
        // A part of the target is not a time done.
        let partly = Fixture::new(on, 1, pages(10), Schedule::EveryDays(3));
        partly.amount(1, 9).unwrap();
        assert_eq!(partly.days(0..4, 1), ".ooo");
    }

    #[test]
    fn a_changed_rule_leaves_the_past_days() {
        let habit = Fixture::new(on, 0, pages(10), Schedule::Daily);
        habit.tick(&[0]);
        habit.amount(1, 9).unwrap();
        habit.tick(&[3]);
        habit.change(
            3,
            pages(20),
            Schedule::Weekdays(Weekdays::of(&[Weekday::Thursday])),
        );
        assert_eq!(habit.days(0..7, 3), "xooo...");
        // The day of the change keeps its amount under the new target.
        assert_eq!(habit.row(3, 3).share, Some(0.5));
        // Changing it again on the same day replaces the rule.
        habit.change(3, pages(5), Schedule::Daily);
        assert_eq!(habit.days(0..7, 3), "xooxooo");
        // A backfilled day is measured by the rule it had.
        habit.tick(&[2]);
        assert_eq!(habit.row(2, 2).amount.unwrap().amount, 10);
    }

    #[test]
    fn a_change_on_the_first_day_leaves_the_days_ticked_before_it() {
        let habit = Fixture::new(on, 3, pages(10), Schedule::Daily);
        habit.tick(&[1]);
        habit.change(3, pages(20), Schedule::Daily);
        habit.change(3, pages(30), Schedule::Daily);
        assert_eq!(habit.days(0..5, 3), ".x.oo");
        assert_eq!(habit.row(1, 1).amount.unwrap().kind, pages(10));
        assert_eq!(habit.row(3, 3).amount.unwrap().kind, pages(30));
    }

    #[test]
    fn a_changed_type_keeps_the_day_done_or_clears_it() {
        let minutes = Kind::Timed { minutes: 20 };
        let habit = Fixture::new(on, 0, pages(10), Schedule::Daily);
        habit.amount(0, 9).unwrap();
        habit.change(0, Kind::YesNo, Schedule::Daily);
        assert_eq!(habit.days(0..1, 0), "o");
        habit.tick(&[0]);
        habit.change(0, minutes.clone(), Schedule::Daily);
        let amount = Amount {
            amount: 20,
            kind: minutes,
        };
        assert_eq!(habit.row(0, 0).amount, Some(amount));
    }

    #[test]
    fn archiving_hides_from_today_until_restored() {
        let habit = Fixture::new(on, 0, Kind::YesNo, Schedule::Daily);
        let set = |n, archived| {
            let call = if archived { archive } else { restore };
            call(&habit.store, Uuid::now_v7, 1, on(n), &habit.id).unwrap();
        };
        habit.tick(&[0]);
        set(2, true);
        assert_eq!(habit.days(0..5, 2), "xo---");
        let today = day(&habit.store, on(2), on(2)).unwrap();
        assert_eq!(today.archived.len(), 1);
        // A change while archived does not bring it back.
        habit.change(3, pages(3), Schedule::Daily);
        assert_eq!(habit.days(0..5, 3), "xo---");
        set(4, false);
        assert_eq!(habit.days(0..6, 4), "xo--oo");
        set(4, true);
        set(4, false);
        assert_eq!(habit.days(0..6, 4), "xo--oo");

        // Archived on the day it was created: the days before stay.
        let habit = Fixture::new(on, 3, Kind::YesNo, Schedule::Daily);
        archive(&habit.store, Uuid::now_v7, 1, on(3), &habit.id).unwrap();
        assert_eq!(habit.days(0..5, 3), "...--");
        restore(&habit.store, Uuid::now_v7, 1, on(4), &habit.id).unwrap();
        assert_eq!(habit.days(0..6, 4), "...-oo");
        habit.tick(&[1]);
        assert_eq!(habit.days(0..6, 4), ".x.-oo");
    }

    #[test]
    fn a_week_counts_what_is_due_or_done_up_to_today() {
        let habit = Fixture::new(on, 1, Kind::YesNo, Schedule::Daily);
        let store = &habit.store;
        let weekly = draft(pages(10), Schedule::TimesAWeek(1));
        create(store, Uuid::now_v7, 1, on(1), weekly, false).unwrap();
        habit.tick(&[0]);
        habit.tick(&[3]);
        let week = week(store, on(5), on(3)).unwrap();
        assert_eq!((week[0].day, week[6].day), (on(0), on(6)));
        let counts: Vec<_> = week.iter().map(|d| (d.done, d.total)).collect();
        // The weekly habit counts on today only.
        let expected = [(1, 1), (0, 1), (0, 1), (1, 2), (0, 0), (0, 0), (0, 0)];
        assert_eq!(counts, expected);
    }

    #[test]
    fn a_row_shows_the_amount_the_week_or_the_schedule() {
        let habit = Fixture::new(on, 0, pages(10), Schedule::TimesAWeek(3));
        habit.tick(&[0]);
        let shown = |row: Row| (row.amount.map(|a| a.amount), row.share);
        assert_eq!(shown(habit.row(1, 1)), (None, Some(1.0 / 3.0)));
        habit.amount(1, 4).unwrap();
        assert_eq!(shown(habit.row(1, 1)), (Some(4), Some(0.4)));
        habit.amount(1, 14).unwrap();
        assert_eq!(shown(habit.row(1, 1)), (None, Some(2.0 / 3.0)));

        let habit = Fixture::new(on, 0, pages(10), Schedule::EveryDays(3));
        assert_eq!(shown(habit.row(0, 0)), (Some(0), Some(0.0)));
        habit.amount(0, 25).unwrap();
        assert_eq!(shown(habit.row(0, 0)), (Some(25), Some(1.0)));
        assert_eq!(shown(habit.row(1, 1)), (None, Some(0.0)));
    }

    #[test]
    fn a_second_tap_on_the_circle_goes_back_to_the_amount_before() {
        let habit = Fixture::new(on, 0, pages(8), Schedule::Daily);
        let amount = || {
            detail(&habit.store, &habit.id, on(0), on(0))
                .unwrap()
                .unwrap()
                .amount
        };
        habit.tick(&[0]);
        habit.clear(0);
        assert_eq!(amount(), 0);

        habit.amount(0, 6).unwrap();
        // Two quick taps can both complete it.
        habit.tick(&[0, 0]);
        assert_eq!(amount(), 8);
        habit.clear(0);
        assert_eq!(amount(), 6);
        // The second of two quick taps finds the day undone.
        habit.clear(0);
        assert_eq!(amount(), 6);

        // What was entered since counts.
        habit.tick(&[0]);
        habit.amount(0, 9).unwrap();
        habit.clear(0);
        assert_eq!(amount(), 0);
        habit.amount(0, 6).unwrap();
        habit.tick(&[0]);
        habit.amount(0, 5).unwrap();
        habit.tick(&[0]);
        habit.clear(0);
        assert_eq!(amount(), 5);

        // An amount that reaches a lower target would leave the circle done.
        habit.tick(&[0]);
        habit.change(0, pages(4), Schedule::Daily);
        habit.clear(0);
        assert_eq!(amount(), 0);
    }

    #[test]
    fn a_second_tap_on_the_circle_brings_a_skip_back() {
        let habit = Fixture::new(on, 0, Kind::YesNo, Schedule::Daily);
        crate::skip(&habit.store, Uuid::now_v7, 1, on(0), &habit.id, on(0)).unwrap();
        let state = || {
            let detail = detail(&habit.store, &habit.id, on(0), on(0))
                .unwrap()
                .unwrap();
            (detail.amount, detail.skipped)
        };
        habit.tick(&[0, 0]);
        assert_eq!(state(), (1, false));
        habit.clear(0);
        habit.clear(0);
        assert_eq!(state(), (0, true));
        crate::unskip(&habit.store, 1, &habit.id, on(0)).unwrap();
        assert_eq!(state(), (0, false));
    }

    #[test]
    fn one_is_added_to_what_the_day_has() {
        let habit = Fixture::new(on, 0, pages(2), Schedule::Daily);
        let add = |n, today| {
            let (store, id) = (&habit.store, &habit.id);
            crate::add_one(store, Uuid::now_v7, 1, on(today), id, on(n))
        };
        let amount = || {
            detail(&habit.store, &habit.id, on(0), on(0))
                .unwrap()
                .unwrap()
                .amount
        };
        for expected in 1..=3 {
            add(0, 0).unwrap();
            assert_eq!(amount(), expected);
        }
        assert!(add(1, 0).is_err());
        let most = crate::Number::CountAmount.max();
        habit.amount(0, most).unwrap();
        add(0, 0).unwrap();
        assert_eq!(amount(), most);
        assert!(habit.row(0, 0).can_add_one);

        // Garmin counts by itself, and a yes/no habit has nothing to count.
        let steps = Draft {
            source: Some(Source::Steps),
            ..draft(pages(8000), Schedule::Daily)
        };
        assert!(!Fixture::with(on, 0, steps, false).row(0, 0).can_add_one);
        let yes_no = Fixture::new(on, 0, Kind::YesNo, Schedule::Daily);
        assert!(!yes_no.row(0, 0).can_add_one);
    }

    #[test]
    fn a_deleted_habit_is_gone() {
        let habit = Fixture::new(on, 0, Kind::YesNo, Schedule::Daily);
        habit.tick(&[0]);
        delete(&habit.store, 2, &habit.id).unwrap();
        assert_eq!(habit.days(0..2, 1), "--");
        // Clearing it does nothing.
        habit.clear(0);
        assert_eq!(form(&habit.store, &habit.id, on(0)).unwrap(), None);
    }

    #[test]
    fn only_a_complete_habit_and_a_past_amount_are_saved() {
        let habit = Fixture::new(on, 0, pages(10), Schedule::Daily);
        let store = &habit.store;
        let try_create = |draft| create(store, Uuid::now_v7, 1, on(0), draft, false).unwrap_err();
        let nameless = Draft {
            name: " ".to_owned(),
            ..draft(Kind::YesNo, Schedule::Daily)
        };
        assert!(matches!(try_create(nameless), HabitError::NameMissing));
        let unitless = Kind::Count {
            target: 1,
            unit: String::new(),
        };
        let unitless = draft(unitless, Schedule::Daily);
        assert!(matches!(try_create(unitless), HabitError::UnitMissing));
        let no_day = draft(Kind::YesNo, Schedule::Weekdays(Weekdays::NONE));
        assert!(matches!(try_create(no_day), HabitError::NoWeekday));
        for out_of_range in [
            draft(pages(0), Schedule::Daily),
            draft(Kind::Timed { minutes: 1441 }, Schedule::Daily),
        ] {
            let error = try_create(out_of_range);
            assert!(matches!(error, HabitError::OutOfRange { .. }));
        }
        for out_of_range in [
            draft(Kind::YesNo, Schedule::TimesAWeek(8)),
            draft(Kind::YesNo, Schedule::EveryDays(1)),
        ] {
            let error = try_create(out_of_range);
            assert!(matches!(error, HabitError::ScheduleOutOfRange { .. }));
        }

        assert!(matches!(
            habit.amount(0, 1_000_000),
            Err(HabitError::OutOfRange { .. })
        ));
        assert!(matches!(habit.amount(100, 1), Err(HabitError::FutureDay)));
        habit.amount(0, 7).unwrap();
        habit.amount(0, 0).unwrap();
        assert_eq!(habit.row(0, 0).amount.unwrap().amount, 0);
    }
}
