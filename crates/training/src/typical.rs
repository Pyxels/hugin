//! Typical weeks, from which the weeks of the plan are filled.

use hugin_store::Store;
use jiff::civil::{Date, Weekday};
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use crate::edit::written;
use crate::plan::{Kind, Source, WorkoutDraft, filled, monday_of};
use crate::refill::{Edit, OwnChanges, refill};
use crate::size::{self, OnFoot, SizeChange, Sizes};
use crate::{Number, TrainingError};

#[derive(Debug, Clone, PartialEq)]
pub struct TypicalWeek {
    pub id: String,
    /// Whether it fills all weeks with a goal that name no other.
    pub is_usual: bool,
    pub draft: TypicalWeekDraft,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TypicalWeekDraft {
    pub name: String,
    /// By weekday, then in the order they were entered.
    pub workouts: Vec<TypicalWorkout>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypicalWorkout {
    /// None for a new one. It ties the workouts filled from it to it.
    pub id: Option<String>,
    #[serde(with = "weekday")]
    pub weekday: Weekday,
    /// It takes the longest day of the week. Only an easy run or hike can be it.
    pub is_long: bool,
    pub kind: Kind,
    pub is_hard: bool,
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
    pub note: Option<String>,
}

impl TypicalWeek {
    /// How a week uses it. The usual one fills by itself only what has a goal.
    pub(crate) fn as_source(&self, has_goal: bool) -> Source {
        if self.is_usual && has_goal {
            Source::Usual
        } else {
            Source::Other(self.id.clone())
        }
    }
}

/// As its number from Monday, 1.
mod weekday {
    use jiff::civil::Weekday;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(day: &Weekday, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i8(day.to_monday_one_offset())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Weekday, D::Error> {
        Weekday::from_monday_one_offset(i8::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl TypicalWeekDraft {
    /// What its workouts on foot add up to. None if they have neither times nor distances.
    pub fn on_foot(&self) -> Option<OnFoot> {
        let sizes = self.sizes();
        sizes.on_foot(sizes.number(Number::WeekMinutes))
    }

    /// From this one to `after`, as long as something is left there.
    pub fn change_to(&self, after: &Self) -> Option<SizeChange> {
        size::change(Some(self.sizes()), Some(after.sizes())).filter(|c| c.after > Some(0))
    }

    pub(crate) fn sizes(&self) -> Sizes {
        let on_foot = self.workouts.iter().filter(|w| w.kind.is_on_foot());
        Sizes::of(on_foot.map(|w| (w.minutes, w.distance)))
    }

    /// The same as a goal for the hours. None if there are none, or a run or hike has no time.
    pub(crate) fn hours(&self) -> Option<u32> {
        self.sizes().whole(Number::WeekMinutes)
    }
}

/// Whether a workout can be the long one of a typical week.
pub fn can_be_long(kind: Kind, is_hard: bool) -> bool {
    !is_hard && matches!(kind, Kind::Run | Kind::Hike)
}

impl TypicalWorkout {
    pub(crate) fn on(&self, day: Date) -> WorkoutDraft {
        WorkoutDraft {
            day,
            kind: self.kind,
            is_hard: self.is_hard,
            minutes: self.minutes,
            distance: self.distance,
            climb: self.climb,
            note: self.note.clone(),
        }
    }

    /// Without what a rest cannot have, and without the mark of the long one on a workout that cannot
    /// be it.
    pub fn checked(self) -> Result<Self, TrainingError> {
        let workout = self.on(Date::ZERO).checked()?;
        Ok(Self {
            id: self.id,
            weekday: self.weekday,
            is_long: self.is_long && can_be_long(workout.kind, workout.is_hard),
            kind: workout.kind,
            is_hard: workout.is_hard,
            minutes: workout.minutes,
            distance: workout.distance,
            climb: workout.climb,
            note: workout.note,
        })
    }
}

impl TypicalWeekDraft {
    fn checked(self) -> Result<Self, TrainingError> {
        let name = filled(Some(self.name)).ok_or(TrainingError::TypicalWeekNameMissing)?;
        let workouts = self.workouts.into_iter().map(TypicalWorkout::checked);
        let workouts = workouts.collect::<Result<Vec<_>, _>>()?;
        if workouts.iter().filter(|w| w.is_long).count() > 1 {
            return Err(TrainingError::SeveralLongWorkouts);
        }
        Ok(Self { name, workouts })
    }
}

/// All typical weeks, the usual one first and the others by name.
pub fn typical_weeks(store: &Store) -> Result<Vec<TypicalWeek>, TrainingError> {
    Ok(load(store.conn())?)
}

/// Changes the typical week `id`, or adds one that is new, and fits the weeks to come that use it. The
/// first one is the usual one. A workout missing in the draft is deleted.
pub fn save_typical_week(
    store: &Store,
    edit: &Edit,
    id: &str,
    draft: TypicalWeekDraft,
) -> Result<(), TrainingError> {
    let mut draft = draft.checked()?;
    let tx = store.transaction()?;
    let before = load(&tx)?.into_iter().find(|week| week.id == id);
    let changed = tx.execute(
        "INSERT INTO typical_week (id, name, updated_at, is_usual) VALUES (?1, ?2, ?3, NOT EXISTS (
             SELECT 1 FROM typical_week WHERE is_usual AND deleted_at IS NULL))
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, updated_at = excluded.updated_at
         WHERE deleted_at IS NULL",
        (id, &draft.name, edit.now),
    )?;
    written(changed)?;
    let before = before.map(|week| week.draft.workouts).unwrap_or_default();
    for old in &before {
        if !draft.workouts.iter().any(|workout| workout.id == old.id) {
            tx.execute(
                "UPDATE typical_workout SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2",
                (edit.now, &old.id),
            )?;
        }
    }
    for workout in &mut draft.workouts {
        let workout_id = workout.id.take();
        let workout_id = workout_id.unwrap_or_else(|| (edit.new_id)().to_string());
        write_workout(&tx, edit.now, id, &workout_id, workout)?;
        workout.id = Some(workout_id);
    }
    // In the order of the store, which a form need not keep.
    let after = load(&tx)?.into_iter().find(|week| week.id == id);
    let is_same = after.is_some_and(|week| week.draft.workouts == before);
    refill(tx, edit, OwnChanges::Keep, |plan, monday| {
        let mut typical = plan.week(monday).and_then(|week| plan.typical_of(week));
        // One saved as it was still fills what is empty.
        let mut workouts = plan.workouts.iter();
        let is_filled = workouts.any(|w| monday_of(w.draft.day) == monday && w.race.is_none());
        typical.take_if(|typical| typical.id == id).is_some() && !(is_same && is_filled)
    })
}

/// Makes the typical week `id` the usual one, and fits the weeks to come that use the usual one.
pub fn set_usual_week(store: &Store, edit: &Edit, id: &str) -> Result<(), TrainingError> {
    let tx = store.transaction()?;
    let changed = tx.execute(
        "UPDATE typical_week SET updated_at = ?1, is_usual = 1 WHERE id = ?2 AND deleted_at IS NULL",
        (edit.now, id),
    )?;
    written(changed)?;
    tx.execute(
        "UPDATE typical_week SET updated_at = ?1, is_usual = 0 WHERE id <> ?2 AND is_usual",
        (edit.now, id),
    )?;
    refill(tx, edit, OwnChanges::Keep, |plan, monday| {
        plan.week(monday)
            .is_some_and(|week| week.source == Source::Usual)
    })
}

/// Deletes a typical week. The weeks of the plan that used it keep their workouts. Those with the
/// usual one are filled again once there is another.
pub fn delete_typical_week(store: &Store, now: i64, id: &str) -> Result<(), TrainingError> {
    let tx = store.transaction()?;
    for statement in [
        "UPDATE typical_week SET updated_at = ?1, deleted_at = ?1, is_usual = 0
         WHERE id = ?2 AND deleted_at IS NULL",
        "UPDATE typical_workout SET updated_at = ?1, deleted_at = ?1
         WHERE typical_week = ?2 AND deleted_at IS NULL",
        "UPDATE plan_week SET updated_at = ?1, typical_week = NULL, is_unfilled = 1
         WHERE typical_week = ?2",
    ] {
        tx.execute(statement, (now, id))?;
    }
    Ok(tx.commit()?)
}

fn write_workout(
    conn: &Connection,
    now: i64,
    week: &str,
    id: &str,
    workout: &TypicalWorkout,
) -> Result<(), TrainingError> {
    let changed = conn.execute(
        "INSERT INTO typical_workout (id, typical_week, weekday, is_long, kind, is_hard, minutes,
             distance, climb, note, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (id) DO UPDATE SET weekday = excluded.weekday, is_long = excluded.is_long,
             kind = excluded.kind, is_hard = excluded.is_hard, minutes = excluded.minutes,
             distance = excluded.distance, climb = excluded.climb, note = excluded.note,
             updated_at = excluded.updated_at
         WHERE deleted_at IS NULL AND typical_week = excluded.typical_week",
        params![
            id,
            week,
            workout.weekday.to_monday_one_offset(),
            workout.is_long,
            workout.kind.name(),
            workout.is_hard,
            workout.minutes,
            workout.distance,
            workout.climb,
            &workout.note,
            now,
        ],
    )?;
    written(changed)
}

pub(crate) fn load(conn: &Connection) -> rusqlite::Result<Vec<TypicalWeek>> {
    let workout = |row: &Row<'_>| {
        let weekday = Weekday::from_monday_one_offset(row.get(1)?);
        Ok(TypicalWorkout {
            id: row.get(0)?,
            weekday: weekday.map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    1,
                    rusqlite::types::Type::Integer,
                    Box::new(e),
                )
            })?,
            is_long: row.get(2)?,
            kind: row.get(3)?,
            is_hard: row.get(4)?,
            minutes: row.get(5)?,
            distance: row.get(6)?,
            climb: row.get(7)?,
            note: row.get(8)?,
        })
    };
    let mut weeks = conn
        .prepare(
            "SELECT id, name, is_usual FROM typical_week
             WHERE deleted_at IS NULL ORDER BY is_usual DESC, name, id",
        )?
        .query_map((), |row| {
            Ok(TypicalWeek {
                id: row.get(0)?,
                is_usual: row.get(2)?,
                draft: TypicalWeekDraft {
                    name: row.get(1)?,
                    workouts: Vec::new(),
                },
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut workouts = conn.prepare(
        "SELECT id, weekday, is_long, kind, is_hard, minutes, distance, climb, note
         FROM typical_workout WHERE typical_week = ?1 AND deleted_at IS NULL
         ORDER BY weekday, id",
    )?;
    for week in &mut weeks {
        week.draft.workouts = workouts
            .query_map([&week.id], workout)?
            .collect::<Result<_, _>>()?;
    }
    Ok(weeks)
}
