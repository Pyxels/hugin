//! Days as the screens draw them: a column with a part for each workout.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::activity::Activity;
use crate::actual::{Actual, Completing, Outcome};
use crate::plan::{DateDraft, DateKind, Kind, Plan, Workout, WorkoutDraft};
use crate::typical::TypicalWeekDraft;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub day: Date,
    /// Of the day, from the ground up. A rest is one without a size.
    pub parts: Vec<ColumnPart>,
    /// The name of the race that is on.
    pub race: Option<String>,
    pub time_off: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnPart {
    /// None for what was done beside the plan.
    pub workout: Option<String>,
    pub kind: Kind,
    pub is_hard: bool,
    pub is_race: bool,
    pub state: PartState,
    /// As done, else as planned, else a guess.
    pub minutes: u32,
    pub is_guess: bool,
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
        state,
        minutes: done.unwrap_or(planned),
        is_guess: is_guess && done.is_none(),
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
        state: PartState::Done,
        minutes: activity.minutes().unwrap_or(0),
        is_guess: false,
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
        }
    };
    days.map(column).collect()
}

/// A typical week as seven columns from `monday` on.
pub fn typical_columns(week: &TypicalWeekDraft, monday: Date) -> Vec<Column> {
    let column = |offset: i8| {
        let day = monday.saturating_add(i32::from(offset).days());
        let on_day = week.workouts.iter().filter(|w| w.weekday == day.weekday());
        let workout = |draft| Workout {
            id: String::new(),
            race: None,
            draft,
            planned: None,
            added: None,
        };
        let parts = on_day.map(|w| ColumnPart {
            workout: w.id.clone(),
            ..part(&workout(w.on(day)), None)
        });
        Column {
            day,
            parts: parts.collect(),
            race: None,
            time_off: None,
            note: None,
        }
    };
    let mut columns: Vec<_> = (0..7).map(column).collect();
    scale(&mut columns.iter_mut().collect::<Vec<_>>());
    columns
}

/// Gives the parts of columns that are drawn together their heights.
pub(crate) fn scale(columns: &mut [&mut Column]) {
    let height = |column: &Column| column.parts.iter().map(|part| part.minutes).sum();
    let most = columns.iter().map(|column| height(column)).max();
    let most = f64::from(most.unwrap_or(0).max(LEAST_MINUTES));
    for part in columns.iter_mut().flat_map(|column| &mut column.parts) {
        part.share = f64::from(part.minutes) / most;
        part.moved_share /= most;
    }
}
