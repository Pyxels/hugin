//! Changing the plan, and replacing it with one from a file.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::TrainingError;
use crate::file::PlanFile;
use crate::plan::{DateDraft, WeekDraft, WorkoutDraft, monday_of, sunday_of};

/// Adds a week after the last one and returns its Monday. The first week, and one after a plan
/// that is over, is the week of `today`.
pub fn add_week(store: &Store, id: Uuid, now: i64, today: Date) -> Result<Date, TrainingError> {
    let last: Option<Date> = store.conn().query_row(
        "SELECT max(monday) FROM plan_week WHERE deleted_at IS NULL",
        (),
        |row| row.get(0),
    )?;
    let after = last.map(|monday| monday.saturating_add(7.days()));
    let monday = monday_of(today).max(after.unwrap_or(Date::MIN));
    write_week(store.conn(), id, now, monday, &WeekDraft::default())?;
    Ok(monday)
}

/// Changes the week of `day`, or puts one that is not in the plan into it.
pub fn save_week(
    store: &Store,
    id: Uuid,
    now: i64,
    day: Date,
    draft: WeekDraft,
) -> Result<(), TrainingError> {
    let draft = draft.checked()?;
    Ok(write_week(store.conn(), id, now, monday_of(day), &draft)?)
}

/// Removes the week of `day` with its workouts. Key dates stay.
pub fn delete_week(store: &Store, now: i64, day: Date) -> Result<(), TrainingError> {
    let monday = monday_of(day);
    let tx = store.conn().unchecked_transaction()?;
    tx.execute(
        "UPDATE plan_week SET updated_at = ?1, deleted_at = ?1
         WHERE monday = ?2 AND deleted_at IS NULL",
        (now, monday),
    )?;
    tx.execute(
        "UPDATE plan_workout SET updated_at = ?1, deleted_at = ?1
         WHERE day BETWEEN ?2 AND ?3 AND deleted_at IS NULL",
        (now, monday, sunday_of(monday)),
    )?;
    Ok(tx.commit()?)
}

/// Changes the workout `id`, also to another day, or adds one that is new.
pub fn save_workout(
    store: &Store,
    id: &str,
    now: i64,
    draft: WorkoutDraft,
) -> Result<(), TrainingError> {
    let draft = draft.checked()?;
    let week: Option<bool> = store
        .conn()
        .query_row(
            "SELECT 1 FROM plan_week WHERE monday = ?1 AND deleted_at IS NULL",
            [monday_of(draft.day)],
            |row| row.get(0),
        )
        .optional()?;
    week.ok_or(TrainingError::DayOutsidePlan)?;
    write_workout(store.conn(), id, now, &draft)
}

pub fn delete_workout(store: &Store, now: i64, id: &str) -> Result<(), TrainingError> {
    store.conn().execute(
        "UPDATE plan_workout SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2",
        (now, id),
    )?;
    Ok(())
}

/// Changes the key date `id`, or adds one that is new.
pub fn save_date(store: &Store, id: &str, now: i64, draft: DateDraft) -> Result<(), TrainingError> {
    let draft = draft.checked()?;
    write_date(store.conn(), id, now, &draft)
}

pub fn delete_date(store: &Store, now: i64, id: &str) -> Result<(), TrainingError> {
    store.conn().execute(
        "UPDATE plan_date SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2",
        (now, id),
    )?;
    Ok(())
}

/// Replaces the whole plan, past weeks included. `new_id` gives rising ids, which keep the
/// workouts of a day in the order of the file.
pub fn replace(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    file: &PlanFile,
) -> Result<(), TrainingError> {
    let tx = store.conn().unchecked_transaction()?;
    for table in ["plan_week", "plan_workout", "plan_date"] {
        tx.execute(
            &format!(
                "UPDATE {table} SET updated_at = ?1, deleted_at = ?1 WHERE deleted_at IS NULL"
            ),
            [now],
        )?;
    }
    for (monday, week) in &file.weeks {
        write_week(&tx, new_id(), now, *monday, week)?;
    }
    for workout in &file.workouts {
        write_workout(&tx, &new_id().to_string(), now, workout)?;
    }
    for date in &file.dates {
        write_date(&tx, &new_id().to_string(), now, date)?;
    }
    Ok(tx.commit()?)
}

fn write_week(
    conn: &Connection,
    id: Uuid,
    now: i64,
    monday: Date,
    week: &WeekDraft,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO plan_week (id, monday, minutes, climb, longest, phase, note, is_key,
             is_lighter, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
         ON CONFLICT (monday) DO UPDATE SET minutes = excluded.minutes, climb = excluded.climb,
             longest = excluded.longest, phase = excluded.phase, note = excluded.note,
             is_key = excluded.is_key, is_lighter = excluded.is_lighter,
             updated_at = excluded.updated_at, deleted_at = NULL",
        (
            id.to_string(),
            monday,
            week.minutes,
            week.climb,
            week.longest,
            &week.phase,
            &week.note,
            week.is_key,
            week.is_lighter,
            now,
        ),
    )?;
    Ok(())
}

fn write_workout(
    conn: &Connection,
    id: &str,
    now: i64,
    workout: &WorkoutDraft,
) -> Result<(), TrainingError> {
    let changed = conn.execute(
        "INSERT INTO plan_workout (id, day, kind, is_hard, minutes, distance, climb, note,
             updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (id) DO UPDATE SET day = excluded.day, kind = excluded.kind,
             is_hard = excluded.is_hard, minutes = excluded.minutes,
             distance = excluded.distance, climb = excluded.climb, note = excluded.note,
             updated_at = excluded.updated_at
         WHERE deleted_at IS NULL",
        (
            id,
            workout.day,
            workout.kind.name(),
            workout.is_hard,
            workout.minutes,
            workout.distance,
            workout.climb,
            &workout.note,
            now,
        ),
    )?;
    written(changed)
}

fn write_date(
    conn: &Connection,
    id: &str,
    now: i64,
    date: &DateDraft,
) -> Result<(), TrainingError> {
    let changed = conn.execute(
        "INSERT INTO plan_date (id, name, first_day, last_day, kind, note, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, first_day = excluded.first_day,
             last_day = excluded.last_day, kind = excluded.kind, note = excluded.note,
             updated_at = excluded.updated_at
         WHERE deleted_at IS NULL",
        (
            id,
            &date.name,
            date.first_day,
            date.last_day,
            date.kind.name(),
            &date.note,
            now,
        ),
    )?;
    written(changed)
}

/// Fails for one that was deleted meanwhile, which stays deleted.
fn written(changed: usize) -> Result<(), TrainingError> {
    match changed {
        0 => Err(TrainingError::Deleted),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{add_date, add_weeks, add_workout, store, workout};
    use crate::plan::Plan;
    use crate::{DateKind, Kind, Number, read};

    const MONDAY: Date = date(2026, 12, 28);
    const NEXT: Date = date(2027, 1, 4);

    fn mondays(store: &Store) -> Vec<Date> {
        let weeks = Plan::load(store.conn()).unwrap().weeks;
        weeks.into_iter().map(|(monday, _)| monday).collect()
    }

    #[test]
    fn weeks_are_added_at_the_end_across_the_year() {
        let store = store();
        let add = |today| add_week(&store, Uuid::now_v7(), 1, today).unwrap();
        assert_eq!(add(date(2027, 1, 1)), MONDAY);
        assert_eq!(add(date(2027, 1, 1)), NEXT);
        // The plan is long over.
        assert_eq!(add(date(2027, 3, 3)), date(2027, 3, 1));
        assert_eq!(mondays(&store), [MONDAY, NEXT, date(2027, 3, 1)]);
    }

    #[test]
    fn a_removed_week_takes_its_workouts_along() {
        let store = store();
        add_weeks(&store, &[MONDAY, NEXT]);
        for day in [MONDAY, date(2027, 1, 3), NEXT] {
            add_workout(&store, workout(day, Kind::Run));
        }
        add_date(&store, "Town Run", DateKind::Race, MONDAY, MONDAY);
        delete_week(&store, 2, date(2027, 1, 2)).unwrap();
        // Put back, it is empty.
        add_weeks(&store, &[MONDAY]);
        let plan = Plan::load(store.conn()).unwrap();
        assert_eq!((plan.weeks.len(), plan.dates.len()), (2, 1));
        assert_eq!(plan.workouts.len(), 1);
        assert_eq!(plan.workouts[0].draft.day, NEXT);
    }

    #[test]
    fn a_workout_moves_only_within_the_plan() {
        let store = store();
        add_weeks(&store, &[MONDAY, NEXT]);
        let id = add_workout(&store, workout(MONDAY, Kind::Run));
        let to = |day| save_workout(&store, &id, 2, workout(day, Kind::Run));
        to(date(2027, 1, 10)).unwrap();
        assert!(matches!(
            to(date(2027, 1, 11)),
            Err(TrainingError::DayOutsidePlan)
        ));
        let workouts = Plan::load(store.conn()).unwrap().workouts;
        assert_eq!(workouts.len(), 1);
        assert_eq!(workouts[0].draft.day, date(2027, 1, 10));
    }

    #[test]
    fn a_file_replaces_the_whole_plan() {
        let store = store();
        add_weeks(&store, &[date(2026, 12, 21), MONDAY]);
        add_workout(&store, workout(MONDAY, Kind::Bike));
        add_date(&store, "Town Run", DateKind::Race, MONDAY, MONDAY);
        let file = r#"{"weeks": [{"monday": "2026-12-28", "phase": "Base"}],
            "workouts": [{"day": "2026-12-28", "type": "run"},
                {"day": "2026-12-28", "type": "strength"}]}"#;
        replace(&store, Uuid::now_v7, 2, &read(file.as_bytes()).unwrap()).unwrap();

        let plan = Plan::load(store.conn()).unwrap();
        assert_eq!(mondays(&store), [MONDAY]);
        assert_eq!(plan.weeks[0].1.phase.as_deref(), Some("Base"));
        let kinds: Vec<_> = plan.workouts.iter().map(|w| w.draft.kind).collect();
        assert_eq!(kinds, [Kind::Run, Kind::Strength]);
        assert!(plan.dates.is_empty());
    }

    #[test]
    fn the_first_entry_keeps_its_day() {
        const DAY: i64 = 24 * 60 * 60 * 1000;
        let store = store();
        let since = || {
            let holding = crate::holding(&store).unwrap();
            (holding.count, holding.since)
        };
        assert_eq!(since(), (0, None));
        add_week(&store, Uuid::now_v7(), 9 * DAY, MONDAY).unwrap();
        save_week(
            &store,
            Uuid::now_v7(),
            20 * DAY,
            MONDAY,
            WeekDraft::default(),
        )
        .unwrap();
        assert_eq!(since(), (1, Some(date(1970, 1, 10))));
        let file = read(br#"{"weeks": [{"monday": "2027-01-04"}]}"#).unwrap();
        replace(&store, Uuid::now_v7, 30 * DAY, &file).unwrap();
        assert_eq!(since(), (1, Some(date(1970, 1, 10))));
        delete_week(&store, 40 * DAY, NEXT).unwrap();
        assert_eq!(since(), (0, None));
    }

    #[test]
    fn a_form_is_refused_with_what_is_wrong() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let limit = |result| match result {
            Err(TrainingError::OutOfRange { number, high }) => (number, high),
            other => panic!("{other:?}"),
        };
        let week = |draft| save_week(&store, Uuid::now_v7(), 1, MONDAY, draft);
        let hours = |minutes| {
            week(WeekDraft {
                minutes: Some(minutes),
                ..WeekDraft::default()
            })
        };
        hours(6000).unwrap();
        assert_eq!(limit(hours(6001)), (Number::WeekMinutes, 100));
        let far = WorkoutDraft {
            distance: Some(500_001),
            ..workout(MONDAY, Kind::Run)
        };
        let far = save_workout(&store, "w", 1, far);
        assert_eq!(limit(far), (Number::WorkoutDistance, 500));

        let date = |name: &str, last_day| {
            let draft = DateDraft {
                name: name.to_owned(),
                first_day: NEXT,
                last_day,
                kind: DateKind::Note,
                note: None,
            };
            save_date(&store, "d", 1, draft)
        };
        assert!(matches!(
            date(" ", NEXT),
            Err(TrainingError::DateNameMissing)
        ));
        assert!(matches!(
            date("Away", MONDAY),
            Err(TrainingError::DaysReversed)
        ));
        date("Away", NEXT).unwrap();
        delete_date(&store, 2, "d").unwrap();
        assert!(matches!(date("Away", NEXT), Err(TrainingError::Deleted)));
    }
}
