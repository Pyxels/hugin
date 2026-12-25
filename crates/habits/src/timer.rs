//! The timer of a timed habit: one stored row that holds instants, so it needs no ticking.

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::HabitError;
use crate::edit::{existing, upsert_day};
use crate::history::{self, Habit};
use crate::rule::{Icon, Number};

const MINUTE: i64 = 60_000;

/// The timer as a screen or notification shows it.
#[derive(Debug, PartialEq)]
pub struct Running {
    /// Of the timer, not of its habit.
    pub id: String,
    pub habit_id: String,
    pub name: String,
    pub icon: Icon,
    /// The day it was started on, which gets the minutes.
    pub day: Date,
    /// Milliseconds, with what the day already has, up to 24 hours. The views of the day hold only
    /// what is logged: a day the timer made done can have the amount 0.
    pub total: i64,
    /// Minutes.
    pub target: u32,
    /// How far the total is, up to 1.
    pub share: f64,
    pub done: bool,
    /// The instant at which `total` was 0, for a clock that counts by itself, also past the 24
    /// hours at which `total` stops. None while paused.
    pub counts_from: Option<i64>,
    /// When to call [`catch_up`]: at once if it is not in the future, never if it is None.
    pub reaches_at: Option<i64>,
}

/// The stored timer. The time before `since` is in `banked`; it is paused without a `since`.
pub(crate) struct Timer {
    id: String,
    pub habit_id: String,
    pub day: Date,
    banked: i64,
    since: Option<i64>,
    /// Whether it reached the target and the signal for it is still to be given.
    signal_pending: bool,
}

impl Timer {
    /// A clock set back to before `since` adds nothing.
    fn elapsed(&self, now: i64) -> i64 {
        self.banked + self.since.map_or(0, |since| (now - since).max(0))
    }

    /// With what the day already has, up to the most a day can hold.
    fn total(&self, habit: &Habit, now: i64) -> i64 {
        let total = i64::from(habit.amount(self.day)) * MINUTE + self.elapsed(now);
        total.min(i64::from(Number::MinutesAmount.max()) * MINUTE)
    }

    /// The total to the nearest minute.
    pub fn minutes(&self, habit: &Habit, now: i64) -> u32 {
        ((self.total(habit, now) + MINUTE / 2) / MINUTE) as u32
    }

    fn target(&self, habit: &Habit) -> u32 {
        habit.rule(self.day).kind.target()
    }

    /// Whether the banked time reaches the target: known without a clock.
    pub fn has_reached(&self, habit: &Habit) -> bool {
        let banked = i64::from(habit.amount(self.day)) * MINUTE + self.banked;
        banked >= i64::from(self.target(habit)) * MINUTE
    }

    fn reaches_at(&self, habit: &Habit) -> Option<i64> {
        let since = self.since.filter(|_| !self.has_reached(habit))?;
        let missing = i64::from(self.target(habit)) * MINUTE - self.total(habit, since);
        Some(since + missing)
    }

    /// Whether it has reached the target since it was last banked.
    fn has_reached_by(&self, habit: &Habit, now: i64) -> bool {
        self.reaches_at(habit).is_some_and(|at| at <= now)
    }
}

/// None without a timer.
pub fn running(store: &Store, now: i64) -> Result<Option<Running>, HabitError> {
    let Some(timer) = current(store.conn())? else {
        return Ok(None);
    };
    let Some(habit) = history::find(store.conn(), &timer.habit_id)? else {
        return Ok(None);
    };
    let total = timer.total(&habit, now);
    let target = timer.target(&habit);
    let share = total as f64 / (i64::from(target) * MINUTE) as f64;
    Ok(Some(Running {
        day: timer.day,
        total,
        target,
        share: share.min(1.0),
        done: share >= 1.0,
        counts_from: timer.since.map(|_| now - total),
        reaches_at: if timer.signal_pending {
            Some(now)
        } else {
            timer.reaches_at(&habit)
        },
        id: timer.id,
        habit_id: timer.habit_id,
        name: habit.name,
        icon: habit.icon,
    }))
}

/// Starts a timer for `today`, after stopping and logging any other. The one that already times
/// this habit today goes on instead.
pub fn start(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    habit_id: &str,
) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    let habit = existing(&tx, habit_id)?;
    let rule = habit.rule(today);
    if !rule.can_be_timed() {
        return Err(HabitError::Gone);
    }
    match current(&tx)? {
        Some(timer) if timer.habit_id == habit_id && timer.day == today => {
            go_on(&tx, now, &timer.id)?;
        }
        other => {
            if let Some(other) = other {
                log(&tx, new_id, now, &other)?;
            }
            tx.execute(
                "INSERT INTO habit_timer (id, habit_id, day, banked, since, signal)
                 VALUES (?1, ?2, ?3, 0, ?4, 'none')",
                (new_id().to_string(), habit_id, today, now),
            )?;
        }
    }
    Ok(tx.commit()?)
}

/// Like [`resume`], [`stop`] and [`discard`] it does nothing once the timer `id` is gone.
pub fn pause(store: &Store, now: i64, id: &str) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    if let Some(timer) = current(&tx)?.filter(|timer| timer.id == id) {
        bank(&tx, now, &timer)?;
        tx.execute("UPDATE habit_timer SET since = NULL", ())?;
    }
    Ok(tx.commit()?)
}

pub fn resume(store: &Store, now: i64, id: &str) -> Result<(), HabitError> {
    go_on(store.conn(), now, id)
}

/// Ends the timer and adds its time, to the nearest minute, to the day it was started on.
pub fn stop(store: &Store, new_id: fn() -> Uuid, now: i64, id: &str) -> Result<(), HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    if let Some(timer) = current(&tx)?.filter(|timer| timer.id == id) {
        log(&tx, new_id, now, &timer)?;
    }
    Ok(tx.commit()?)
}

/// Ends the timer without logging.
pub fn discard(store: &Store, id: &str) -> Result<(), HabitError> {
    let conn = store.conn();
    conn.execute("DELETE FROM habit_timer WHERE id = ?1", [id])?;
    Ok(())
}

/// Ends any timer without logging: one that came with an import, or back with its undo, would
/// count all the time since then.
pub fn forget(store: &Store) -> Result<(), HabitError> {
    store.conn().execute("DELETE FROM habit_timer", ())?;
    Ok(())
}

/// Makes the habit done once its timer has reached the target, and lets a timer count on after
/// the clock was set back. To be called at `reaches_at`, when the app opens and when the clock was
/// changed. Returns whether to signal now, which is true once per timer. After false `reaches_at`
/// can be another one, so read it again.
pub fn catch_up(store: &Store, now: i64) -> Result<bool, HabitError> {
    let tx = store.conn().unchecked_transaction()?;
    let Some(timer) = current(&tx)? else {
        return Ok(false);
    };
    let habit = timed(&tx, &timer)?;
    if timer.has_reached_by(&habit, now) || timer.since.is_some_and(|since| since > now) {
        bank(&tx, now, &timer)?;
    }
    let signals = tx.execute(
        "UPDATE habit_timer SET signal = 'signalled' WHERE signal = 'reached'",
        (),
    )?;
    tx.commit()?;
    Ok(signals > 0)
}

pub(crate) fn current(conn: &Connection) -> Result<Option<Timer>, HabitError> {
    let timer = conn.query_row(
        "SELECT id, habit_id, day, banked, since, signal = 'reached' FROM habit_timer",
        (),
        |row| {
            Ok(Timer {
                id: row.get(0)?,
                habit_id: row.get(1)?,
                day: row.get(2)?,
                banked: row.get(3)?,
                since: row.get(4)?,
                signal_pending: row.get(5)?,
            })
        },
    );
    Ok(timer.optional()?)
}

pub(crate) fn of_habit(conn: &Connection, habit_id: &str) -> Result<Option<Timer>, HabitError> {
    Ok(current(conn)?.filter(|timer| timer.habit_id == habit_id))
}

/// The habit of a timer. It is deleted together with the timer, so without it the data is damaged.
fn timed(conn: &Connection, timer: &Timer) -> Result<Habit, HabitError> {
    let habit = history::find(conn, &timer.habit_id)?;
    Ok(habit.ok_or(rusqlite::Error::QueryReturnedNoRows)?)
}

/// Banks the time up to now, and keeps the signal for [`catch_up`] if the timer has reached the
/// target. Done before a change by hand, so that a target which that change reaches gives none.
pub(crate) fn bank(conn: &Connection, now: i64, timer: &Timer) -> Result<(), HabitError> {
    let habit = timed(conn, timer)?;
    conn.execute(
        "UPDATE habit_timer SET banked = ?1, since = ?2,
            signal = CASE WHEN ?3 AND signal = 'none' THEN 'reached' ELSE signal END
         WHERE since IS NOT NULL",
        (timer.elapsed(now), now, timer.has_reached_by(&habit, now)),
    )?;
    Ok(())
}

/// Ends a timer and logs its time.
pub(crate) fn log(
    conn: &Connection,
    new_id: fn() -> Uuid,
    now: i64,
    timer: &Timer,
) -> Result<(), HabitError> {
    let habit = timed(conn, timer)?;
    let minutes = timer.minutes(&habit, now);
    if minutes > habit.amount(timer.day) {
        upsert_day(conn, new_id(), now, &habit.id, timer.day, minutes, false)?;
    }
    conn.execute("DELETE FROM habit_timer", ())?;
    Ok(())
}

/// Ends the timer of a day that was completed, cleared or skipped by hand, without logging.
pub(crate) fn end_day(conn: &Connection, habit_id: &str, day: Date) -> Result<(), HabitError> {
    conn.execute(
        "DELETE FROM habit_timer WHERE habit_id = ?1 AND day = ?2",
        (habit_id, day),
    )?;
    Ok(())
}

fn go_on(conn: &Connection, now: i64, id: &str) -> Result<(), HabitError> {
    conn.execute(
        "UPDATE habit_timer SET since = ?1 WHERE id = ?2 AND since IS NULL",
        (now, id),
    )?;
    Ok(())
}

/// Times are UTC, on March 2 unless another day is given.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, draft, pages};
    use crate::{
        Kind, Schedule, archive, card, clear, complete, create, delete, detail, set_amount, skip,
        update,
    };
    use jiff::civil::{Time, date};
    use jiff::tz::TimeZone;

    fn march(day: i32) -> Date {
        date(2026, 3, day as i8)
    }

    fn on(day: i32, time: &str) -> i64 {
        let time: Time = time.parse().unwrap();
        let instant = TimeZone::UTC.to_timestamp(march(day).to_datetime(time));
        instant.unwrap().as_millisecond()
    }

    fn at(time: &str) -> i64 {
        on(2, time)
    }

    fn minutes(minutes: u32) -> Kind {
        Kind::Timed { minutes }
    }

    fn stretch(target: u32) -> Fixture {
        Fixture::new(march, 2, minutes(target), Schedule::Daily)
    }

    impl Fixture {
        fn start(&self, now: i64, today: i32) {
            start(&self.store, Uuid::now_v7, now, march(today), &self.id).unwrap();
        }

        fn timer(&self, now: i64) -> Running {
            running(&self.store, now).unwrap().unwrap()
        }

        fn has_timer(&self) -> bool {
            running(&self.store, 0).unwrap().is_some()
        }

        fn pause(&self, now: i64) {
            pause(&self.store, now, &self.timer(now).id).unwrap();
        }

        fn resume(&self, now: i64) {
            resume(&self.store, now, &self.timer(now).id).unwrap();
        }

        fn stop(&self, now: i64) {
            stop(&self.store, Uuid::now_v7, now, &self.timer(now).id).unwrap();
        }

        fn catch_up(&self, now: i64) -> bool {
            catch_up(&self.store, now).unwrap()
        }

        fn set(&self, now: i64, amount: u32) {
            let day = march(2);
            set_amount(&self.store, Uuid::now_v7, now, day, &self.id, day, amount).unwrap();
        }

        fn update(&self, now: i64, kind: Kind) {
            let draft = draft(kind, Schedule::Daily);
            update(&self.store, Uuid::now_v7, now, march(2), &self.id, draft).unwrap();
        }

        /// The stored minutes of a day, and whether it is done.
        fn logged(&self, day: i32) -> (u32, bool) {
            let detail = detail(&self.store, &self.id, march(day), march(day))
                .unwrap()
                .unwrap();
            (detail.amount, detail.done)
        }
    }

    #[test]
    fn the_card_of_today_also_has_a_timed_habit_that_is_not_due() {
        let habit = Fixture::new(march, 2, minutes(20), Schedule::EveryDays(3));
        let monday = march(2);
        complete(&habit.store, Uuid::now_v7, 1, monday, &habit.id, monday).unwrap();
        let card = |habit: &Fixture| {
            let card = card(&habit.store, march(3)).unwrap();
            (card.habits.len(), card.done, card.total, card.any)
        };
        assert_eq!(card(&habit), (0, 0, 0, true));
        habit.start(on(3, "10:00"), 3);
        assert_eq!(card(&habit), (1, 0, 0, true));
        habit.stop(on(3, "10:20"));
        assert_eq!(card(&habit), (1, 1, 1, true));
    }

    #[test]
    fn counts_on_from_the_day_without_its_pauses() {
        let habit = stretch(20);
        habit.set(at("09:00"), 5);
        habit.start(at("10:00"), 2);
        // 15 minutes are missing.
        let timer = habit.timer(at("10:04:30"));
        assert_eq!((timer.total, timer.share), (570_000, 0.475));
        assert_eq!(timer.counts_from, Some(at("09:55")));
        assert_eq!(timer.reaches_at, Some(at("10:15")));

        habit.pause(at("10:06"));
        // A second tap changes nothing.
        habit.pause(at("10:07"));
        let timer = habit.timer(at("12:00"));
        assert_eq!(timer.total, 11 * MINUTE);
        assert_eq!((timer.counts_from, timer.reaches_at), (None, None));

        habit.resume(at("12:00"));
        habit.resume(at("12:01"));
        assert_eq!(habit.timer(at("12:02")).total, 13 * MINUTE);
        assert_eq!(habit.timer(at("12:02")).reaches_at, Some(at("12:09")));
        habit.stop(at("12:02"));
        assert_eq!(habit.logged(2), (13, false));
        assert!(!habit.has_timer());
    }

    #[test]
    fn rounds_once_when_it_is_logged() {
        // Three stretches of 20 seconds are a minute, though each alone rounds to none.
        let habit = stretch(20);
        habit.start(at("10:00:00"), 2);
        habit.pause(at("10:00:20"));
        habit.resume(at("10:01:00"));
        habit.pause(at("10:01:20"));
        habit.resume(at("10:02:00"));
        habit.stop(at("10:02:20"));
        assert_eq!(habit.logged(2), (1, false));

        habit.start(at("11:00:00"), 2);
        habit.stop(at("11:00:29"));
        assert_eq!(habit.logged(2), (1, false));
        habit.start(at("11:00:00"), 2);
        habit.stop(at("11:00:30"));
        assert_eq!(habit.logged(2), (2, false));
    }

    #[test]
    fn logs_to_the_day_it_was_started_on_and_only_once() {
        let habit = stretch(20);
        habit.start(on(2, "23:50"), 2);
        let id = habit.timer(on(3, "00:15")).id;
        stop(&habit.store, Uuid::now_v7, on(3, "00:15"), &id).unwrap();
        // The same tap from the notification comes late, also when the next timer runs.
        stop(&habit.store, Uuid::now_v7, on(3, "00:15"), &id).unwrap();
        assert_eq!((habit.logged(2), habit.logged(3)), ((25, true), (0, false)));
        habit.start(on(3, "08:00"), 3);
        stop(&habit.store, Uuid::now_v7, on(3, "08:10"), &id).unwrap();
        discard(&habit.store, &id).unwrap();
        assert_eq!(habit.timer(on(3, "08:10")).total, 10 * MINUTE);

        // Started again the next day, it logs the day before.
        habit.start(on(4, "07:00"), 4);
        assert_eq!(habit.logged(3), (23 * 60, true));
        assert_eq!(habit.timer(on(4, "07:00")).day, march(4));
    }

    #[test]
    fn a_forgotten_timer_logs_no_more_than_a_day_holds() {
        let habit = stretch(20);
        habit.set(at("09:00"), 5);
        habit.start(at("10:00"), 2);
        assert_eq!(habit.timer(on(4, "10:00")).total, 1440 * MINUTE);
        habit.stop(on(4, "10:00"));
        assert_eq!(habit.logged(2), (1440, true));
    }

    #[test]
    fn signals_once() {
        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        assert!(!habit.catch_up(at("10:19:59")));
        assert_eq!(habit.logged(2), (0, false));
        assert!(habit.catch_up(at("10:20:01")));
        // Done while it runs on, and nothing is stored on the day yet.
        assert_eq!(habit.logged(2), (0, true));
        assert_eq!(habit.timer(at("10:21")).reaches_at, None);
        assert!(!habit.catch_up(at("10:21")));
        habit.pause(at("10:22"));
        habit.resume(at("10:30"));
        assert!(!habit.catch_up(at("10:31")));

        // A higher target is reached again, silently: 23 minutes by now, 25 at 10:33.
        habit.update(at("10:31"), minutes(25));
        assert_eq!(habit.logged(2), (0, false));
        assert_eq!(habit.timer(at("10:31")).reaches_at, Some(at("10:33")));
        assert!(!habit.catch_up(at("10:33")));
        assert_eq!(habit.logged(2), (0, true));

        discard(&habit.store, &habit.timer(at("10:34")).id).unwrap();
        assert_eq!(habit.logged(2), (0, false));
    }

    #[test]
    fn a_late_signal_survives_a_pause_and_a_change_by_hand() {
        let pause = |habit: &Fixture, now| habit.pause(now);
        let rename = |habit: &Fixture, now| habit.update(now, minutes(20));
        let correct = |habit: &Fixture, now| habit.set(now, 3);
        for change in [pause, rename, correct] {
            let habit = stretch(20);
            habit.start(at("10:00"), 2);
            change(&habit, at("10:20:01"));
            let now = at("10:20:03");
            assert_eq!(habit.timer(now).reaches_at, Some(now));
            assert!(habit.catch_up(now));
            assert_eq!(habit.timer(now).reaches_at, None);
            assert!(!habit.catch_up(now));
        }
    }

    #[test]
    fn a_discarded_timer_leaves_the_skip() {
        let habit = stretch(20);
        let today = march(2);
        skip(&habit.store, Uuid::now_v7, 1, today, &habit.id, today).unwrap();
        let skipped = || {
            let detail = detail(&habit.store, &habit.id, today, today)
                .unwrap()
                .unwrap();
            (detail.done, detail.skipped)
        };
        habit.start(at("10:00"), 2);
        habit.catch_up(at("10:20"));
        assert_eq!(skipped(), (true, false));
        habit.set(at("10:21"), 0);
        discard(&habit.store, &habit.timer(at("10:22")).id).unwrap();
        assert_eq!(skipped(), (false, true));
    }

    #[test]
    fn a_target_reached_by_hand_gives_no_signal() {
        let habit = stretch(20);
        habit.set(at("09:00"), 20);
        habit.start(at("10:00"), 2);
        assert_eq!(habit.timer(at("10:00")).reaches_at, None);
        assert!(!habit.catch_up(at("10:30")));
        habit.stop(at("10:30"));
        assert_eq!(habit.logged(2), (50, true));

        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        habit.update(at("10:12"), minutes(10));
        assert!(!habit.catch_up(at("10:13")));
        assert_eq!(habit.logged(2), (0, true));
        // Raised again, the moment is ahead again.
        habit.update(at("10:13"), minutes(15));
        assert_eq!(habit.timer(at("10:13")).reaches_at, Some(at("10:15")));
        assert!(habit.catch_up(at("10:15")));
    }

    #[test]
    fn an_amount_by_hand_moves_the_total_with_it() {
        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        habit.set(at("10:05"), 10);
        assert_eq!(habit.timer(at("10:05")).total, 15 * MINUTE);
        assert_eq!(habit.timer(at("10:05")).reaches_at, Some(at("10:10")));
        // The number is emptied before another is typed.
        habit.set(at("10:06"), 0);
        habit.set(at("10:06"), 2);
        habit.stop(at("10:07"));
        assert_eq!(habit.logged(2), (9, false));
    }

    #[test]
    fn a_clock_set_back_takes_nothing_away() {
        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        habit.pause(at("10:05"));
        habit.resume(at("10:05"));
        // Set from 10:15 to 09:30: the ten minutes since 10:05 are unknown.
        assert_eq!(habit.timer(at("09:30")).total, 5 * MINUTE);
        assert!(!habit.catch_up(at("09:30")));
        assert_eq!(habit.timer(at("09:31")).total, 6 * MINUTE);
        assert_eq!(habit.timer(at("09:31")).reaches_at, Some(at("09:45")));

        habit.stop(at("08:00"));
        assert_eq!(habit.logged(2), (5, false));
    }

    #[test]
    fn a_day_changed_by_hand_ends_its_timer_without_logging() {
        let (today, now) = (march(2), at("10:05"));
        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        // Another day does not.
        complete(&habit.store, Uuid::now_v7, now, today, &habit.id, march(1)).unwrap();
        assert!(habit.has_timer());
        complete(&habit.store, Uuid::now_v7, now, today, &habit.id, today).unwrap();
        assert!(!habit.has_timer());
        assert_eq!(habit.logged(2), (20, true));

        habit.start(at("10:00"), 2);
        clear(&habit.store, Uuid::now_v7, now, today, &habit.id, today).unwrap();
        assert!(!habit.has_timer());
        // The five minutes from before the day was completed.
        assert_eq!(habit.logged(2), (5, false));

        habit.start(at("10:00"), 2);
        skip(&habit.store, Uuid::now_v7, now, today, &habit.id, today).unwrap();
        assert!(!habit.has_timer());

        // The timer of a skipped day takes the skip back once it has something to log.
        habit.start(at("11:00"), 2);
        habit.stop(at("11:10"));
        let detail = detail(&habit.store, &habit.id, today, today)
            .unwrap()
            .unwrap();
        assert_eq!((detail.amount, detail.skipped), (10, false));
    }

    #[test]
    fn time_just_under_the_target_is_kept_for_the_second_tap() {
        let (today, now) = (march(2), at("10:19") + 40_000);
        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        complete(&habit.store, Uuid::now_v7, now, today, &habit.id, today).unwrap();
        clear(&habit.store, Uuid::now_v7, now, today, &habit.id, today).unwrap();
        assert_eq!(habit.logged(2), (19, false));
    }

    #[test]
    fn a_habit_that_can_no_longer_be_timed_ends_its_timer() {
        // Another type: 25 of 20 minutes were done, so the 10 pages are.
        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        habit.update(at("10:25"), pages(10));
        assert!(!habit.has_timer());
        assert_eq!(habit.logged(2), (10, true));
        let again = start(&habit.store, Uuid::now_v7, 0, march(2), &habit.id);
        assert!(matches!(again, Err(HabitError::Gone)));

        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        archive(&habit.store, Uuid::now_v7, at("10:07"), march(2), &habit.id).unwrap();
        assert!(!habit.has_timer());
        assert_eq!(habit.logged(2), (7, false));

        let habit = stretch(20);
        habit.start(at("10:00"), 2);
        delete(&habit.store, at("10:07"), &habit.id).unwrap();
        assert!(!habit.catch_up(at("10:20")));
        assert!(current(habit.store.conn()).unwrap().is_none());
    }

    #[test]
    fn starting_another_habit_logs_the_first() {
        let habit = stretch(20);
        let draft = draft(minutes(30), Schedule::Daily);
        create(&habit.store, Uuid::now_v7, 1, march(2), draft, false).unwrap();
        let second = history::all(habit.store.conn()).unwrap().remove(1).id;

        habit.start(at("10:00"), 2);
        habit.pause(at("10:07"));
        start(&habit.store, Uuid::now_v7, at("10:30"), march(2), &second).unwrap();
        assert_eq!(habit.logged(2), (7, false));
        let timer = habit.timer(at("10:31"));
        assert_eq!((timer.habit_id, timer.total), (second, MINUTE));

        // Starting what already runs goes on, and does not begin again.
        habit.start(at("11:00"), 2);
        habit.pause(at("11:01"));
        habit.start(at("11:05"), 2);
        assert_eq!(habit.timer(at("11:06")).total, 9 * MINUTE);
    }
}
