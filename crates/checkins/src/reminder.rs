//! When to remind. All times are on the phone's local clock.

use std::collections::BTreeSet;

use hugin_store::Store;
use hugin_store::day::{self, MORNING};
use jiff::ToSpan;
use jiff::civil::{Date, DateTime, Time};

use crate::card::{self, NOON};
use crate::{CheckInError, Due, Part};

/// An instant with what the phone's clock shows at it. Only the instant tells whether it has come:
/// a new time zone moves the clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// UTC milliseconds.
    pub at: i64,
    pub local: DateTime,
}

/// What the app knows of the phone's alarm clock, which itself only tells the next alarm.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Alarms {
    /// The last one of a morning that rang.
    pub rang: Option<DateTime>,
    /// When the last one of its morning was turned off before it rang: the user is up.
    pub dropped: Option<DateTime>,
    pub next: Option<Moment>,
}

impl Alarms {
    /// To be called before every [`next_morning`], with the `next` alarm the phone names now, and
    /// kept. One it names no longer has rung if its time has come, else it was moved or removed.
    pub fn update(self, now: Moment, next: Option<Moment>) -> Self {
        let mut alarms = Self { next, ..self };
        let today = now.local.date();
        let is_of_today = |m: &Moment| m.local.date() == today && is_of_morning(m.local);
        if next.as_ref().is_some_and(is_of_today) {
            alarms.dropped = None;
        }
        if let Some(before) = self.next {
            if before.at <= now.at {
                if is_of_morning(before.local) {
                    alarms.rang = Some(before.local);
                }
            } else if is_of_today(&before)
                && is_of_morning(now.local)
                && !next.as_ref().is_some_and(is_of_today)
            {
                alarms.dropped = Some(now.local);
            }
        }
        alarms
    }

    /// When to remind on the morning of `day`.
    fn reminder(self, day: Date, minutes: u32, fixed: Time) -> DateTime {
        let after = |at: Option<DateTime>| {
            at.filter(|at| at.date() == day && is_of_morning(*at))
                .map(|at| at.saturating_add(i64::from(minutes).minutes()))
        };
        // The next one comes before one that rang, so that snoozing moves the reminder along.
        let reminder = after(self.next.map(|next| next.local))
            .or(after(self.rang))
            .unwrap_or(day.to_datetime(fixed));
        // Else turning an alarm off after the time to remind without it would lose the reminder.
        reminder.max(after(self.dropped).unwrap_or(reminder))
    }
}

fn is_of_morning(at: DateTime) -> bool {
    (MORNING..NOON).contains(&at.hour())
}

/// The next morning reminder after `now`: `minutes` after the alarm of its day, without one at
/// `fixed`, but not before `minutes` after an alarm was turned off early. `settled` are the
/// days that need none. No morning begins before 4:00, so a `fixed` time before that waits for it.
pub fn next_morning(
    now: DateTime,
    alarms: Alarms,
    minutes: u32,
    fixed: Time,
    settled: &BTreeSet<Date>,
) -> Option<DateTime> {
    let fixed = fixed.max(Time::constant(MORNING, 0, 0, 0));
    next(now, |day| alarms.reminder(day, minutes, fixed), settled)
}

/// The next evening reminder after `now`. A `fixed` time before 4:00 is of the day before.
pub fn next_evening(now: DateTime, fixed: Time, settled: &BTreeSet<Date>) -> Option<DateTime> {
    next(now, |day| day.to_datetime(fixed), settled)
}

fn next(
    now: DateTime,
    at: impl Fn(Date) -> DateTime,
    settled: &BTreeSet<Date>,
) -> Option<DateTime> {
    let days = now.date().series(1.day());
    days.map(at)
        .find(|at| *at > now && !settled.contains(&day::of(*at)))
}

/// The days since `from` whose check-in is finished or dismissed, which silences the reminder.
pub fn settled(store: &Store, part: Part, from: Date) -> Result<BTreeSet<Date>, CheckInError> {
    let mut stmt = store.conn().prepare(
        "SELECT day FROM checkin
         WHERE part = ?1 AND day >= ?2 AND finished AND deleted_at IS NULL
         UNION SELECT day FROM checkin_dismissed WHERE part = ?1 AND day >= ?2",
    )?;
    let days = stmt.query_map((part.name(), from), |row| row.get(0))?;
    Ok(days.collect::<rusqlite::Result<_>>()?)
}

/// Whether to remind of `due` at `now`: it is neither finished nor dismissed and its day is not
/// over. One that `is_late`, for the phone was off at its time, only while its card is shown.
pub fn needs_reminder(
    store: &Store,
    due: Due,
    now: DateTime,
    is_late: bool,
) -> Result<bool, CheckInError> {
    let is_in_time = if is_late {
        card::due(now) == Some(due)
    } else {
        day::of(now) == due.day
    };
    Ok(is_in_time && !settled(store, due.part, due.day)?.contains(&due.day))
}

pub(crate) fn is_dismissed(store: &Store, day: Date, part: Part) -> rusqlite::Result<bool> {
    store
        .conn()
        .prepare("SELECT 1 FROM checkin_dismissed WHERE day = ?1 AND part = ?2")?
        .exists((day, part.name()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, rated, store};
    use crate::{delete, dismiss, finish};
    use jiff::civil::time;
    use jiff::tz::offset;

    const FIXED: Time = time(9, 30, 0, 0);

    fn at(day: i8, hour: i8, minute: i8) -> DateTime {
        TODAY.first_of_month().at(hour, minute, 0, 0) + (day - 1).days()
    }

    fn morning(now: DateTime, alarms: Alarms) -> DateTime {
        next_morning(now, alarms, 30, FIXED, &BTreeSet::new()).unwrap()
    }

    /// In a time zone `hours` ahead of UTC.
    fn abroad(local: DateTime, hours: i8) -> Moment {
        let at = offset(hours).to_timestamp(local).unwrap();
        Moment {
            at: at.as_millisecond(),
            local,
        }
    }

    fn moment(local: DateTime) -> Moment {
        abroad(local, 0)
    }

    fn alarm(next: DateTime) -> Alarms {
        Alarms {
            next: Some(moment(next)),
            ..Alarms::default()
        }
    }

    /// What is known at `now`, when the phone names `next`.
    fn told(alarms: Alarms, now: DateTime, next: Option<DateTime>) -> Alarms {
        alarms.update(moment(now), next.map(moment))
    }

    #[test]
    fn a_late_reminder_comes_only_while_its_card_is_shown() {
        let store = store();
        let needs = |part, now, is_late| {
            let due = Due { day: TODAY, part };
            needs_reminder(&store, due, now, is_late).unwrap()
        };
        assert!(needs(Part::Morning, at(20, 11, 59), true));
        assert!(!needs(Part::Morning, at(20, 12, 0), true));
        assert!(!needs(Part::Morning, at(21, 7, 45), true));
        assert!(needs(Part::Evening, at(21, 3, 59), true));
        assert!(!needs(Part::Evening, at(21, 4, 0), true));
        // One on time may be set to when there is no card.
        assert!(needs(Part::Evening, at(20, 18, 0), false));
        assert!(!needs(Part::Evening, at(20, 18, 0), true));

        // It stays until its day is over.
        assert!(needs(Part::Morning, at(21, 3, 59), false));
        assert!(!needs(Part::Morning, at(21, 4, 0), false));

        dismiss(&store, TODAY, Part::Morning).unwrap();
        assert!(!needs(Part::Morning, at(20, 8, 0), true));
        assert!(!needs(Part::Morning, at(20, 8, 0), false));
    }

    #[test]
    fn the_morning_follows_an_alarm_between_4_and_12() {
        let now = at(19, 23, 0);
        for (rings, expected) in [
            (at(20, 3, 59), at(20, 9, 30)),
            (at(20, 4, 0), at(20, 4, 30)),
            (at(20, 11, 59), at(20, 12, 29)),
            (at(20, 12, 0), at(20, 9, 30)),
            // The morning before the alarm's has none.
            (at(21, 6, 0), at(20, 9, 30)),
        ] {
            assert_eq!(morning(now, alarm(rings)), expected, "{rings}");
        }
        assert_eq!(morning(now, Alarms::default()), at(20, 9, 30));
        let none = BTreeSet::new();
        for (minutes, expected) in [(15, at(20, 6, 45)), (60, at(20, 7, 30))] {
            let next = next_morning(now, alarm(at(20, 6, 30)), minutes, FIXED, &none);
            assert_eq!(next, Some(expected));
        }
        let early = time(3, 30, 0, 0);
        let next = next_morning(at(20, 1, 0), Alarms::default(), 30, early, &none);
        assert_eq!(next, Some(at(20, 4, 0)));
    }

    #[test]
    fn an_alarm_that_rang_still_counts_and_one_removed_does_not() {
        let set = alarm(at(20, 6, 30));
        // It rings and the phone names tomorrow's.
        let tomorrow = Some(at(21, 6, 30));
        let rang = told(set, at(20, 6, 30), tomorrow);
        assert_eq!(morning(at(20, 6, 30), rang), at(20, 7, 0));
        // Told the same again, such as after a restart.
        let again = told(rang, at(20, 6, 50), tomorrow);
        assert_eq!(morning(at(20, 6, 50), again), at(20, 7, 0));
        // Once it reminded, tomorrow is next, whose alarm is kept as well.
        assert_eq!(morning(at(20, 7, 0), again), at(21, 7, 0));
        let next_day = told(again, at(21, 6, 30), None);
        assert_eq!(morning(at(21, 6, 30), next_day), at(21, 7, 0));

        // Snoozed, then off.
        let snoozed = told(set, at(20, 6, 30), Some(at(20, 6, 40)));
        assert_eq!(morning(at(20, 6, 31), snoozed), at(20, 7, 10));
        let off = told(snoozed, at(20, 6, 40), None);
        assert_eq!(morning(at(20, 6, 41), off), at(20, 7, 10));
        // One in the afternoon does not hide it.
        let nap = told(off, at(20, 6, 50), Some(at(20, 13, 0)));
        assert_eq!(morning(at(20, 6, 50), nap), at(20, 7, 10));

        let removed = told(set, at(19, 23, 0), None);
        assert_eq!(morning(at(19, 23, 0), removed), at(20, 9, 30));
        let moved = told(set, at(19, 23, 0), Some(at(20, 8, 0)));
        assert_eq!(morning(at(19, 23, 0), moved), at(20, 8, 30));
    }

    #[test]
    fn an_alarm_turned_off_early_reminds_as_if_it_rang_then() {
        let remind = |alarm_at, off_at, next, fixed| {
            let alarms = told(alarm(alarm_at), off_at, next);
            next_morning(off_at, alarms, 30, fixed, &BTreeSet::new()).unwrap()
        };
        let ten = at(20, 10, 0);
        let tomorrow = Some(at(21, 10, 0));
        assert_eq!(remind(ten, at(20, 9, 45), None, FIXED), at(20, 10, 15));
        assert_eq!(remind(ten, at(20, 9, 45), tomorrow, FIXED), at(20, 10, 15));
        let (seven, eight) = (time(7, 0, 0, 0), at(20, 8, 0));
        assert_eq!(remind(eight, at(20, 7, 50), None, seven), at(20, 8, 20));
        // Never before the fixed time.
        assert_eq!(remind(ten, at(20, 5, 0), None, FIXED), at(20, 9, 30));
        // Nobody gets up then.
        let six = time(6, 0, 0, 0);
        let early = time(4, 0, 0, 0);
        assert_eq!(remind(ten, at(20, 3, 59), None, early), at(20, 4, 0));
        assert_eq!(remind(ten, at(19, 23, 0), None, six), at(20, 6, 0));

        // A later alarm turned off after the first one rang.
        let rang = told(alarm(at(20, 6, 30)), at(20, 6, 30), Some(ten));
        let off = told(rang, at(20, 7, 5), None);
        assert_eq!(morning(at(20, 7, 5), off), at(20, 7, 35));
        // Told the same again it stays, until another alarm of the morning is set.
        let again = told(off, at(20, 7, 10), tomorrow);
        assert_eq!(again.dropped, off.dropped);
        let set_again = told(again, at(20, 7, 15), Some(at(20, 9, 0)));
        assert_eq!(set_again.dropped, None);
        assert_eq!(morning(at(20, 7, 15), set_again), at(20, 9, 30));
        // Moved.
        let moved = told(alarm(ten), at(20, 8, 0), Some(at(20, 8, 30)));
        assert_eq!((moved.dropped, moved.rang), (None, None));
    }

    #[test]
    fn a_new_time_zone_rings_no_alarm() {
        // At 23:00 an alarm of 6:30 is set; the phone moves 8 hours ahead, where it is 7:00.
        let set = alarm(at(20, 6, 30));
        let now = abroad(at(20, 7, 0), 8);
        assert_eq!(now.at, moment(at(19, 23, 0)).at);
        let same = Moment {
            local: at(20, 14, 30),
            ..moment(at(20, 6, 30))
        };
        let there = set.update(now, Some(same));
        assert_eq!(there.rang, None);
        assert_eq!(set.update(now, Some(abroad(at(21, 6, 30), 8))).rang, None);
    }

    #[test]
    fn a_finished_or_dismissed_check_in_is_silent() {
        let store = store();
        let next = |now: DateTime, fixed| {
            let settled = settled(&store, Part::Evening, TODAY.yesterday().unwrap()).unwrap();
            next_evening(now, fixed, &settled).unwrap()
        };
        let (late, after_midnight) = (time(21, 30, 0, 0), time(0, 30, 0, 0));
        let now = at(20, 20, 0);
        assert_eq!(next(now, late), at(20, 21, 30));
        assert_eq!(next(at(20, 21, 30), late), at(21, 21, 30));
        rated(&store, TODAY, Part::Evening, 3);
        assert_eq!(next(now, late), at(20, 21, 30), "only begun");
        finish(&store, 1, TODAY, Part::Evening).unwrap();
        assert_eq!(next(now, late), at(21, 21, 30));
        // After midnight it would be for the finished day.
        assert_eq!(next(now, after_midnight), at(22, 0, 30));

        delete(&store, 1, TODAY, &[Part::Evening]).unwrap();
        assert_eq!(next(now, late), at(20, 21, 30));
        dismiss(&store, TODAY, Part::Evening).unwrap();
        assert_eq!(next(now, late), at(21, 21, 30));
    }
}
