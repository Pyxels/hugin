//! How the body is, for the training plan.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::{CheckInError, Level, Pain, Part, check_in, signal};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Condition {
    /// None before a morning is finished and without its night.
    pub level: Option<Level>,
    /// The day of the level.
    pub level_on: Option<Date>,
    /// None before the question is answered.
    pub pain: Option<Pain>,
}

/// For how many days a morning says something about today.
const LASTING_DAYS: i32 = 7;

/// What the morning check-in of `day` said.
pub fn condition(store: &Store, day: Date) -> Result<Condition, CheckInError> {
    Ok(morning(store, day)?.unwrap_or_default())
}

/// The last signal, and the pain of the last morning, both of the last 7 days: who stops checking in
/// is not judged by an old one.
pub fn last_condition(store: &Store, today: Date) -> Result<Condition, CheckInError> {
    let days = (0..LASTING_DAYS).map(|days| today.saturating_sub(days.days()));
    let mornings = days.map(|day| morning(store, day));
    let mornings = mornings.collect::<Result<Vec<_>, _>>()?;
    let mut mornings = mornings.into_iter().flatten();
    let Some(last) = mornings.next() else {
        return Ok(Condition::default());
    };
    let with_level = if last.level.is_some() {
        last
    } else {
        mornings.find(|m| m.level.is_some()).unwrap_or_default()
    };
    Ok(Condition {
        pain: last.pain,
        ..with_level
    })
}

/// None while it is not finished and does not say anything about pain.
fn morning(store: &Store, day: Date) -> Result<Option<Condition>, CheckInError> {
    let Some(morning) = check_in(store, day, Part::Morning)? else {
        return Ok(None);
    };
    let signal = if morning.finished {
        signal(store, day)?
    } else {
        None
    };
    let condition = Condition {
        level_on: signal.is_some().then_some(day),
        level: signal.map(|signal| signal.level),
        pain: morning.pain,
    };
    Ok((morning.finished || morning.pain.is_some()).then_some(condition))
}

#[cfg(test)]
mod tests {
    use hugin_store::metric;

    use super::*;
    use crate::fixture::{TODAY, publish, rated, store};
    use crate::{delete, finish, set_pain};

    fn day(days_ago: i32) -> Date {
        TODAY.saturating_sub(days_ago.days())
    }

    /// A finished morning, with its night if there are minutes of sleep.
    fn wake(store: &Store, days_ago: i32, sleep: Option<u32>, pain: Option<Pain>) {
        let day = day(days_ago);
        rated(store, day, Part::Morning, 3);
        if let Some(pain) = pain {
            set_pain(store, 1, day, pain).unwrap();
        }
        if let Some(sleep) = sleep {
            publish(store, day, metric::SLEEP_MINUTES, sleep);
        }
        finish(store, 1, day, Part::Morning).unwrap();
    }

    #[test]
    fn the_last_signal_outlives_a_morning_without_one_and_pain_does_not() {
        let store = store();
        let last = || {
            let last = last_condition(&store, TODAY).unwrap();
            (last.level, last.pain)
        };
        assert_eq!(last(), (None, None));
        wake(&store, 7, Some(300), Some(Pain::Noticeable));
        assert_eq!(last(), (None, None), "too long ago");
        wake(&store, 6, Some(300), Some(Pain::Noticeable));
        assert_eq!(last(), (Some(Level::Amber), Some(Pain::Noticeable)));
        // The night is not here yet, and the question about pain was skipped.
        wake(&store, 1, None, None);
        assert_eq!(last(), (Some(Level::Amber), None));
        let on = last_condition(&store, TODAY).unwrap().level_on;
        assert_eq!(on, Some(day(6)));

        // One that has just begun says nothing yet, also not about its signal.
        publish(&store, TODAY, metric::SLEEP_MINUTES, 480);
        rated(&store, TODAY, Part::Morning, 3);
        assert_eq!(last(), (Some(Level::Amber), None));
        set_pain(&store, 1, TODAY, Pain::Minor).unwrap();
        assert_eq!(last(), (Some(Level::Amber), Some(Pain::Minor)));
        let of_today = || condition(&store, TODAY).unwrap();
        assert_eq!(of_today().level, None);
        finish(&store, 1, TODAY, Part::Morning).unwrap();
        assert_eq!(last(), (Some(Level::Green), Some(Pain::Minor)));
        assert_eq!(of_today().level, Some(Level::Green));

        delete(&store, 2, TODAY, &[Part::Morning]).unwrap();
        assert_eq!(last(), (Some(Level::Amber), None));
        assert_eq!(of_today(), Condition::default());
    }
}
