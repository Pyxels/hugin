//! Filling the weeks a change concerns, with the question before own changes are replaced.

use hugin_store::{Store, Transaction};
use jiff::civil::Date;
use rusqlite::Connection;
use uuid::Uuid;

use crate::TrainingError;
use crate::actual::Actual;
use crate::edit::write_workout;
use crate::fill::{LongDay, Own, Week, fill};
use crate::plan::{
    DateDraft, DateKind, Kind, Plan, WeekDraft, Workout, WorkoutDraft, monday_of, sunday_of,
    workout_of,
};
use crate::typical::{self, TypicalWorkout};

/// What a change that may fill weeks needs from outside.
pub struct Edit {
    /// Gives rising ids, which keep the workouts of a day in their order.
    pub new_id: fn() -> Uuid,
    pub now: i64,
    pub today: Date,
    /// The answer to [`Saved::Asks`], None before it was asked.
    pub own_changes: Option<OwnChanges>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OwnChanges {
    /// Fits only the other workouts.
    Keep,
    /// Fills the whole week anew.
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Saved {
    Done,
    /// Nothing was changed: of the `weeks` to fill, `own` have own changes. The same call with an
    /// answer does it.
    Asks {
        weeks: u32,
        own: u32,
    },
}

named!(
    /// Who a workout is from. Neither adapting nor making a day easier changes it. A removed one is a
    /// deleted one that filling must not bring back.
    State: Filled "filled" Own "own" Removed "removed"
);

/// A workout, or the mark of a removed one.
struct Entry {
    workout: Workout,
    state: State,
    /// The typical workout and the day it was filled for, wherever it is now.
    from: Option<(String, Date)>,
    /// As it was done, if an activity is linked to it. Then it stays, also before its day.
    done: Option<WorkoutDraft>,
}

/// What the weeks are filled around.
struct Stock {
    entries: Vec<Entry>,
    dates: Vec<DateDraft>,
    /// The race dates, also one as it was before the edit: a race entered for it is still one.
    races: Vec<DateDraft>,
}

/// The days of a week that are still to come.
#[derive(Clone, Copy)]
struct Ahead {
    monday: Date,
    today: Date,
}

impl Ahead {
    fn has(self, day: Date) -> bool {
        day > self.today && monday_of(day) == self.monday
    }
}

impl Entry {
    fn day(&self) -> Date {
        self.workout.draft.day
    }

    /// What the user entered or changed on a race day is the race, for one of another sport is known
    /// only by its key date. It is never replaced.
    fn is_race(&self, races: &[DateDraft]) -> bool {
        self.state == State::Own
            && (self.workout.draft.kind == Kind::Race
                || races.iter().any(|race| race.covers(self.day())))
    }

    /// The typical workout this one stands for in the week.
    fn stands_for(&self, monday: Date) -> Option<(&str, Date)> {
        let (id, day) = self.from.as_ref()?;
        (monday_of(*day) == monday).then_some((id, *day))
    }

    /// Whether filling the days ahead anew would undo what the user did.
    fn is_own_change(&self, ahead: Ahead, typical: &[TypicalWorkout], races: &[DateDraft]) -> bool {
        let is_known = |id| typical.iter().any(|w| w.id.as_deref() == Some(id));
        if self.state == State::Filled || self.done.is_some() || self.is_race(races) {
            return false;
        }
        let is_replaced = self.state == State::Own && ahead.has(self.day());
        let is_missed = self.stands_for(ahead.monday);
        is_replaced || is_missed.is_some_and(|(id, day)| ahead.has(day) && is_known(id))
    }
}

/// Fills the week of `day` anew from its typical week.
pub fn refill_week(store: &Store, edit: &Edit, day: Date) -> Result<Saved, TrainingError> {
    let tx = store.transaction()?;
    refill(tx, edit, None, |monday, _| monday == monday_of(day))
}

/// Fills those of the weeks with a typical week that `is_concerned` names and that have days to
/// come, and commits. If own changes are in the way and there is no answer yet, nothing of the
/// transaction stays. `date_before` is the key date the edit changes.
pub(crate) fn refill(
    tx: Transaction<'_>,
    edit: &Edit,
    date_before: Option<DateDraft>,
    is_concerned: impl Fn(Date, &WeekDraft) -> bool,
) -> Result<Saved, TrainingError> {
    let plan = Plan::load(&tx)?;
    let typical_weeks = typical::load(&tx)?;
    let dates: Vec<_> = plan.dates.into_iter().map(|date| date.draft).collect();
    let races = dates.iter().cloned().chain(date_before);
    let stock = Stock {
        entries: entries(&tx)?,
        races: races.filter(|date| date.kind == DateKind::Race).collect(),
        dates,
    };
    let weeks = plan
        .weeks
        .iter()
        .filter(|(monday, week)| sunday_of(*monday) > edit.today && is_concerned(*monday, week));
    let weeks: Vec<_> = weeks
        .filter_map(|(monday, targets)| {
            let id = targets.typical_week.as_ref()?;
            let typical = typical_weeks.iter().find(|week| week.id == *id)?;
            Some((*monday, targets, &typical.draft.workouts))
        })
        .collect();

    if edit.own_changes.is_none() {
        let has_own = |monday, typical: &[TypicalWorkout]| {
            let today = edit.today;
            let ahead = Ahead { monday, today };
            let mut entries = stock.entries.iter();
            entries.any(|entry| entry.is_own_change(ahead, typical, &stock.races))
        };
        let own = weeks.iter().filter(|(m, _, typical)| has_own(*m, typical));
        let own = own.count() as u32;
        if own > 0 {
            let weeks = weeks.len() as u32;
            return Ok(Saved::Asks { weeks, own });
        }
    }
    for (monday, targets, typical) in weeks {
        write(&tx, edit, &stock, monday, targets, typical)?;
    }
    tx.commit()?;
    Ok(Saved::Done)
}

fn write<'a>(
    conn: &Connection,
    edit: &Edit,
    stock: &'a Stock,
    monday: Date,
    targets: &WeekDraft,
    typical: &[TypicalWorkout],
) -> Result<(), TrainingError> {
    let today = edit.today;
    let ahead = Ahead { monday, today };
    let keeps = edit.own_changes != Some(OwnChanges::Replace);
    let in_week = stock
        .entries
        .iter()
        .filter(|entry| entry.state != State::Removed && monday_of(entry.day()) == monday);
    let (fixed, replaced): (Vec<_>, Vec<_>) = in_week.partition(|entry| {
        !ahead.has(entry.day())
            || entry.done.is_some()
            || (entry.state == State::Own && (keeps || entry.is_race(&stock.races)))
    });
    // Whether the typical workout this one stands for is filled again beside or instead of it.
    let is_undone = |entry: &Entry| {
        let day = entry.stands_for(monday).map(|(_, day)| day);
        !keeps
            && entry.state != State::Filled
            && entry.done.is_none()
            && !entry.is_race(&stock.races)
            && day.is_some_and(|day| ahead.has(day))
    };
    let is_placed = |workout: &TypicalWorkout| {
        stock.entries.iter().any(|entry| {
            entry.stands_for(monday).is_some_and(|(id, day)| {
                let stays = day <= today
                    || entry.done.is_some()
                    || (entry.state != State::Filled && !is_undone(entry));
                workout.id.as_deref() == Some(id) && stays
            })
        })
    };
    let size = |entry: &'a Entry| entry.done.as_ref().unwrap_or(&entry.workout.draft);
    let (own, others): (Vec<&Entry>, Vec<_>) = fixed
        .into_iter()
        .partition(|entry| entry.state == State::Own);
    let week = Week {
        monday,
        targets,
        typical: typical.iter().filter(|w| !is_placed(w)).collect(),
        long: LongDay::new(monday, targets, typical),
        own: own
            .into_iter()
            .map(|entry| Own {
                planned: &entry.workout.draft,
                done: entry.done.as_ref(),
            })
            .collect(),
        fixed: others.into_iter().map(size).collect(),
        dates: stock.dates.iter().collect(),
    };
    let filled = fill(&week, today);

    // What was changed or moved away by hand is no longer the workout that is filled again.
    for entry in stock.entries.iter().filter(|entry| is_undone(entry)) {
        conn.execute(
            "UPDATE plan_workout SET updated_at = ?1, typical_workout = NULL, filled_day = NULL,
                 state = 'own'
             WHERE id = ?2",
            (edit.now, &entry.workout.id),
        )?;
    }
    let old = |typical: &TypicalWorkout| {
        replaced.iter().find(|entry| {
            let from = entry.stands_for(monday).map(|(id, _)| id);
            entry.state == State::Filled && from == typical.id.as_deref()
        })
    };
    for entry in &replaced {
        let stays = filled
            .iter()
            .any(|(typical, _)| old(typical).is_some_and(|old| old.workout.id == entry.workout.id));
        if !stays {
            // One moved here from another week must not come back there unasked.
            conn.execute(
                "UPDATE plan_workout SET updated_at = ?1, deleted_at = ?1,
                     state = iif(state = 'own' AND filled_day IS NOT NULL, 'removed', state)
                 WHERE id = ?2",
                (edit.now, &entry.workout.id),
            )?;
        }
    }
    for (typical, draft) in &filled {
        let from = typical.id.as_deref();
        match old(typical) {
            Some(old) if old.workout.draft == *draft => {}
            Some(old) => write_workout(conn, &old.workout.id, edit.now, draft, from)?,
            None => {
                let id = (edit.new_id)().to_string();
                write_workout(conn, &id, edit.now, draft, from)?;
            }
        }
    }
    Ok(())
}

fn entries(conn: &Connection) -> rusqlite::Result<Vec<Entry>> {
    let actual = Actual::load(conn)?;
    conn.prepare(
        "SELECT id, day, kind, is_hard, minutes, distance, climb, note, state, typical_workout,
             filled_day
         FROM plan_workout WHERE deleted_at IS NULL OR state = 'removed'",
    )?
    .query_map((), |row| {
        let from: Option<String> = row.get(9)?;
        let day: Option<Date> = row.get(10)?;
        let (workout, state) = (workout_of(row)?, row.get(8)?);
        let done = actual.as_linked(&workout);
        Ok(Entry {
            done: done.filter(|_| state != State::Removed),
            workout,
            state,
            from: from.zip(day),
        })
    })?
    .collect()
}

/// The ids of the workouts that filling a week leaves as they are, for the user entered or changed
/// them.
pub fn set_by_hand(store: &Store) -> Result<Vec<String>, TrainingError> {
    let mut stmt = store
        .conn()
        .prepare("SELECT id FROM plan_workout WHERE deleted_at IS NULL AND state = 'own'")?;
    let ids = stmt.query_map((), |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Weekday, date};

    use super::*;
    use crate::fixture::{
        add_build_week, add_date, add_typical_week, add_workout, build, edit, minutes, store,
        typical, workout, workouts,
    };
    use crate::{
        TypicalWeekDraft, WorkoutDraft, delete_date, delete_typical_week, delete_week,
        delete_workout, read, replace, save_date, save_typical_week, save_week, save_workout,
        typical_weeks,
    };

    const BEFORE: Date = date(2026, 12, 27);
    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);
    const NEXT: Date = date(2027, 1, 4);
    const USUAL: [(i8, u32); 6] = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];
    const ASKS: Saved = Saved::Asks { weeks: 1, own: 1 };

    /// Two weeks as the typical one, which has 260 minutes.
    fn filled() -> Store {
        let store = store();
        add_build_week(&store);
        for monday in [MONDAY, NEXT] {
            save_week(&store, &edit(BEFORE), monday, build(260)).unwrap();
            assert_eq!(minutes(&store, monday), USUAL);
        }
        store
    }

    fn answered(own_changes: OwnChanges) -> Edit {
        Edit {
            own_changes: Some(own_changes),
            ..edit(BEFORE)
        }
    }

    fn save(store: &Store, edit: &Edit, minutes: u32) -> Saved {
        save_week(store, edit, MONDAY, build(minutes)).unwrap()
    }

    /// Changes the workout at `index` of the week.
    fn change(store: &Store, index: usize, change: impl Fn(&mut Workout)) {
        let mut workout = workouts(store, MONDAY).remove(index);
        change(&mut workout);
        save_workout(store, &workout.id, 2, None, workout.draft).unwrap();
    }

    #[test]
    fn own_changes_are_kept_or_replaced_as_answered() {
        let own = |own_changes| {
            let store = filled();
            // Tuesday is longer, Wednesday moves to Monday, Thursday is gone, Saturday has a hike.
            change(&store, 0, |w| w.draft.minutes = Some(50));
            change(&store, 1, |w| w.draft.day = MONDAY);
            delete_workout(&store, 2, &workouts(&store, MONDAY)[2].id).unwrap();
            let hike = WorkoutDraft {
                minutes: Some(30),
                ..workout(date(2027, 1, 2), Kind::Hike)
            };
            add_workout(&store, hike);
            let changed = minutes(&store, MONDAY);

            // Nothing happens before the answer.
            assert_eq!(save(&store, &edit(BEFORE), 320), ASKS);
            assert_eq!(minutes(&store, MONDAY), changed);
            let Saved::Done = save(&store, &answered(own_changes), 320) else {
                panic!("asks again");
            };
            let mut all = minutes(&store, MONDAY);
            all.sort_unstable();
            all
        };
        // 50, 60, 30 and 100 are there, so Friday takes 80.
        let kept = [(1, 60), (2, 50), (5, 80), (6, 30), (6, 90), (7, 100)];
        assert_eq!(own(OwnChanges::Keep), kept);
        let anew = [(2, 60), (3, 60), (4, 30), (5, 90), (6, 90), (7, 100)];
        assert_eq!(own(OwnChanges::Replace), anew);
    }

    #[test]
    fn a_kept_change_is_asked_about_again_and_a_replaced_one_is_not() {
        let store = filled();
        delete_workout(&store, 2, &workouts(&store, MONDAY)[0].id).unwrap();
        save(&store, &answered(OwnChanges::Keep), 250);
        assert_eq!(minutes(&store, MONDAY)[0], (3, 60));
        assert_eq!(save(&store, &edit(BEFORE), 260), ASKS);
        save(&store, &answered(OwnChanges::Replace), 260);
        assert_eq!(minutes(&store, MONDAY), USUAL);
        assert_eq!(save(&store, &edit(BEFORE), 250), Saved::Done);
    }

    #[test]
    fn saving_a_workout_as_it_was_is_no_own_change() {
        let store = filled();
        change(&store, 0, |_| ());
        assert_eq!(save(&store, &edit(BEFORE), 250), Saved::Done);
    }

    #[test]
    fn a_change_of_a_day_that_is_over_is_not_asked_about() {
        let store = filled();
        change(&store, 0, |w| w.draft.minutes = Some(50));
        let tuesday = edit(date(2026, 12, 29));
        assert_eq!(save(&store, &tuesday, 280), Saved::Done);
        let fitted = [(2, 50), (3, 60), (4, 30), (5, 70), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), fitted);
    }

    #[test]
    fn a_workout_moved_to_today_stays_and_is_not_filled_twice() {
        let store = filled();
        // Friday's run was done on Tuesday.
        change(&store, 3, |w| w.draft.day = date(2026, 12, 29));
        let tuesday = |own_changes| Edit {
            own_changes,
            ..edit(date(2026, 12, 29))
        };
        assert_eq!(save(&store, &tuesday(None), 250), ASKS);
        save(&store, &tuesday(Some(OwnChanges::Keep)), 250);
        let kept = [(2, 40), (2, 60), (3, 60), (4, 30), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), kept);
        // Anew, Friday has its run again: 260 are there without it, so it is short.
        save(&store, &tuesday(Some(OwnChanges::Replace)), 260);
        let anew = [
            (2, 40),
            (2, 60),
            (3, 60),
            (4, 30),
            (5, 30),
            (6, 90),
            (7, 100),
        ];
        assert_eq!(minutes(&store, MONDAY), anew);
    }

    #[test]
    fn a_workout_moved_to_another_week_is_not_filled_twice() {
        let store = filled();
        change(&store, 5, |w| w.draft.day = NEXT);
        assert_eq!(save(&store, &edit(BEFORE), 250), ASKS);
        save(&store, &answered(OwnChanges::Keep), 200);
        assert_eq!(minutes(&store, MONDAY).last(), Some(&(6, 90)));
        assert_eq!(minutes(&store, NEXT)[0], (1, 100));
        // Filling a week anew leaves the other as it is.
        save(&store, &answered(OwnChanges::Replace), 260);
        assert_eq!(minutes(&store, MONDAY), USUAL);
        assert_eq!(minutes(&store, NEXT).len(), 7);
    }

    #[test]
    fn a_race_entered_by_hand_is_never_replaced() {
        let store = filled();
        let sunday = date(2027, 1, 3);
        add_date(&store, "Hill Ride", DateKind::Race, sunday, sunday);
        assert_eq!(minutes(&store, MONDAY).len(), 5);
        let ride = WorkoutDraft {
            minutes: Some(200),
            ..workout(sunday, Kind::Bike)
        };
        add_workout(&store, ride);
        assert_eq!(
            refill_week(&store, &edit(BEFORE), sunday).unwrap(),
            Saved::Done
        );
        refill_week(&store, &answered(OwnChanges::Replace), sunday).unwrap();
        assert_eq!(minutes(&store, MONDAY).last(), Some(&(7, 200)));
    }

    #[test]
    fn a_race_of_another_sport_outlives_its_date() {
        let sunday = date(2027, 1, 3);
        let ride = |first_day| DateDraft {
            name: "Hill Ride".to_owned(),
            first_day,
            last_day: first_day,
            kind: DateKind::Race,
            note: None,
        };
        let with_race = || {
            let store = filled();
            save_date(&store, &edit(BEFORE), "ride", ride(sunday)).unwrap();
            add_workout(&store, workout(sunday, Kind::Bike));
            change(&store, 0, |w| w.draft.minutes = Some(50));
            store
        };
        let has_bike = |store: &Store| {
            let mut all = workouts(store, MONDAY).into_iter();
            all.any(|w| w.draft == workout(sunday, Kind::Bike))
        };
        let store = with_race();
        delete_date(&store, &answered(OwnChanges::Replace), "ride").unwrap();
        assert!(has_bike(&store));
        let store = with_race();
        let moved = save_date(&store, &answered(OwnChanges::Replace), "ride", ride(NEXT));
        assert_eq!(moved.unwrap(), Saved::Done);
        assert!(has_bike(&store));
        // From then on it is a workout like any other.
        assert_eq!(save(&store, &edit(BEFORE), 250), ASKS);

        // One that was filled first and changed for the race is one too, and stands for the filled.
        let saturday = date(2027, 1, 2);
        let store = filled();
        change(&store, 4, |w| w.draft.minutes = Some(200));
        let added = save_date(&store, &edit(BEFORE), "ride", ride(saturday));
        assert_eq!(added.unwrap(), Saved::Done);
        refill_week(&store, &answered(OwnChanges::Replace), MONDAY).unwrap();
        delete_date(&store, &answered(OwnChanges::Replace), "ride").unwrap();
        let raced = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 200), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), raced);
        refill_week(&store, &answered(OwnChanges::Replace), MONDAY).unwrap();
        assert_eq!(minutes(&store, MONDAY), USUAL);
    }

    #[test]
    fn a_workout_moved_to_a_week_that_is_filled_anew_or_removed_is_asked_about() {
        for removes_week in [false, true] {
            let store = filled();
            change(&store, 5, |w| w.draft.day = NEXT);
            if removes_week {
                delete_week(&store, 2, NEXT).unwrap();
            } else {
                refill_week(&store, &answered(OwnChanges::Replace), NEXT).unwrap();
                assert_eq!(minutes(&store, NEXT), USUAL);
            }
            assert_eq!(save(&store, &edit(BEFORE), 250), ASKS);
            refill_week(&store, &answered(OwnChanges::Replace), MONDAY).unwrap();
            assert_eq!(minutes(&store, MONDAY), USUAL);
        }
    }

    #[test]
    fn the_workouts_of_a_day_keep_their_order() {
        let store = store();
        let kinds = [Kind::Run, Kind::Strength];
        let both = kinds.map(|kind| typical(Weekday::Tuesday, kind, 60, 0, 0));
        add_typical_week(&store, "Build", both.to_vec());
        save(&store, &edit(BEFORE), 60);
        let shown = || workouts(&store, MONDAY).into_iter().map(|w| w.draft.kind);
        assert!(shown().eq(kinds));
        change(&store, 0, |w| w.draft.minutes = Some(50));
        save(&store, &answered(OwnChanges::Replace), 65);
        assert!(shown().eq(kinds));
    }

    #[test]
    fn a_typical_week_asks_once_for_all_weeks_it_changes() {
        let store = filled();
        // This one is without a typical week.
        save_week(
            &store,
            &edit(BEFORE),
            date(2027, 1, 11),
            WeekDraft::default(),
        )
        .unwrap();
        change(&store, 3, |w| w.draft.minutes = Some(70));
        let mut draft = typical_weeks(&store).unwrap().remove(0).draft;
        draft.name = "Build up".to_owned();
        let save = |edit: &Edit, draft: &TypicalWeekDraft| {
            save_typical_week(&store, edit, "Build", draft.clone()).unwrap()
        };
        // Another name fills nothing.
        assert_eq!(save(&edit(BEFORE), &draft), Saved::Done);

        // Thursday's strength moves to Monday and Saturday's bike something else.
        draft.workouts[2].weekday = Weekday::Monday;
        draft.workouts[4] = typical(Weekday::Saturday, Kind::Other, 45, 0, 0);
        let both = Saved::Asks { weeks: 2, own: 1 };
        assert_eq!(save(&edit(BEFORE), &draft), both);
        assert_eq!(minutes(&store, NEXT), USUAL);
        // The first week is over.
        assert_eq!(save(&edit(date(2027, 1, 3)), &draft), Saved::Done);
        let next = [(1, 30), (2, 40), (3, 60), (5, 60), (6, 45), (7, 100)];
        assert_eq!(minutes(&store, NEXT), next);
        assert_eq!(minutes(&store, MONDAY)[2], (4, 30));

        delete_typical_week(&store, 3, "Build").unwrap();
        assert_eq!(minutes(&store, NEXT), next);
        assert!(typical_weeks(&store).unwrap().is_empty());
        let gone = save_week(&store, &edit(BEFORE), NEXT, build(100));
        assert!(matches!(gone, Err(TrainingError::Deleted)));
    }

    #[test]
    fn a_key_date_refits_the_weeks_it_leaves_and_enters() {
        let store = filled();
        let date = |kind, day| DateDraft {
            name: "Town Run".to_owned(),
            first_day: day,
            last_day: day,
            kind,
            note: None,
        };
        let save = |draft| save_date(&store, &edit(BEFORE), "race", draft).unwrap();
        save(date(DateKind::Race, sunday_of(MONDAY)));
        assert_eq!(minutes(&store, MONDAY).last(), Some(&(6, 90)));
        assert_eq!(minutes(&store, NEXT), USUAL);
        save(date(DateKind::Race, sunday_of(NEXT)));
        assert_eq!(minutes(&store, MONDAY), USUAL);
        assert_eq!(minutes(&store, NEXT).last(), Some(&(6, 90)));
        delete_date(&store, &edit(BEFORE), "race").unwrap();
        assert_eq!(minutes(&store, NEXT), USUAL);

        // A note changes no day, so nothing is asked.
        change(&store, 0, |w| w.draft.minutes = Some(50));
        let note = date(DateKind::Note, sunday_of(MONDAY));
        let saved = save_date(&store, &edit(BEFORE), "note", note).unwrap();
        assert_eq!(saved, Saved::Done);
    }

    #[test]
    fn a_week_put_back_or_imported_starts_without_a_typical_week() {
        let store = filled();
        delete_workout(&store, 2, &workouts(&store, MONDAY)[0].id).unwrap();
        delete_week(&store, 2, MONDAY).unwrap();
        save_week(&store, &edit(BEFORE), MONDAY, WeekDraft::default()).unwrap();
        assert_eq!(minutes(&store, MONDAY), []);
        // What was deleted in it is forgotten.
        assert_eq!(save(&store, &edit(BEFORE), 260), Saved::Done);
        assert_eq!(minutes(&store, MONDAY), USUAL);

        let file = r#"{"weeks": [{"monday": "2026-12-28", "hours": 5}],
            "workouts": [{"day": "2026-12-29", "type": "run", "minutes": 45}]}"#;
        replace(&store, Uuid::now_v7, 3, &read(file.as_bytes()).unwrap()).unwrap();
        let refilled = refill_week(&store, &edit(BEFORE), MONDAY).unwrap();
        assert_eq!(refilled, Saved::Done);
        assert_eq!(minutes(&store, MONDAY), [(2, 45)]);
        // Its workouts were not made by filling.
        assert_eq!(save(&store, &edit(BEFORE), 260), ASKS);
        assert_eq!(typical_weeks(&store).unwrap().len(), 1);
    }
}
