//! What a plan is made of, and reading it from the store.

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use rusqlite::{Connection, Row};

use crate::{Number, TrainingError};

/// An enum whose variants have the same names in the store and in the file.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident: $($variant:ident $text:literal)*) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub enum $name { $($variant,)* }

        impl $name {
            pub(crate) fn name(self) -> &'static str {
                match self { $(Self::$variant => $text,)* }
            }

            pub(crate) fn named(name: &str) -> Option<Self> {
                match name { $($text => Some(Self::$variant),)* _ => None }
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                Self::named(value.as_str()?).ok_or(FromSqlError::InvalidType)
            }
        }
    };
}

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
#[derive(Debug, Clone, Default, PartialEq)]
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkoutDraft {
    pub day: Date,
    pub kind: Kind,
    pub is_hard: bool,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyDate {
    pub id: String,
    pub draft: DateDraft,
}

/// The whole plan: weeks by their Monday, the rest by day and then in the order it was entered.
pub(crate) struct Plan {
    pub weeks: Vec<(Date, WeekDraft)>,
    pub workouts: Vec<Workout>,
    pub dates: Vec<KeyDate>,
}

impl Plan {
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
            };
            Ok((row.get(0)?, draft))
        };
        let workout = |row: &Row<'_>| {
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
            })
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
                    "SELECT monday, minutes, climb, longest, phase, note, is_key, is_lighter
                     FROM plan_week WHERE deleted_at IS NULL ORDER BY monday",
                )?
                .query_map((), week)?
                .collect::<Result<_, _>>()?,
            workouts: conn
                .prepare(
                    "SELECT id, day, kind, is_hard, minutes, distance, climb, note
                     FROM plan_workout WHERE deleted_at IS NULL ORDER BY day, id",
                )?
                .query_map((), workout)?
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

pub(crate) fn monday_of(day: Date) -> Date {
    day.saturating_sub(i32::from(day.weekday().to_monday_zero_offset()).days())
}

pub(crate) fn sunday_of(monday: Date) -> Date {
    monday.saturating_add(6.days())
}
