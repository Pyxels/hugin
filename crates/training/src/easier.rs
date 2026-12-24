//! Making a workout easier, or skipping it.

use hugin_store::Store;
use rusqlite::Connection;
use uuid::Uuid;

use crate::TrainingError;
use crate::actual::{How, note, take_back};
use crate::fill::MINUTES_STEP;
use crate::plan::{Kind, Workout, WorkoutDraft};

/// What makes a hard workout easier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Relief {
    /// It keeps its time and distance.
    Easy,
    /// It is skipped on purpose.
    Rest,
}

/// What a workout is once it is easier: a hard one is easy with the same size, and an easy one a third
/// shorter. None for a race, a rest and what cannot be shorter.
pub(crate) fn eased(shown: &Workout) -> Option<WorkoutDraft> {
    let mut draft = shown.draft.clone();
    if shown.race.is_some() || draft.kind == Kind::Rest {
        return None;
    }
    if draft.is_hard {
        draft.is_hard = false;
        return Some(draft);
    }
    let shorter = |value: u32, step: u32| (value * 2 + step * 3 / 2) / (step * 3) * step;
    match (draft.minutes, draft.distance) {
        (Some(minutes), _) => draft.resize(shorter(minutes, MINUTES_STEP).max(MINUTES_STEP)),
        (None, distance) => draft.distance = Some(shorter(distance?, 100)),
    }
    draft.climb = draft.climb.map(|climb| shorter(climb, 10));
    (draft != shown.draft).then_some(draft)
}

/// Makes a workout easier, in place of what was chosen before.
pub(crate) fn make_easier(
    store: &Store,
    new_id: Uuid,
    now: i64,
    workout: &str,
    relief: Relief,
) -> Result<(), TrainingError> {
    crate::workout(store, workout)?.ok_or(TrainingError::Deleted)?;
    let tx = store.transaction()?;
    unease(&tx, now, workout)?;
    take_back(&tx, now, workout, How::Skipped)?;
    match relief {
        Relief::Easy => {
            tx.execute(
                "INSERT INTO plan_eased (id, workout, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (workout) DO UPDATE SET updated_at = excluded.updated_at,
                     deleted_at = NULL",
                (new_id.to_string(), workout, now),
            )?;
        }
        Relief::Rest => note(&tx, new_id, now, workout, How::Skipped, None)?,
    }
    Ok(tx.commit()?)
}

/// Forgets that the workout was made easy.
pub(crate) fn unease(conn: &Connection, now: i64, workout: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE plan_eased SET updated_at = ?1, deleted_at = ?1
         WHERE workout = ?2 AND deleted_at IS NULL",
        (now, workout),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date};

    use super::*;
    use crate::actual::Outcome;
    use crate::fixture::{add_build_week, build, edit, store, workouts};
    use crate::{
        Correction, correct, read, replace, replace_own, save_week, save_workout, week_actual,
    };

    const MONDAY: Date = date(2026, 12, 28);
    /// It has a hard run.
    const TODAY: Date = date(2026, 12, 30);

    fn filled() -> Store {
        let store = store();
        add_build_week(&store);
        save_week(&store, &edit(MONDAY), MONDAY, build(260)).unwrap();
        store
    }

    fn choose(store: &Store, id: &str, relief: Relief) {
        make_easier(store, Uuid::now_v7(), 1, id, relief).unwrap();
    }

    /// Whether the only workout of today is hard, and what became of it.
    fn shown(store: &Store) -> (bool, Option<Outcome>) {
        let mut day = week_actual(store, MONDAY, TODAY).unwrap().days.remove(2);
        assert_eq!(day.workouts.len(), 1);
        let workout = day.workouts.remove(0);
        (workout.workout.draft.is_hard, workout.outcome)
    }

    #[test]
    fn a_choice_takes_the_place_of_the_one_before() {
        let store = filled();
        let id = workouts(&store, TODAY)[1].id.clone();
        let ahead = Some(Outcome::Ahead);
        for (relief, expected) in [
            (Relief::Easy, (false, ahead.clone())),
            (Relief::Rest, (true, Some(Outcome::Skipped))),
        ] {
            choose(&store, &id, relief);
            assert_eq!(shown(&store), expected);
        }
        // It keeps its size, and done after all it is no longer skipped.
        choose(&store, &id, Relief::Easy);
        let easy = workouts(&store, TODAY).remove(1).draft;
        assert_eq!((easy.minutes, easy.distance), (Some(60), Some(10_000)));
        choose(&store, &id, Relief::Rest);
        correct(&store, Uuid::now_v7(), 1, &id, Correction::Mark).unwrap();
        assert!(matches!(shown(&store), (true, Some(Outcome::Done { .. }))));
        // The sheet of the workout takes it back as well.
        choose(&store, &id, Relief::Rest);
        correct(&store, Uuid::now_v7(), 1, &id, Correction::Unmark).unwrap();
        assert_eq!(shown(&store), (true, ahead));
    }

    #[test]
    fn a_choice_is_no_own_change_and_outlives_filling_and_another_plan() {
        for relief in [Relief::Easy, Relief::Rest] {
            let store = filled();
            let id = workouts(&store, TODAY)[1].id.clone();
            choose(&store, &id, relief);
            let chosen = shown(&store);
            // Also as of the day before, when it could still be filled.
            for today in [date(2026, 12, 29), TODAY] {
                save_week(&store, &edit(today), MONDAY, build(300)).unwrap();
                replace_own(&store, &edit(today), MONDAY).unwrap();
                assert_eq!(shown(&store), chosen);
            }
            let file = r#"{"weeks": [{"monday": "2026-12-28"}], "workouts": [
                {"day": "2026-12-30", "type": "run", "effort": "hard", "minutes": 45}]}"#;
            replace(&store, &edit(TODAY), &read(file.as_bytes()).unwrap()).unwrap();
            assert_eq!(shown(&store), chosen);
        }
    }

    #[test]
    fn changing_a_workout_by_hand_keeps_or_ends_the_choice() {
        let store = filled();
        let id = workouts(&store, TODAY)[1].id.clone();
        let change = |change: fn(&mut WorkoutDraft)| {
            let mut draft = crate::workout(&store, &id).unwrap().unwrap().draft;
            change(&mut draft);
            save_workout(&store, &id, 1, None, draft).unwrap();
        };
        choose(&store, &id, Relief::Easy);
        change(|draft| draft.note = Some("Flat".to_owned()));
        assert!(!shown(&store).0);
        choose(&store, &id, Relief::Easy);
        change(|draft| draft.is_hard = true);
        assert!(shown(&store).0);

        // On another day it is as it was shown, and to be done.
        choose(&store, &id, Relief::Easy);
        change(|draft| draft.day = date(2026, 12, 31));
        assert!(!crate::workout(&store, &id).unwrap().unwrap().draft.is_hard);
        change(|draft| draft.day = TODAY);
        choose(&store, &id, Relief::Rest);
        change(|draft| draft.day = date(2026, 12, 31));
        change(|draft| draft.day = TODAY);
        assert_eq!(shown(&store), (false, Some(Outcome::Ahead)));
    }
}
