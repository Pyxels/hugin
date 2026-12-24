//! The plan as a month calendar, and picking the days of a key date in one.

use std::cmp::Reverse;

use hugin_store::{Store, StoreError, setting};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::TrainingError;
use crate::actual::{Actual, Outcome};
use crate::column::{Column, columns, scale};
use crate::plan::{DateKind, KeyDate, Kind, Plan, monday_of};

/// The workouts a day has room for. With more, the last place says that there are more.
const MARKS: usize = 3;

/// Whether the list of all weeks shows as a calendar.
const SHOWS_CALENDAR: &str = "plan_shows_calendar";

#[derive(Debug, PartialEq)]
pub struct Month {
    /// Each that has a day of the month.
    pub weeks: Vec<MonthWeek>,
    /// From the first to the last.
    pub days: Vec<MonthDay>,
}

#[derive(Debug, PartialEq)]
pub struct MonthWeek {
    pub is_key: bool,
    pub is_lighter: bool,
}

#[derive(Debug, PartialEq)]
pub struct MonthDay {
    /// Those the day belongs to.
    pub dates: Vec<KeyDate>,
    pub has_race: bool,
    pub has_note: bool,
    /// Its part of the bar for time off.
    pub bar: Option<BarPart>,
    /// As the week has them, rests too.
    pub workouts: Vec<MonthWorkout>,
    /// Whether there are more than those with a mark.
    pub has_more: bool,
    /// On the scale of the month.
    pub column: Column,
}

/// Without a start or an end the bar goes on, also from one week or month to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarPart {
    pub is_start: bool,
    pub is_end: bool,
}

#[derive(Debug, PartialEq)]
pub struct MonthWorkout {
    pub kind: Kind,
    pub is_hard: bool,
    pub state: MarkState,
    /// Never for a rest.
    pub has_mark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkState {
    /// Nothing is known of it yet, or ever.
    Planned,
    Done,
    NotDone,
    /// On purpose.
    Skipped,
}

/// The first and the last day of a key date while they are picked one after the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickedDays {
    pub first: Date,
    pub last: Date,
    /// Whether the next tap is the last day.
    pub awaits_last: bool,
}

impl PickedDays {
    /// The first tap makes it a single day, and the next one its last. One before the first day
    /// starts anew.
    pub fn tap(self, day: Date) -> Self {
        let ends = self.awaits_last && day >= self.first;
        Self {
            first: if ends { self.first } else { day },
            last: day,
            awaits_last: !ends,
        }
    }
}

/// The month of `day`, whether the plan has it or not.
pub fn month(store: &Store, day: Date, today: Date) -> Result<Month, TrainingError> {
    let plan = Plan::adapted(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&plan.workouts);
    let days: Vec<_> = day
        .first_of_month()
        .series(1.day())
        .take_while(|other| *other <= day.last_of_month())
        .collect();
    let mut mondays: Vec<_> = days.iter().map(|day| monday_of(*day)).collect();
    mondays.dedup();
    let week = |monday| {
        let week = plan.weeks.iter().find(|(m, _)| *m == monday);
        MonthWeek {
            is_key: week.is_some_and(|(_, week)| week.is_key),
            is_lighter: week.is_some_and(|(_, week)| week.is_lighter),
        }
    };
    let mut columns = columns(&plan, &actual, &completing, days.iter().copied(), today);
    scale(&mut columns.iter_mut().collect::<Vec<_>>());
    let day = |column: Column| {
        let day = column.day;
        let dates = plan.dates.iter().filter(|date| date.draft.covers(day));
        let dates: Vec<_> = dates.cloned().collect();
        let has = |kind| dates.iter().any(|date| date.draft.kind == kind);
        let on_day: Vec<_> = plan
            .workouts
            .iter()
            .filter(|workout| workout.draft.day == day)
            .collect();
        // Those with a mark, the most important first.
        let mut marked: Vec<_> = on_day
            .iter()
            .filter(|workout| workout.draft.kind != Kind::Rest)
            .collect();
        marked.sort_by_key(|workout| Reverse((workout.draft.is_hard, workout.draft.minutes)));
        let has_more = marked.len() > MARKS;
        marked.truncate(if has_more { MARKS - 1 } else { MARKS });
        MonthDay {
            has_race: has(DateKind::Race),
            has_note: has(DateKind::Note),
            bar: bar(&dates, day),
            workouts: on_day
                .iter()
                .map(|workout| MonthWorkout {
                    kind: workout.draft.kind,
                    is_hard: workout.draft.is_hard,
                    state: state(actual.outcome(workout, &completing, today)),
                    has_mark: marked.iter().any(|marked| marked.id == workout.id),
                })
                .collect(),
            has_more,
            dates,
            column,
        }
    };
    Ok(Month {
        weeks: mondays.into_iter().map(week).collect(),
        days: columns.into_iter().map(day).collect(),
    })
}

/// Time off that overlaps are one bar, and some that only follows is another.
fn bar(dates: &[KeyDate], day: Date) -> Option<BarPart> {
    let stays: Vec<_> = dates
        .iter()
        .map(|date| &date.draft)
        .filter(|date| date.kind == DateKind::TimeOff)
        .collect();
    (!stays.is_empty()).then(|| BarPart {
        is_start: stays.iter().all(|stay| stay.first_day == day),
        is_end: stays.iter().all(|stay| stay.last_day == day),
    })
}

fn state(outcome: Option<Outcome>) -> MarkState {
    match outcome {
        Some(Outcome::Done { .. }) => MarkState::Done,
        Some(Outcome::NotDone) => MarkState::NotDone,
        Some(Outcome::Skipped) => MarkState::Skipped,
        Some(Outcome::Ahead | Outcome::Waiting | Outcome::Unknown) | None => MarkState::Planned,
    }
}

pub fn shows_calendar(store: &Store) -> Result<bool, StoreError> {
    let shows = setting::read(store.conn(), SHOWS_CALENDAR, |shows| shows.parse().ok())?;
    Ok(shows.unwrap_or(false))
}

pub fn set_shows_calendar(store: &Store, shows: bool) -> Result<(), StoreError> {
    setting::write(store.conn(), SHOWS_CALENDAR, &shows.to_string())
}

#[cfg(test)]
mod tests {
    use hugin_store::{activity, metric};
    use jiff::civil::date;
    use uuid::Uuid;

    use super::*;
    use crate::actual::{How, note};
    use crate::fixture::{add_date, add_weeks, add_workout, done, edit, publish, store, workout};
    use crate::{WeekDraft, WorkoutDraft, save_week};

    const DECEMBER: Date = date(2026, 12, 9);
    const JANUARY: Date = date(2027, 1, 9);

    fn month(store: &Store, day: Date) -> Month {
        super::month(store, day, DECEMBER).unwrap()
    }

    /// The bar of a month: `[` and `]` where it starts and ends, `o` for one day, `=` in between.
    fn bars(store: &Store, day: Date) -> String {
        let days = month(store, day).days.into_iter();
        days.map(|day| match day.bar {
            None => '.',
            Some(part) => match (part.is_start, part.is_end) {
                (true, true) => 'o',
                (true, false) => '[',
                (false, true) => ']',
                (false, false) => '=',
            },
        })
        .collect()
    }

    #[test]
    fn a_bar_goes_on_over_weeks_months_and_a_year() {
        let store = store();
        let add = |name, first, last| add_date(&store, name, DateKind::TimeOff, first, last);
        add("Skiing", date(2026, 12, 26), date(2027, 2, 2));
        assert_eq!(bars(&store, DECEMBER), ".........................[=====");
        assert_eq!(bars(&store, JANUARY), "=".repeat(31));
        assert_eq!(bars(&store, date(2027, 2, 9))[..4], *"=]..");
        assert_eq!(bars(&store, date(2027, 3, 9)), ".".repeat(31));
    }

    #[test]
    fn bars_that_overlap_are_one_and_neighbours_are_two() {
        let store = store();
        let add = |name, first, last| {
            let day = |day| date(2026, 12, day);
            add_date(&store, name, DateKind::TimeOff, day(first), day(last));
        };
        add("Hut", 2, 5);
        add("Cold", 4, 7);
        add("Within", 5, 5);
        add("Lake", 8, 9);
        add("Move", 12, 12);
        assert_eq!(bars(&store, DECEMBER)[..13], *".[====][]..o.");
    }

    #[test]
    fn a_day_carries_all_its_dates() {
        let store = store();
        let last = date(2026, 12, 31);
        let new_year = date(2027, 1, 1);
        add_date(&store, "Night run", DateKind::Race, last, new_year);
        add_date(&store, "Camp", DateKind::Note, last, last);
        add_date(&store, "Relay", DateKind::Race, new_year, new_year);
        let names = |day: &MonthDay| {
            let names = day.dates.iter().map(|date| date.draft.name.clone());
            (
                names.collect::<Vec<_>>().join(" "),
                day.has_race,
                day.has_note,
            )
        };
        let december = month(&store, DECEMBER).days;
        assert_eq!(
            names(&december[30]),
            ("Night run Camp".to_owned(), true, true)
        );
        assert_eq!(names(&december[29]), (String::new(), false, false));
        let january = month(&store, JANUARY).days;
        assert_eq!(
            names(&january[0]),
            ("Night run Relay".to_owned(), true, false)
        );
        assert_eq!(names(&january[1]).0, "");
    }

    #[test]
    fn weeks_are_the_rows_of_the_month() {
        let store = store();
        // It holds New Year, so it is a row of both months.
        let monday = date(2026, 12, 28);
        let week = WeekDraft {
            is_key: true,
            is_lighter: true,
            ..WeekDraft::default()
        };
        save_week(&store, &edit(monday), monday, week).unwrap();
        let marked = |day| {
            let weeks = month(&store, day).weeks.into_iter();
            weeks
                .map(|week| (week.is_key, week.is_lighter))
                .collect::<Vec<_>>()
        };
        let none = (false, false);
        let both = (true, true);
        assert_eq!(marked(DECEMBER), [none, none, none, none, both]);
        assert_eq!(marked(JANUARY), [both, none, none, none, none]);
        // Four rows, and six.
        assert_eq!(marked(date(2027, 2, 1)).len(), 4);
        assert_eq!(marked(date(2027, 8, 1)).len(), 6);
    }

    #[test]
    fn marks_go_to_hard_and_long_workouts_when_there_are_too_many() {
        let store = store();
        add_weeks(&store, &[date(2026, 12, 7)]);
        let day = date(2026, 12, 10);
        let add = |kind, minutes, is_hard| {
            let draft = WorkoutDraft {
                minutes,
                is_hard,
                ..workout(day, kind)
            };
            add_workout(&store, draft);
        };
        let marked = || {
            let day = month(&store, day).days.swap_remove(9);
            let marked = day.workouts.iter().map(|w| w.has_mark);
            (marked.collect::<Vec<_>>(), day.has_more)
        };
        add(Kind::Rest, None, false);
        add(Kind::Strength, None, false);
        add(Kind::Bike, Some(90), false);
        add(Kind::Run, Some(30), false);
        assert_eq!(marked(), (vec![false, true, true, true], false));
        add(Kind::Run, Some(20), true);
        assert_eq!(marked(), (vec![false, false, true, false, true], true));
    }

    #[test]
    fn a_mark_says_what_became_of_a_workout() {
        let store = store();
        let day = |day| date(2026, 12, day);
        add_weeks(&store, &[day(7)]);
        let ids = [7, 8, 9].map(|d| add_workout(&store, workout(day(d), Kind::Run)));
        let states = || {
            let days = month(&store, DECEMBER).days;
            [7, 8, 9].map(|day: usize| days[day - 1].workouts[0].state)
        };
        // Nothing is known without Garmin.
        assert_eq!(states(), [MarkState::Planned; 3]);
        publish(&store, &done(1, day(7), "running", 40, 6000));
        metric::set_complete(store.conn(), activity::COMPLETE, day(1)..DECEMBER).unwrap();
        let [_, missed, today] = &ids;
        let planned = MarkState::Planned;
        assert_eq!(states(), [MarkState::Done, MarkState::NotDone, planned]);
        for id in [missed, today] {
            note(store.conn(), Uuid::now_v7(), 1, id, How::Skipped, None).unwrap();
        }
        let skipped = MarkState::Skipped;
        assert_eq!(states(), [MarkState::Done, skipped, skipped]);
    }

    #[test]
    fn days_are_picked_first_and_then_last() {
        let day = |day| date(2026, 12, day);
        let picked = |first, last, awaits_last| PickedDays {
            first: day(first),
            last: day(last),
            awaits_last,
        };
        let tapped = |days: &[i8]| {
            // What was there is replaced.
            let start = picked(20, 25, false);
            days.iter().fold(start, |days, tap| days.tap(day(*tap)))
        };
        assert_eq!(tapped(&[22]), picked(22, 22, true));
        assert_eq!(tapped(&[22, 24]), picked(22, 24, false));
        assert_eq!(tapped(&[22, 22]), picked(22, 22, false));
        // Before the first day, and after both.
        assert_eq!(tapped(&[22, 10]), picked(10, 10, true));
        assert_eq!(tapped(&[22, 10, 12]), picked(10, 12, false));
        assert_eq!(tapped(&[22, 24, 26]), picked(26, 26, true));
    }

    #[test]
    fn the_calendar_is_remembered() {
        let store = Store::open_in_memory(&[setting::MIGRATIONS]).unwrap();
        assert!(!shows_calendar(&store).unwrap());
        set_shows_calendar(&store, true).unwrap();
        assert!(shows_calendar(&store).unwrap());
    }
}
