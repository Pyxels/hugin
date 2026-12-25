//! Days as the screens draw them: a column with a part for each workout.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::activity::Activity;
use crate::actual::{Actual, Completing, Outcome};
use crate::plan::{DateDraft, DateKind, Kind, Plan, Workout, WorkoutDraft};
use crate::typical::{TypicalWeekDraft, TypicalWorkout};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub day: Date,
    /// Of the day, from the ground up. A rest is one without a size.
    pub parts: Vec<ColumnPart>,
    /// The name of the race that is on.
    pub race: Option<String>,
    pub time_off: Option<String>,
    pub note: Option<String>,
    /// Of what is planned and done together, else of what was missed or skipped. None if nothing
    /// says a time.
    #[serde(default)]
    pub minutes: Option<u32>,
    /// The distance of the same ones, while nothing says a time.
    #[serde(default)]
    pub metres: Option<u32>,
    /// Whether some of them have no such value, so that it is at least this.
    #[serde(default)]
    pub is_least: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnPart {
    /// None for what was done beside the plan.
    pub workout: Option<String>,
    pub kind: Kind,
    pub is_hard: bool,
    pub is_race: bool,
    #[serde(default)]
    pub is_long: bool,
    pub state: PartState,
    /// As done, else as planned, else a guess.
    pub minutes: u32,
    pub is_guess: bool,
    /// The planned distance, while `minutes` is a guess.
    #[serde(default)]
    pub metres: Option<u32>,
    /// Its height, of the highest column it is drawn with.
    pub share: f64,
    /// How much of `share` was moved here from missed ones.
    pub moved_share: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PartState {
    Planned,
    Done,
    Missed,
    Skipped,
    /// For the watch.
    Waiting,
    /// Its day is over, and nobody knows.
    Unknown,
}

/// The highest column is never of less, so that a short day does not look long.
const LEAST_MINUTES: u32 = 90;

/// What a workout without a time and a distance may take.
const GUESS: u32 = 60;

/// How many metres an hour may lead.
fn metres_an_hour(kind: Kind) -> u32 {
    match kind {
        Kind::Run => 10_000,
        Kind::Bike => 20_000,
        _ => 4000,
    }
}

/// How long a workout takes, and whether that is a guess.
fn minutes(draft: &WorkoutDraft) -> (u32, bool) {
    match (draft.minutes, draft.distance) {
        _ if draft.kind == Kind::Rest => (0, false),
        (Some(minutes), _) => (minutes, false),
        (None, Some(metres @ 1..)) => (metres * 60 / metres_an_hour(draft.kind), true),
        (None, _) => (GUESS, true),
    }
}

/// The time it has, or what its distance usually takes. None if it has neither.
pub(crate) fn usual_minutes(draft: &WorkoutDraft) -> Option<u32> {
    let has_size = draft.minutes.is_some() || draft.distance > Some(0);
    has_size.then(|| minutes(draft).0)
}

fn part(workout: &Workout, outcome: Option<Outcome>) -> ColumnPart {
    let (planned, is_guess) = minutes(&workout.draft);
    let (state, done) = match outcome {
        None | Some(Outcome::Ahead) => (PartState::Planned, None),
        Some(Outcome::Waiting) => (PartState::Waiting, None),
        Some(Outcome::Unknown) => (PartState::Unknown, None),
        Some(Outcome::NotDone) => (PartState::Missed, None),
        Some(Outcome::Skipped) => (PartState::Skipped, None),
        Some(Outcome::Done { activity, .. }) => {
            (PartState::Done, activity.and_then(|a| a.minutes()))
        }
    };
    let added = workout
        .added
        .as_ref()
        .map_or(0, |added| added.amount.minutes);
    ColumnPart {
        workout: Some(workout.id.clone()),
        kind: workout.draft.kind,
        is_hard: workout.draft.is_hard,
        is_race: workout.race.is_some(),
        is_long: workout.is_long(),
        state,
        minutes: done.unwrap_or(planned),
        is_guess: is_guess && done.is_none(),
        metres: (workout.draft.distance).filter(|_| is_guess && done.is_none()),
        share: 0.0,
        // In minutes until it is scaled.
        moved_share: f64::from(if done.is_none() { added } else { 0 }),
    }
}

fn extra(activity: &Activity) -> ColumnPart {
    ColumnPart {
        workout: None,
        kind: activity.kind,
        is_hard: false,
        is_race: false,
        is_long: false,
        state: PartState::Done,
        minutes: activity.minutes().unwrap_or(0),
        is_guess: activity.minutes().is_none(),
        metres: None,
        share: 0.0,
        moved_share: 0.0,
    }
}

/// `days` of a plan as the screens show it, not yet scaled.
pub(crate) fn columns(
    plan: &Plan,
    actual: &Actual,
    completing: &Completing<'_>,
    days: impl Iterator<Item = Date>,
    today: Date,
) -> Vec<Column> {
    let column = |day| {
        let workouts = plan.workouts.iter().filter(|w| w.draft.day == day);
        let workouts = workouts.map(|w| part(w, actual.outcome(w, completing, today)));
        let extras = actual.extras(day, completing);
        let named = |kind| {
            let is_shown = |date: &&DateDraft| date.kind == kind && date.covers(day);
            let mut dates = plan.dates.iter().map(|date| &date.draft).filter(is_shown);
            dates.next().map(|date| date.name.clone())
        };
        Column {
            day,
            parts: workouts.chain(extras.map(extra)).collect(),
            race: named(DateKind::Race),
            time_off: named(DateKind::TimeOff),
            note: named(DateKind::Note),
            minutes: None,
            metres: None,
            is_least: false,
        }
    };
    days.map(column).collect()
}

/// A typical week as seven columns from `monday` on.
pub fn typical_columns(week: &TypicalWeekDraft, monday: Date) -> Vec<Column> {
    let column = |offset: i8| {
        let day = monday.saturating_add(i32::from(offset).days());
        let on_day = week.workouts.iter().filter(|w| w.weekday == day.weekday());
        let workout = |w: &TypicalWorkout| Workout {
            id: String::new(),
            race: None,
            draft: w.on(day),
            planned: None,
            added: None,
            is_long_one: w.is_long,
        };
        let parts = on_day.map(|w| ColumnPart {
            workout: w.id.clone(),
            ..part(&workout(w), None)
        });
        Column {
            day,
            parts: parts.collect(),
            race: None,
            time_off: None,
            note: None,
            minutes: None,
            metres: None,
            is_least: false,
        }
    };
    let mut columns: Vec<_> = (0..7).map(column).collect();
    scale(&mut columns.iter_mut().collect::<Vec<_>>());
    columns
}

/// Adds up the columns that are drawn together and gives their parts their heights.
pub(crate) fn scale(columns: &mut [&mut Column]) {
    let height = |column: &Column| column.parts.iter().map(|part| part.minutes).sum();
    let most = columns.iter().map(|column| height(column)).max();
    let most = f64::from(most.unwrap_or(0).max(LEAST_MINUTES));
    for column in columns.iter_mut() {
        let parts = &column.parts;
        let is_left =
            |part: &&ColumnPart| matches!(part.state, PartState::Missed | PartState::Skipped);
        let drawn = || parts.iter().filter(|part| part.kind != Kind::Rest);
        let counts = drawn().any(|part| !is_left(&part));
        let counted = || drawn().filter(|part| !counts || !is_left(part));
        let sum = |size: &dyn Fn(&ColumnPart) -> Option<u32>| {
            Some(counted().filter_map(size).sum()).filter(|sum| *sum > 0)
        };
        let minutes = sum(&|part| (!part.is_guess).then_some(part.minutes));
        let metres = sum(&|part| part.metres).filter(|_| minutes.is_none());
        // Strength has no distance to lack.
        let has_no_distance = |kind| matches!(kind, Kind::Strength | Kind::Other);
        let is_least = match metres {
            Some(_) => counted().any(|p| p.metres.is_none() && !has_no_distance(p.kind)),
            None => minutes.is_some() && counted().any(|part| part.is_guess),
        };
        column.minutes = minutes;
        column.metres = metres;
        column.is_least = is_least;
    }
    for part in columns.iter_mut().flat_map(|column| &mut column.parts) {
        part.share = f64::from(part.minutes) / most;
        part.moved_share /= most;
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::Weekday::Tuesday;
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_day_that_lacks_a_time_is_at_least_that() {
        let sized = |kind, minutes, distance| TypicalWorkout {
            minutes,
            distance,
            ..crate::fixture::typical(Tuesday, kind, 0, 0, 0)
        };
        let run = |minutes, distance| sized(Kind::Run, minutes, distance);
        let strength = sized(Kind::Strength, None, None);
        for (workouts, expected) in [
            (vec![run(Some(50), None)], (Some(50), None, false)),
            (
                vec![run(Some(50), None), run(None, Some(8000))],
                (Some(50), None, true),
            ),
            (
                vec![run(Some(50), None), strength.clone()],
                (Some(50), None, true),
            ),
            (
                vec![run(None, Some(8000)), strength],
                (None, Some(8000), false),
            ),
            (
                vec![run(None, Some(8000)), run(None, None)],
                (None, Some(8000), true),
            ),
            (vec![run(None, None)], (None, None, false)),
            (vec![sized(Kind::Rest, None, None)], (None, None, false)),
        ] {
            let week = TypicalWeekDraft {
                name: "Build".to_owned(),
                workouts: workouts.clone(),
            };
            let tuesday = typical_columns(&week, date(2026, 12, 28)).remove(1);
            let shown = (tuesday.minutes, tuesday.metres, tuesday.is_least);
            assert_eq!(shown, expected, "{workouts:?}");
        }
    }
}
