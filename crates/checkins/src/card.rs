//! Which check-in is due, and its card on Today.

use hugin_store::Store;
use hugin_store::day::{self, MORNING};
use jiff::civil::{Date, DateTime};

use crate::{CheckIn, CheckInError, Signal, check_in, reminder, signal};

pub(crate) const NOON: i8 = 12;
const EVENING: i8 = 19;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Morning,
    Evening,
}

impl Part {
    /// How it is stored.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Morning => "morning",
            Self::Evening => "evening",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Due {
    pub day: Date,
    pub part: Part,
}

#[derive(Debug, PartialEq)]
pub struct Card {
    pub due: Due,
    pub state: CardState,
    /// Whether the first question has no answer yet, also with [`CardState::Begun`].
    pub is_rating_open: bool,
    /// Whether pain was told.
    pub hurts: bool,
}

#[derive(Debug, PartialEq)]
pub enum CardState {
    NotBegun,
    /// It goes on at the next open step.
    Begun,
    /// Finished, but last night is not here yet.
    AwaitsNight,
    /// Last night came after it was finished.
    Signal(Signal),
}

/// The check-in of a local time: the morning from 4:00 until 12:00, the evening from 19:00 until
/// 4:00.
pub(crate) fn due(at: DateTime) -> Option<Due> {
    let part = match at.hour() {
        MORNING..NOON => Part::Morning,
        NOON..EVENING => return None,
        _ => Part::Evening,
    };
    Some(Due {
        day: day_of(part, at),
        part,
    })
}

/// The day a check-in done at `at` counts for.
pub fn day_of(part: Part, at: DateTime) -> Date {
    match part {
        Part::Morning => at.date(),
        Part::Evening => day::of_evening(at),
    }
}

/// The day as of which the habits of a check-in are due. That is its own while a check-in done at
/// `at` still counts for it, else that of `at`, as for any past day.
pub fn due_as_of(due: Due, at: DateTime) -> Date {
    if day_of(due.part, at) == due.day {
        due.day
    } else {
        at.date()
    }
}

/// The card on Today at a local time. Without a Garmin key nobody waits for the night.
pub fn card(store: &Store, at: DateTime, has_key: bool) -> Result<Option<Card>, CheckInError> {
    let Some(due) = due(at) else {
        return Ok(None);
    };
    if reminder::is_dismissed(store, due.day, due.part)? {
        return Ok(None);
    }
    let check_in = check_in(store, due.day, due.part)?;
    let is_rating_open = check_in.as_ref().is_none_or(|c| c.rating.is_none());
    let hurts = check_in.as_ref().is_some_and(CheckIn::hurts);
    let state = match check_in {
        None => CardState::NotBegun,
        Some(check_in) if !check_in.finished => CardState::Begun,
        Some(check_in) if check_in.awaits_night && has_key => match signal(store, due.day)? {
            Some(signal) => CardState::Signal(signal),
            None => CardState::AwaitsNight,
        },
        Some(_) => return Ok(None),
    };
    Ok(Some(Card {
        due,
        state,
        is_rating_open,
        hurts,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, publish, rated, store};
    use crate::{bring_back, delete, dismiss, finish};
    use hugin_store::metric;

    fn state(store: &Store, hour: i8, has_key: bool) -> Option<CardState> {
        let card = card(store, TODAY.at(hour, 0, 0, 0), has_key).unwrap();
        card.map(|card| card.state)
    }

    #[test]
    fn a_time_belongs_to_a_morning_an_evening_or_neither() {
        let yesterday = TODAY.yesterday().unwrap();
        let morning = |day| Some((day, Part::Morning));
        let evening = |day| Some((day, Part::Evening));
        for (hour, minute, expected) in [
            (0, 0, evening(yesterday)),
            (3, 59, evening(yesterday)),
            (4, 0, morning(TODAY)),
            (11, 59, morning(TODAY)),
            (12, 0, None),
            (18, 59, None),
            (19, 0, evening(TODAY)),
            (23, 59, evening(TODAY)),
        ] {
            let due = due(TODAY.at(hour, minute, 0, 0)).map(|due| (due.day, due.part));
            assert_eq!(due, expected, "{hour}:{minute}");
        }
    }

    #[test]
    fn habits_are_due_as_of_the_day_until_its_check_in_is_over() {
        let tomorrow = TODAY.tomorrow().unwrap();
        let as_of = |part, at| due_as_of(Due { day: TODAY, part }, at);
        for (at, evening) in [
            (TODAY.at(15, 0, 0, 0), TODAY),
            (TODAY.at(23, 59, 0, 0), TODAY),
            (tomorrow.at(0, 0, 0, 0), TODAY),
            (tomorrow.at(3, 59, 0, 0), TODAY),
            // From here on it is added later.
            (tomorrow.at(4, 0, 0, 0), tomorrow),
            (tomorrow.at(23, 0, 0, 0), tomorrow),
        ] {
            assert_eq!(as_of(Part::Evening, at), evening, "{at}");
            assert_eq!(as_of(Part::Morning, at), at.date(), "{at}");
        }
    }

    #[test]
    fn a_card_goes_when_finished_or_dismissed() {
        let store = store();
        assert_eq!(state(&store, 20, true), Some(CardState::NotBegun));
        rated(&store, TODAY, Part::Evening, 3);
        assert_eq!(state(&store, 20, true), Some(CardState::Begun));
        finish(&store, 1, TODAY, Part::Evening).unwrap();
        assert_eq!(state(&store, 20, true), None);
        delete(&store, 1, TODAY, &[Part::Evening]).unwrap();
        assert_eq!(state(&store, 20, true), Some(CardState::NotBegun));
        dismiss(&store, TODAY, Part::Evening).unwrap();
        assert_eq!(state(&store, 20, true), None);

        bring_back(&store, TODAY, Part::Evening).unwrap();
        assert_eq!(state(&store, 20, true), Some(CardState::NotBegun));

        // The evening before has its own.
        assert_eq!(state(&store, 2, true), Some(CardState::NotBegun));
        assert_eq!(state(&store, 8, true), Some(CardState::NotBegun));
    }

    #[test]
    fn a_finished_morning_waits_for_the_night() {
        let store = store();
        rated(&store, TODAY, Part::Morning, 3);
        finish(&store, 1, TODAY, Part::Morning).unwrap();
        assert_eq!(state(&store, 8, false), None, "without a key");
        assert_eq!(state(&store, 8, true), Some(CardState::AwaitsNight));
        publish(&store, TODAY, metric::SLEEP_MINUTES, 450);
        assert!(matches!(
            state(&store, 11, true),
            Some(CardState::Signal(_))
        ));
        assert_eq!(state(&store, 12, true), None);

        // Finished again with the night there, its result has shown the signal.
        finish(&store, 1, TODAY, Part::Morning).unwrap();
        assert_eq!(state(&store, 8, true), None);
    }
}
