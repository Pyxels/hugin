//! Changing the plan, and replacing it with one from a file.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::TrainingError;
use crate::actual::carry_over;
use crate::adapt::{ByHand, by_hand};
use crate::file::PlanFile;
use crate::plan::{DateDraft, DateKind, Plan, WeekDraft, WorkoutDraft, monday_of, sunday_of};
use crate::refill::{Edit, Saved, State, refill};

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

/// Changes the week of `day`, or puts one that is not in the plan into it. It is filled if its
/// targets or its typical week change.
pub fn save_week(
    store: &Store,
    edit: &Edit,
    day: Date,
    draft: WeekDraft,
) -> Result<Saved, TrainingError> {
    let draft = draft.checked()?;
    let monday = monday_of(day);
    let tx = store.conn().unchecked_transaction()?;
    if let Some(id) = &draft.typical_week {
        let typical: Option<bool> = tx
            .query_row(
                "SELECT 1 FROM typical_week WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        typical.ok_or(TrainingError::Deleted)?;
    }
    let mut weeks = Plan::load(&tx)?.weeks.into_iter();
    let before = weeks.find(|(m, _)| *m == monday).map(|(_, week)| week);
    write_week(&tx, (edit.new_id)(), edit.now, monday, &draft)?;
    let is_same = before.is_some_and(|before| {
        let input = |week: &WeekDraft| (week.minutes, week.climb, week.longest);
        input(&before) == input(&draft) && before.typical_week == draft.typical_week
    });
    refill(tx, edit, None, |m, _| m == monday && !is_same)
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
        "UPDATE plan_workout SET updated_at = ?1, deleted_at = ?1,
             state = iif(state = 'own' AND filled_day IS NOT NULL, 'removed', state)
         WHERE day BETWEEN ?2 AND ?3 AND deleted_at IS NULL",
        (now, monday, sunday_of(monday)),
    )?;
    // Put back, the week does not remember what was moved or deleted in it.
    tx.execute(
        "UPDATE plan_workout SET updated_at = ?1, typical_workout = NULL, filled_day = NULL,
             state = 'own'
         WHERE filled_day BETWEEN ?2 AND ?3",
        (now, monday, sunday_of(monday)),
    )?;
    Ok(tx.commit()?)
}

/// Changes the workout `id`, also to another day, or adds one that is new. Either is an own change,
/// which filling the week asks about. The form that ended with `draft` began with `start`, by default
/// what the screens show now, and only what differs between them is changed.
pub fn save_workout(
    store: &Store,
    id: &str,
    now: i64,
    start: Option<WorkoutDraft>,
    draft: WorkoutDraft,
) -> Result<(), TrainingError> {
    let draft = draft.checked()?;
    let tx = store.conn().unchecked_transaction()?;
    let mut workouts = Plan::load(&tx)?.workouts.into_iter();
    let ByHand { draft, is_own } = match workouts.find(|workout| workout.id == id) {
        Some(planned) => by_hand(&tx, now, &planned, start, draft)?,
        None => ByHand {
            draft,
            is_own: true,
        },
    };
    let draft = draft.checked()?;
    let week: Option<bool> = tx
        .query_row(
            "SELECT 1 FROM plan_week WHERE monday = ?1 AND deleted_at IS NULL",
            [monday_of(draft.day)],
            |row| row.get(0),
        )
        .optional()?;
    week.ok_or(TrainingError::DayOutsidePlan)?;
    if is_own {
        write_workout(&tx, id, now, &draft, None)?;
    }
    Ok(tx.commit()?)
}

pub fn delete_workout(store: &Store, now: i64, id: &str) -> Result<(), TrainingError> {
    store.conn().execute(
        "UPDATE plan_workout SET updated_at = ?1, deleted_at = ?1,
             state = iif(filled_day IS NULL, state, 'removed')
         WHERE id = ?2 AND deleted_at IS NULL",
        (now, id),
    )?;
    Ok(())
}

/// Changes the key date `id`, or adds one that is new. The weeks it lies in or lay in are filled if
/// it changes their days.
pub fn save_date(
    store: &Store,
    edit: &Edit,
    id: &str,
    draft: DateDraft,
) -> Result<Saved, TrainingError> {
    let draft = draft.checked()?;
    let tx = store.conn().unchecked_transaction()?;
    let before = date_of(&tx, id)?;
    write_date(&tx, id, edit.now, &draft)?;
    let input = |date: &DateDraft| (date.first_day, date.last_day, date.kind);
    let is_same = before.as_ref().is_some_and(|b| input(b) == input(&draft));
    refill(tx, edit, before.clone(), |monday, _| {
        let mut dates = before.iter().chain([&draft]);
        !is_same && dates.any(|date| date.kind != DateKind::Note && date.touches_week(monday))
    })
}

/// Deletes a key date and fills the weeks it lies in.
pub fn delete_date(store: &Store, edit: &Edit, id: &str) -> Result<Saved, TrainingError> {
    let tx = store.conn().unchecked_transaction()?;
    let before = date_of(&tx, id)?;
    tx.execute(
        "UPDATE plan_date SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2",
        (edit.now, id),
    )?;
    refill(tx, edit, before.clone(), |monday, _| {
        let mut date = before.iter();
        date.any(|date| date.kind != DateKind::Note && date.touches_week(monday))
    })
}

fn date_of(conn: &Connection, id: &str) -> rusqlite::Result<Option<DateDraft>> {
    let mut dates = Plan::load(conn)?.dates.into_iter();
    Ok(dates.find(|date| date.id == id).map(|date| date.draft))
}

/// Replaces the whole plan, past weeks included. Typical weeks stay, but no week uses one. What was
/// set by hand about a workout goes over to the one in its place. `new_id` gives rising ids, which
/// keep the workouts of a day in the order of the file.
pub fn replace(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    file: &PlanFile,
) -> Result<(), TrainingError> {
    let tx = store.conn().unchecked_transaction()?;
    let before = Plan::load(&tx)?.workouts;
    for table in ["plan_week", "plan_workout", "plan_date"] {
        tx.execute(
            &format!(
                "UPDATE {table} SET updated_at = ?1, deleted_at = ?1 WHERE deleted_at IS NULL"
            ),
            [now],
        )?;
    }
    tx.execute(
        "UPDATE plan_workout SET typical_workout = NULL, filled_day = NULL, state = 'own'
         WHERE filled_day IS NOT NULL",
        (),
    )?;
    for (monday, week) in &file.weeks {
        write_week(&tx, new_id(), now, *monday, week)?;
    }
    for workout in &file.workouts {
        write_workout(&tx, &new_id().to_string(), now, workout, None)?;
    }
    for date in &file.dates {
        write_date(&tx, &new_id().to_string(), now, date)?;
    }
    carry_over(&tx, now, &before, &Plan::load(&tx)?.workouts)?;
    tx.execute("DELETE FROM plan_adapted", ())?;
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
             is_lighter, created_at, updated_at, typical_week)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11)
         ON CONFLICT (monday) DO UPDATE SET minutes = excluded.minutes, climb = excluded.climb,
             longest = excluded.longest, phase = excluded.phase, note = excluded.note,
             is_key = excluded.is_key, is_lighter = excluded.is_lighter,
             updated_at = excluded.updated_at, typical_week = excluded.typical_week,
             deleted_at = NULL",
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
            &week.typical_week,
        ),
    )?;
    Ok(())
}

/// `from` is the typical workout it is filled from, None if it is changed by hand: then it stays the
/// one it was filled as.
pub(crate) fn write_workout(
    conn: &Connection,
    id: &str,
    now: i64,
    workout: &WorkoutDraft,
    from: Option<&str>,
) -> Result<(), TrainingError> {
    let state = from.map_or(State::Own, |_| State::Filled);
    let changed = conn.execute(
        "INSERT INTO plan_workout (id, day, kind, is_hard, minutes, distance, climb, note,
             updated_at, typical_workout, filled_day, state)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, iif(?10 IS NULL, NULL, ?2), ?11)
         ON CONFLICT (id) DO UPDATE SET day = excluded.day, kind = excluded.kind,
             is_hard = excluded.is_hard, minutes = excluded.minutes,
             distance = excluded.distance, climb = excluded.climb, note = excluded.note,
             updated_at = excluded.updated_at,
             typical_workout = coalesce(excluded.typical_workout, typical_workout),
             filled_day = coalesce(excluded.filled_day, filled_day), state = excluded.state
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
            from,
            state.name(),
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
pub(crate) fn written(changed: usize) -> Result<(), TrainingError> {
    match changed {
        0 => Err(TrainingError::Deleted),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{add_date, add_weeks, add_workout, edit, store, workout};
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
        let to = |day| save_workout(&store, &id, 2, None, workout(day, Kind::Run));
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
        let later = Edit {
            now: 20 * DAY,
            ..edit(MONDAY)
        };
        save_week(&store, &later, MONDAY, WeekDraft::default()).unwrap();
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
        let limit = |result: Result<_, _>| match result {
            Err(TrainingError::OutOfRange { number, high }) => (number, high),
            other => panic!("{other:?}"),
        };
        let week = |draft| save_week(&store, &edit(MONDAY), MONDAY, draft).map(|_| ());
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
        let far = save_workout(&store, "w", 1, None, far);
        assert_eq!(limit(far), (Number::WorkoutDistance, 500));

        let date = |name: &str, last_day| {
            let draft = DateDraft {
                name: name.to_owned(),
                first_day: NEXT,
                last_day,
                kind: DateKind::Note,
                note: None,
            };
            save_date(&store, &edit(MONDAY), "d", draft).map(|_| ())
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
        delete_date(&store, &edit(MONDAY), "d").unwrap();
        assert!(matches!(date("Away", NEXT), Err(TrainingError::Deleted)));
    }
}
