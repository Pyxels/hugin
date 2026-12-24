//! What a plan is made of, and reading it from the store.

use std::mem;

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, Row};
use serde::{Deserialize, Serialize};

use crate::adapt::{Overlay, Share};
use crate::{Number, TrainingError};

named!(
    /// A race is one on foot. Another is a workout of its sport on a key date.
    Kind: Run "run" Hike "hike" Touring "touring" Bike "bike" Strength "strength" Race "race"
        Rest "rest" Other "other"
);

impl Kind {
    pub(crate) fn is_on_foot(self) -> bool {
        matches!(self, Self::Run | Self::Hike | Self::Race)
    }

    pub(crate) fn climbs(self) -> bool {
        self.is_on_foot() || self == Self::Touring
    }
}

named!(DateKind: Race "race" NoRunning "no_running" Note "note");

/// A week as its form holds it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WeekDraft {
    /// On foot.
    pub minutes: Option<u32>,
    pub climb: Option<u32>,
    /// The distance of its longest day.
    pub longest: Option<u32>,
    pub phase: Option<String>,
    pub note: Option<String>,
    pub is_key: bool,
    pub is_lighter: bool,
    /// The one it is filled from. Without one it stays as it is.
    pub typical_week: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkoutDraft {
    pub day: Date,
    pub kind: Kind,
    pub is_hard: bool,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DateDraft {
    pub name: String,
    pub first_day: Date,
    pub last_day: Date,
    pub kind: DateKind,
    pub note: Option<String>,
}

impl WeekDraft {
    pub(crate) fn checked(mut self) -> Result<Self, TrainingError> {
        Number::WeekMinutes.check(self.minutes)?;
        Number::WeekClimb.check(self.climb)?;
        Number::WeekLongest.check(self.longest)?;
        self.phase = filled(self.phase);
        self.note = filled(self.note);
        Ok(self)
    }
}

impl WorkoutDraft {
    /// A rest day has only a note.
    pub(crate) fn checked(mut self) -> Result<Self, TrainingError> {
        if self.kind == Kind::Rest {
            self.is_hard = false;
            self.minutes = None;
            self.distance = None;
            self.climb = None;
        }
        Number::WorkoutMinutes.check(self.minutes)?;
        Number::WorkoutDistance.check(self.distance)?;
        Number::WorkoutClimb.check(self.climb)?;
        self.note = filled(self.note);
        Ok(self)
    }
}

impl DateDraft {
    /// The last day when the first one moves to `first_day`: it lasts as long as before.
    pub fn last_day_from(&self, first_day: Date) -> Date {
        let days = (self.last_day - self.first_day).get_days();
        first_day.saturating_add(days.days())
    }

    pub(crate) fn checked(mut self) -> Result<Self, TrainingError> {
        self.name = filled(Some(self.name)).ok_or(TrainingError::DateNameMissing)?;
        if self.last_day < self.first_day {
            return Err(TrainingError::DaysReversed);
        }
        self.note = filled(self.note);
        Ok(self)
    }
}

/// The text without space around it, None if nothing is left.
pub(crate) fn filled(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Workout {
    pub id: String,
    pub draft: WorkoutDraft,
    /// As it was planned, if the screens show it otherwise.
    pub planned: Option<WorkoutDraft>,
    /// What it has more than planned, for missed ones.
    pub added: Option<Share>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyDate {
    pub id: String,
    pub draft: DateDraft,
}

/// The whole plan as it was made: weeks by their Monday, the rest by day and then in the order it
/// was entered. A filled workout has the place of its typical one.
pub(crate) struct Plan {
    pub weeks: Vec<(Date, WeekDraft)>,
    pub workouts: Vec<Workout>,
    pub dates: Vec<KeyDate>,
}

impl Plan {
    /// With what adapting and the user made of the workouts, as the screens show it.
    pub fn adapted(conn: &Connection) -> rusqlite::Result<Self> {
        let mut plan = Self::load(conn)?;
        let overlay = Overlay::load(conn)?;
        for workout in &mut plan.workouts {
            let shown = overlay.shown(workout);
            workout.added = overlay.share(workout, &shown);
            if shown != workout.draft {
                workout.planned = Some(mem::replace(&mut workout.draft, shown));
            }
        }
        Ok(plan)
    }

    pub fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let week = |row: &Row<'_>| {
            let draft = WeekDraft {
                minutes: row.get(1)?,
                climb: row.get(2)?,
                longest: row.get(3)?,
                phase: row.get(4)?,
                note: row.get(5)?,
                is_key: row.get(6)?,
                is_lighter: row.get(7)?,
                typical_week: row.get(8)?,
            };
            Ok((row.get(0)?, draft))
        };
        let date = |row: &Row<'_>| {
            Ok(KeyDate {
                id: row.get(0)?,
                draft: DateDraft {
                    name: row.get(1)?,
                    first_day: row.get(2)?,
                    last_day: row.get(3)?,
                    kind: row.get(4)?,
                    note: row.get(5)?,
                },
            })
        };
        Ok(Self {
            weeks: conn
                .prepare(
                    "SELECT monday, minutes, climb, longest, phase, note, is_key, is_lighter,
                         typical_week
                     FROM plan_week WHERE deleted_at IS NULL ORDER BY monday",
                )?
                .query_map((), week)?
                .collect::<Result<_, _>>()?,
            workouts: conn
                .prepare(
                    "SELECT id, day, kind, is_hard, minutes, distance, climb, note
                     FROM plan_workout WHERE deleted_at IS NULL
                     ORDER BY day, coalesce(typical_workout, id), id",
                )?
                .query_map((), workout_of)?
                .collect::<Result<_, _>>()?,
            dates: conn
                .prepare(
                    "SELECT id, name, first_day, last_day, kind, note
                     FROM plan_date WHERE deleted_at IS NULL ORDER BY first_day, id",
                )?
                .query_map((), date)?
                .collect::<Result<_, _>>()?,
        })
    }
}

/// From the first columns: id, day, kind, is_hard, minutes, distance, climb and note.
pub(crate) fn workout_of(row: &Row<'_>) -> rusqlite::Result<Workout> {
    Ok(Workout {
        id: row.get(0)?,
        draft: WorkoutDraft {
            day: row.get(1)?,
            kind: row.get(2)?,
            is_hard: row.get(3)?,
            minutes: row.get(4)?,
            distance: row.get(5)?,
            climb: row.get(6)?,
            note: row.get(7)?,
        },
        planned: None,
        added: None,
    })
}

pub(crate) fn monday_of(day: Date) -> Date {
    day.saturating_sub(i32::from(day.weekday().to_monday_zero_offset()).days())
}

pub(crate) fn sunday_of(monday: Date) -> Date {
    monday.saturating_add(6.days())
}
