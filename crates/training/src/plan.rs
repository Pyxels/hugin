//! What a plan is made of, and reading it from the store.

use std::mem;

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, Row};
use serde::{Deserialize, Serialize};

use crate::adapt::{Overlay, Share};
use crate::size::Sizes;
use crate::typical::{self, TypicalWeek, can_be_long};
use crate::{Number, TrainingError};

named!(
    Kind: Run "run" Hike "hike" Touring "touring" Bike "bike" Strength "strength" Rest "rest"
        Other "other"
);

impl Kind {
    pub(crate) fn is_on_foot(self) -> bool {
        matches!(self, Self::Run | Self::Hike)
    }

    /// Whether one of them takes the place of the other on a day.
    pub(crate) fn is_like(self, other: Self) -> bool {
        self == other || (self.is_on_foot() && other.is_on_foot())
    }

    pub(crate) fn climbs(self) -> bool {
        self.is_on_foot() || self == Self::Touring
    }
}

named!(
    /// Time off clears what is filled in on its days.
    DateKind: Race "race" TimeOff "no_running" Note "note"
);

/// Where the workouts of a week come from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum Source {
    /// The usual week of the plan, once the week has a goal.
    #[default]
    Usual,
    /// The typical week with this id, with a goal or not.
    Other(String),
    /// It is filled by hand only.
    None,
}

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
    pub source: Source,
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
    /// Of a race, as the next ones. It is the workout of its first day.
    pub sport: Option<Kind>,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
}

impl WeekDraft {
    pub(crate) fn has_goal(&self) -> bool {
        let goals = [self.minutes, self.climb, self.longest];
        goals.into_iter().any(|goal| goal > Some(0))
    }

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
        if self.kind == DateKind::Race {
            let sport = self.sport.filter(|sport| *sport != Kind::Rest);
            self.sport = Some(sport.unwrap_or(Kind::Run));
        } else {
            self.sport = None;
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

/// The text without space around it, None if nothing is left.
pub(crate) fn filled(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Workout {
    /// That of its date for a race.
    pub id: String,
    /// The name of the race it is.
    pub race: Option<String>,
    pub draft: WorkoutDraft,
    /// As it was planned, if the screens show it otherwise.
    pub planned: Option<WorkoutDraft>,
    /// What it has more than planned, for missed ones.
    pub added: Option<Share>,
    /// Whether it is the long one of its typical week.
    pub is_long_one: bool,
}

/// From here on a workout is a long one.
const LONG: u32 = 90;

impl Workout {
    /// Whether it is called a long run or hike.
    pub fn is_long(&self) -> bool {
        let is_long = self.is_long_one || self.takes_long();
        is_long && can_be_long(self.draft.kind, self.draft.is_hard)
    }

    pub(crate) fn takes_long(&self) -> bool {
        self.draft.minutes >= Some(LONG)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyDate {
    pub id: String,
    pub draft: DateDraft,
}

/// Every workout there is, a race as that of its first day.
pub(crate) const WORKOUTS: &str = "(
    SELECT id, day, kind, is_hard, minutes, distance, climb, note, NULL AS race, state,
        typical_workout, filled_day
    FROM plan_workout WHERE deleted_at IS NULL
    UNION ALL
    SELECT id, first_day, sport, 1, minutes, distance, climb, note, name, 'own', NULL, NULL
    FROM plan_date WHERE kind = 'race' AND deleted_at IS NULL)";

/// The whole plan as it was made: weeks by their Monday, the rest by day and then in the order it
/// was entered, races first. A filled workout has the place of its typical one.
pub(crate) struct Plan {
    pub weeks: Vec<(Date, WeekDraft)>,
    pub workouts: Vec<Workout>,
    pub dates: Vec<KeyDate>,
    pub typical: Vec<TypicalWeek>,
}

impl Plan {
    pub fn week(&self, monday: Date) -> Option<&WeekDraft> {
        let mut weeks = self.weeks.iter();
        weeks.find(|(m, _)| *m == monday).map(|(_, week)| week)
    }

    pub fn sizes(&self, monday: Date) -> Sizes {
        let goal = self.week(monday).and_then(|week| week.minutes);
        let workouts = self.workouts.iter().map(|w| &w.draft);
        let on_foot = workouts.filter(|w| w.kind.is_on_foot() && monday_of(w.day) == monday);
        Sizes::of(goal, on_foot.map(|w| (w.minutes, w.distance)))
    }

    /// The typical week that `week` is filled from.
    pub fn typical_of(&self, week: &WeekDraft) -> Option<&TypicalWeek> {
        let mut typical = self.typical.iter();
        match &week.source {
            Source::Usual => typical.find(|typical| typical.is_usual && week.has_goal()),
            Source::Other(id) => typical.find(|typical| typical.id == *id),
            Source::None => None,
        }
    }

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
                source: match row.get(8)? {
                    Some(id) => Source::Other(id),
                    None if row.get(9)? => Source::None,
                    None => Source::Usual,
                },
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
                    sport: row.get(6)?,
                    minutes: row.get(7)?,
                    distance: row.get(8)?,
                    climb: row.get(9)?,
                },
            })
        };
        Ok(Self {
            typical: typical::load(conn)?,
            weeks: conn
                .prepare(
                    "SELECT monday, minutes, climb, longest, phase, note, is_key, is_lighter,
                         typical_week, is_unfilled
                     FROM plan_week WHERE deleted_at IS NULL ORDER BY monday",
                )?
                .query_map((), week)?
                .collect::<Result<_, _>>()?,
            workouts: conn
                .prepare(&format!(
                    "SELECT id, day, kind, is_hard, minutes, distance, climb, note, race,
                         typical_workout IN (SELECT id FROM typical_workout WHERE is_long)
                     FROM {WORKOUTS}
                     ORDER BY day, race IS NULL, coalesce(typical_workout, id), id"
                ))?
                .query_map((), |row| {
                    Ok(Workout {
                        is_long_one: row.get::<_, Option<bool>>(9)?.unwrap_or(false),
                        ..workout_of(row)?
                    })
                })?
                .collect::<Result<_, _>>()?,
            dates: conn
                .prepare(
                    "SELECT id, name, first_day, last_day, kind, note, sport, minutes, distance,
                         climb
                     FROM plan_date WHERE deleted_at IS NULL ORDER BY first_day, id",
                )?
                .query_map((), date)?
                .collect::<Result<_, _>>()?,
        })
    }
}

/// From the first columns: id, day, kind, is_hard, minutes, distance, climb, note and race.
pub(crate) fn workout_of(row: &Row<'_>) -> rusqlite::Result<Workout> {
    Ok(Workout {
        id: row.get(0)?,
        race: row.get(8)?,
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
        is_long_one: false,
    })
}

pub(crate) fn monday_of(day: Date) -> Date {
    day.saturating_sub(i32::from(day.weekday().to_monday_zero_offset()).days())
}

pub(crate) fn sunday_of(monday: Date) -> Date {
    monday.saturating_add(6.days())
}
