//! An easier day after a bad morning. Nothing changes without a tap.

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::Connection;
use uuid::Uuid;

use crate::TrainingError;
use crate::actual::{Actual, How, Outcome, note, take_back};
use crate::adapt::{Condition, Overlay, Signal};
use crate::fill::MINUTES_STEP;
use crate::plan::{Kind, Plan, Workout, WorkoutDraft};

/// What makes a hard workout easier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Relief {
    /// It keeps its time and distance.
    Easy,
    /// It is skipped on purpose.
    Rest,
}

/// What is offered for today.
#[derive(Debug, Default, PartialEq)]
pub struct EasierDay {
    /// The workouts not done yet that can be made easier or were.
    pub workouts: Vec<EasierWorkout>,
    /// A race is still to come today, for which there is only a line to take care.
    pub is_race_at_risk: bool,
}

#[derive(Debug, PartialEq)]
pub struct EasierWorkout {
    pub workout: Workout,
    /// Empty once one is chosen.
    pub offers: Vec<Relief>,
    /// It can be taken back.
    pub chosen: Option<Relief>,
}

/// `morning` is what the check-in of today said.
pub fn easier_day(
    store: &Store,
    today: Date,
    morning: Condition,
) -> Result<EasierDay, TrainingError> {
    let planned = Plan::load(store.conn())?;
    let shown = Plan::adapted(store.conn())?.workouts;
    let overlay = Overlay::load(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&shown);
    let is_red = morning.signal == Some(Signal::Red) || morning.hurts;
    let offers: &[Relief] = if is_red {
        &[Relief::Easy, Relief::Rest]
    } else if morning.signal == Some(Signal::Amber) {
        &[Relief::Easy]
    } else {
        &[]
    };
    let is_race_day = planned.has_race_on(today);
    let of_today = planned.workouts.iter().zip(&shown);
    let of_today = of_today.filter(|(planned, _)| planned.draft.day == today);
    // On its later days nobody knows what of it is still to come.
    let has_race_workout = of_today.clone().any(|(planned, _)| planned.race.is_some());
    let mut has_race = is_race_day && !has_race_workout;
    let mut workouts = Vec::new();
    for (planned, shown) in of_today {
        let chosen = match actual.outcome(shown, &completing, today) {
            Some(Outcome::Skipped) => Some(Relief::Rest),
            Some(Outcome::Ahead) => overlay.is_eased(planned).then_some(Relief::Easy),
            _ => continue,
        };
        has_race |= planned.race.is_some() && chosen.is_none();
        let offers = match chosen {
            None if planned.draft.is_hard && !is_race_day => offers.to_vec(),
            _ => Vec::new(),
        };
        if chosen.is_some() || !offers.is_empty() {
            workouts.push(EasierWorkout {
                workout: shown.clone(),
                offers,
                chosen,
            });
        }
    }
    Ok(EasierDay {
        workouts,
        is_race_at_risk: has_race && !offers.is_empty(),
    })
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

/// Makes a workout easier, or takes that back with None.
pub fn make_easier(
    store: &Store,
    new_id: Uuid,
    now: i64,
    workout: &str,
    relief: Option<Relief>,
) -> Result<(), TrainingError> {
    crate::workout(store, workout)?.ok_or(TrainingError::Deleted)?;
    let tx = store.transaction()?;
    unease(&tx, now, workout)?;
    take_back(&tx, now, workout, How::Skipped)?;
    match relief {
        Some(Relief::Easy) => {
            tx.execute(
                "INSERT INTO plan_eased (id, workout, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (workout) DO UPDATE SET updated_at = excluded.updated_at,
                     deleted_at = NULL",
                (new_id.to_string(), workout, now),
            )?;
        }
        Some(Relief::Rest) => note(&tx, new_id, now, workout, How::Skipped, None)?,
        None => {}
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
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{
        add_build_week, add_weeks, add_workout, build, date_of, done, edit, publish, store,
        workout, workouts,
    };
    use crate::{
        Correction, DateDraft, DateKind, correct, read, replace, replace_own, save_date, save_week,
        save_workout, week_actual,
    };

    const MONDAY: Date = date(2026, 12, 28);
    /// It has a hard run.
    const TODAY: Date = date(2026, 12, 30);

    fn morning(signal: Option<Signal>, hurts: bool) -> Condition {
        Condition { signal, hurts }
    }

    const RED: Condition = Condition {
        signal: Some(Signal::Red),
        hurts: false,
    };

    fn filled() -> Store {
        let store = store();
        add_build_week(&store);
        save_week(&store, &edit(MONDAY), MONDAY, build(260)).unwrap();
        store
    }

    fn day(store: &Store) -> EasierDay {
        easier_day(store, TODAY, RED).unwrap()
    }

    fn choose(store: &Store, id: &str, relief: Option<Relief>) {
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
    fn each_morning_offers_what_fits() {
        let store = filled();
        let offers = |signal, hurts| {
            let day = easier_day(&store, TODAY, morning(signal, hurts)).unwrap();
            assert!(!day.is_race_at_risk);
            let mut workouts = day.workouts.into_iter();
            workouts.next().map(|w| w.offers).unwrap_or_default()
        };
        let both = [Relief::Easy, Relief::Rest];
        assert_eq!(offers(None, false), []);
        assert_eq!(offers(Some(Signal::Green), false), []);
        assert_eq!(offers(Some(Signal::Amber), false), [Relief::Easy]);
        assert_eq!(offers(Some(Signal::Red), false), both);
        assert_eq!(offers(None, true), both);
        assert_eq!(offers(Some(Signal::Green), true), both);
        assert_eq!(offers(Some(Signal::Amber), true), both);

        // An easy day has nothing to offer, and neither has a workout that is done.
        let friday = easier_day(&store, date(2027, 1, 1), RED).unwrap();
        assert_eq!(friday, EasierDay::default());
        publish(&store, &done(1, TODAY, "running", 60, 10_000));
        assert_eq!(offers(Some(Signal::Red), true), []);
    }

    #[test]
    fn a_race_only_gets_a_line() {
        let hard = |kind| WorkoutDraft {
            is_hard: true,
            ..workout(TODAY, kind)
        };
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let of = |store: &Store| {
            let day = day(store);
            (day.workouts.len(), day.is_race_at_risk)
        };
        let ride = DateDraft {
            last_day: TODAY.tomorrow().unwrap(),
            sport: Some(Kind::Bike),
            ..date_of(DateKind::Race, TODAY)
        };
        save_date(&store, &edit(TODAY), "ride", ride).unwrap();
        add_workout(&store, hard(Kind::Run));
        assert_eq!(of(&store), (0, true));
        let fine = easier_day(&store, TODAY, Condition::default()).unwrap();
        assert!(!fine.is_race_at_risk);
        // The run is not the race.
        publish(&store, &done(1, TODAY, "running", 20, 5000));
        assert_eq!(of(&store), (0, true));
        publish(&store, &done(2, TODAY, "road_biking", 30, 9000));
        assert_eq!(of(&store), (0, false));
        // Its second day has no workout of its own.
        let second = easier_day(&store, TODAY.tomorrow().unwrap(), RED).unwrap();
        assert!(second.is_race_at_risk);
    }

    #[test]
    fn a_choice_is_taken_back_whatever_the_morning_says() {
        let store = filled();
        let id = workouts(&store, TODAY)[1].id.clone();
        let ahead = Some(Outcome::Ahead);
        for (relief, expected) in [
            (Relief::Easy, (false, ahead.clone())),
            (Relief::Rest, (true, Some(Outcome::Skipped))),
        ] {
            choose(&store, &id, Some(relief));
            assert_eq!(shown(&store), expected);
            let fine = easier_day(&store, TODAY, Condition::default()).unwrap();
            assert_eq!(fine, day(&store));
            assert_eq!(fine.workouts[0].chosen, Some(relief));
            assert_eq!(fine.workouts[0].offers, []);
            choose(&store, &id, None);
            assert_eq!(shown(&store), (true, ahead.clone()));
        }
        // It keeps its size, and done after all it is no longer skipped.
        choose(&store, &id, Some(Relief::Easy));
        let easy = workouts(&store, TODAY).remove(1).draft;
        assert_eq!((easy.minutes, easy.distance), (Some(60), Some(10_000)));
        choose(&store, &id, Some(Relief::Rest));
        correct(&store, Uuid::now_v7(), 1, &id, Correction::Mark).unwrap();
        assert!(matches!(shown(&store), (true, Some(Outcome::Done { .. }))));
        // The sheet of the workout takes it back as well.
        choose(&store, &id, Some(Relief::Rest));
        correct(&store, Uuid::now_v7(), 1, &id, Correction::Unmark).unwrap();
        assert_eq!(shown(&store), (true, ahead));
    }

    #[test]
    fn a_choice_is_no_own_change_and_outlives_filling_and_another_plan() {
        for relief in [Relief::Easy, Relief::Rest] {
            let store = filled();
            let id = workouts(&store, TODAY)[1].id.clone();
            choose(&store, &id, Some(relief));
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
        let chosen = || day(&store).workouts.first().and_then(|w| w.chosen);
        choose(&store, &id, Some(Relief::Easy));
        change(|draft| draft.note = Some("Flat".to_owned()));
        assert_eq!(chosen(), Some(Relief::Easy));
        choose(&store, &id, None);
        assert!(shown(&store).0);
        choose(&store, &id, Some(Relief::Easy));
        change(|draft| draft.is_hard = true);
        assert_eq!((chosen(), shown(&store).0), (None, true));

        // On another day it is as it was shown, and to be done.
        choose(&store, &id, Some(Relief::Easy));
        change(|draft| draft.day = date(2026, 12, 31));
        assert!(!crate::workout(&store, &id).unwrap().unwrap().draft.is_hard);
        change(|draft| draft.day = TODAY);
        choose(&store, &id, Some(Relief::Rest));
        change(|draft| draft.day = date(2026, 12, 31));
        change(|draft| draft.day = TODAY);
        assert_eq!(shown(&store), (false, Some(Outcome::Ahead)));
    }
}
