//! Filling the weeks a change concerns, around what the user entered or changed.

use std::collections::HashSet;

use hugin_store::{Store, Transaction};
use jiff::civil::Date;
use rusqlite::Connection;
use uuid::Uuid;

use crate::actual::{Actual, Outcome};
use crate::adapt::forget;
use crate::column::usual_minutes;
use crate::edit::write_workout;
use crate::fill::{Gone, Limit, LongDay, Own, Real, Week, fill};
use crate::plan::{
    DateDraft, DateKind, Kind, Plan, WORKOUTS, WeekDraft, Workout, WorkoutDraft, monday_of,
    sunday_of, workout_of,
};
use crate::typical::TypicalWorkout;
use crate::{Number, TrainingError};

/// What a change that may fill weeks needs from outside.
pub struct Edit {
    /// Gives rising ids, which keep the workouts of a day in their order.
    pub new_id: fn() -> Uuid,
    pub now: i64,
    pub today: Date,
}

/// What becomes of the own entries of a week that is filled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum OwnChanges {
    Keep,
    /// They stay, only what was deleted comes back.
    BringBack,
    /// The week is filled as if there were none. Races stay, and so does what is done.
    Replace,
}

named!(
    /// Who a workout is from. Neither adapting nor making a day easier changes it. Two are deleted: a
    /// removed one, which filling must not bring back, and an off one, which time off took away.
    State: Filled "filled" Own "own" Removed "removed" Off "off"
);

/// A workout, or the mark of one that was removed or taken by time off.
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
    own_changes: OwnChanges,
    /// What the goals of the week that changes were.
    before: Option<WeekDraft>,
    /// How large the workouts of that week may get.
    limit: Limit,
    /// What is not done of today and on time off.
    called_off: HashSet<String>,
    /// Those that time off took from today and no longer covers.
    called_on: HashSet<String>,
    /// The Mondays of [`Actual::open_races`].
    open_races: HashSet<Date>,
    /// The Mondays of the weeks that catch nothing up.
    put_back: HashSet<Date>,
    /// Those of them that were made smaller.
    smaller: HashSet<Date>,
    /// Of the week of today.
    real: Real,
}

impl Stock {
    fn load(
        conn: &Connection,
        plan: &Plan,
        today: Date,
        own_changes: OwnChanges,
    ) -> Result<Self, TrainingError> {
        let mut entries = entries(conn)?;
        let shown = Plan::adapted(conn)?.workouts;
        let actual = Actual::load(conn)?;
        let completing = actual.completing(&shown);
        // The time of a workout that had none counts once it is done.
        for entry in &mut entries {
            let workout = &entry.workout;
            if workout.draft.minutes.is_none() && entry.done.is_none() {
                let activity = completing.get(workout.id.as_str());
                entry.done = activity.map(|activity| activity.size_of(workout));
            }
        }
        let entries = entries;
        let outcome = |workout: &Workout| actual.outcome(workout, &completing, today);
        let is_done = |workout: &Workout| matches!(outcome(workout), Some(Outcome::Done { .. }));
        let is_missed = |workout: &Workout| {
            matches!(outcome(workout), Some(Outcome::NotDone | Outcome::Skipped))
        };
        let is_open = |w: &&Workout| w.draft.day == today && !is_done(w);
        let is_off = plan.is_off(today);
        let called_off = shown.iter().filter(is_open).filter(|_| is_off);
        let is_free = !is_off && !plan.has_race_on(today);
        let is_taken = |off: &Entry| {
            let mut there = entries.iter().filter(|e| e.is_there() && e.day() == today);
            there.any(|entry| entry.kind().is_like(off.kind()))
        };
        let called_on = entries.iter().filter(|entry| {
            entry.state == State::Off && entry.day() == today && is_free && !is_taken(entry)
        });
        let is_open = |w: &&Workout| is_open(w) && !is_off;

        let mondays = |of: &str| -> rusqlite::Result<HashSet<Date>> {
            let sql = format!("SELECT monday FROM plan_week WHERE {of}");
            conn.prepare(&sql)?
                .query_map((), |row| row.get(0))?
                .collect()
        };
        let smaller = mondays("full_minutes IS NOT NULL")?;
        let monday = monday_of(today);
        let is_guessed = smaller.contains(&monday);
        let minutes =
            |workout: &WorkoutDraft| workout.minutes.filter(|_| workout.kind.is_on_foot());
        let counted =
            |counts: &dyn Fn(&Workout) -> bool, size: &dyn Fn(&Entry) -> Option<u32>| -> u32 {
                let in_week = entries.iter().filter(|e| monday_of(e.day()) == monday);
                let counted = in_week.filter(|entry| {
                    let mut shown = shown.iter();
                    shown.any(|shown| shown.id == entry.workout.id && counts(shown))
                });
                counted.filter_map(size).sum()
            };
        let done = actual.done_on_foot(monday, Number::WeekMinutes, &shown, &completing, today);
        let ahead = shown
            .iter()
            .filter(is_open)
            .filter_map(|w| minutes(&w.draft));
        let known = |entry: &Entry| minutes(entry.size());
        // It counts the same as in what stays.
        let as_counted = |entry: &Entry| {
            let is_guessed = is_guessed && entry.workout.race.is_none();
            let guess = Some(usual_minutes(entry.size()));
            known(entry).or(guess.filter(|_| is_guessed && entry.kind().is_on_foot()))
        };
        let all = done.map_or(0, |done| done.amount) + ahead.sum::<u32>();
        Ok(Self {
            before: None,
            limit: Limit::None,
            open_races: actual.open_races(&shown, &completing, today),
            called_off: called_off.map(|w| w.id.clone()).collect(),
            called_on: called_on.map(|e| e.workout.id.clone()).collect(),
            real: Real {
                extra: all.saturating_sub(counted(&|w| is_done(w) || is_open(&w), &known)),
                missed: counted(&|w| w.draft.day < today && is_missed(w), &as_counted),
            },
            put_back: mondays("is_put_back OR full_minutes IS NOT NULL")?,
            smaller,
            dates: plan.dates.iter().map(|date| date.draft.clone()).collect(),
            own_changes,
            entries,
        })
    }

    fn time_off(&self, day: Date) -> impl Iterator<Item = &DateDraft> {
        let dates = self.dates.iter();
        dates.filter(move |date| date.kind == DateKind::TimeOff && date.covers(day))
    }

    fn is_there(&self, entry: &Entry) -> bool {
        entry.is_there() || self.called_on.contains(&entry.workout.id)
    }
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

    fn kind(&self) -> Kind {
        self.workout.draft.kind
    }

    /// Whether it is in the plan, and not deleted.
    fn is_there(&self) -> bool {
        matches!(self.state, State::Filled | State::Own)
    }

    fn size(&self) -> &WorkoutDraft {
        self.done.as_ref().unwrap_or(&self.workout.draft)
    }

    /// The typical workout this one stands for in the week.
    fn stands_for(&self, monday: Date) -> Option<(&str, Date)> {
        let (id, day) = self.from.as_ref()?;
        (monday_of(*day) == monday).then_some((id, *day))
    }

    /// Whether filling anew may take it away.
    fn is_replaceable(&self) -> bool {
        self.state != State::Filled && self.done.is_none() && self.workout.race.is_none()
    }
}

/// Whether filling the week of `monday` from the usual one, as `BringBack`, gives it a workout.
pub(crate) fn can_bring_back(
    conn: &Connection,
    plan: &Plan,
    monday: Date,
    today: Date,
) -> Result<bool, TrainingError> {
    let usual = plan.typical.iter().find(|typical| typical.is_usual);
    let Some((targets, usual)) = plan.week(monday).zip(usual) else {
        return Ok(false);
    };
    let stock = Stock::load(conn, plan, today, OwnChanges::BringBack)?;
    let ahead = Ahead { monday, today };
    let filling = Filling::of(&stock, ahead, targets, &usual.draft.workouts);
    let mut filled = filling.filled.iter();
    Ok(filled.any(|(_, workout)| workout.kind != Kind::Rest))
}

/// What the typical week of this one has on foot for days that were gone by before it was
/// filled, or that are lost to time off.
pub(crate) fn gone_on_foot(
    conn: &Connection,
    plan: &Plan,
    today: Date,
) -> Result<Gone, TrainingError> {
    let monday = monday_of(today);
    let targets = plan.week(monday);
    let typical = targets.and_then(|week| Some((week, plan.typical_of(week)?)));
    let Some((targets, typical)) = typical else {
        return Ok(Gone::default());
    };
    let stock = Stock::load(conn, plan, today, OwnChanges::Keep)?;
    let ahead = Ahead { monday, today };
    Ok(Filling::of(&stock, ahead, targets, &typical.draft.workouts).gone)
}

/// Fills the week of `day` anew from its typical week, in place of what the user changed in the days
/// to come.
pub fn replace_own(store: &Store, edit: &Edit, day: Date) -> Result<(), TrainingError> {
    let tx = store.transaction()?;
    refill(tx, edit, OwnChanges::Replace, |_, monday| {
        monday == monday_of(day)
    })
}

/// Fills those of the weeks with a typical week that `is_concerned` names by their Monday and that
/// have days to come, and commits.
pub(crate) fn refill(
    tx: Transaction<'_>,
    edit: &Edit,
    own_changes: OwnChanges,
    is_concerned: impl Fn(&Plan, Date) -> bool,
) -> Result<(), TrainingError> {
    refill_from(tx, edit, own_changes, None, Limit::None, is_concerned)
}

/// The same for other goals of a week, which were `before`.
pub(crate) fn refill_from(
    tx: Transaction<'_>,
    edit: &Edit,
    own_changes: OwnChanges,
    before: Option<WeekDraft>,
    limit: Limit,
    is_concerned: impl Fn(&Plan, Date) -> bool,
) -> Result<(), TrainingError> {
    let plan = Plan::load(&tx)?;
    let stock = Stock {
        before,
        limit,
        ..Stock::load(&tx, &plan, edit.today, own_changes)?
    };
    for (monday, targets) in &plan.weeks {
        let is_filled = sunday_of(*monday) >= edit.today && is_concerned(&plan, *monday);
        if let Some(typical) = plan.typical_of(targets).filter(|_| is_filled) {
            let typical = &typical.draft.workouts;
            write(&tx, edit, &stock, *monday, targets, typical)?;
        }
    }
    Ok(tx.commit()?)
}

/// What filling a week leads to.
struct Filling<'a> {
    /// Those that give way, unless they are filled again.
    replaced: Vec<&'a Entry>,
    /// Those whose typical workout is filled again beside or instead of them.
    undone: Vec<&'a Entry>,
    filled: Vec<(&'a TypicalWorkout, WorkoutDraft)>,
    gone: Gone,
}

impl<'a> Filling<'a> {
    fn of(
        stock: &'a Stock,
        ahead: Ahead,
        targets: &'a WeekDraft,
        typical: &'a [TypicalWorkout],
    ) -> Self {
        let Ahead { monday, today } = ahead;
        let keeps = stock.own_changes != OwnChanges::Replace;
        let is_called_off = |entry: &Entry| {
            entry.state == State::Filled && stock.called_off.contains(&entry.workout.id)
        };
        let in_week = stock
            .entries
            .iter()
            .filter(|entry| stock.is_there(entry) && monday_of(entry.day()) == monday);
        let (called_off, in_week): (Vec<_>, Vec<_>) =
            in_week.partition(|entry| is_called_off(entry));
        let (fixed, mut replaced): (Vec<_>, Vec<_>) = in_week.into_iter().partition(|entry| {
            !ahead.has(entry.day())
                || entry.done.is_some()
                || (entry.state == State::Own && (keeps || !entry.is_replaceable()))
        });
        replaced.extend(called_off);
        let is_undone = |entry: &Entry| {
            let day = entry.stands_for(monday).map(|(_, day)| day);
            let is_let_go = match stock.own_changes {
                OwnChanges::Keep => false,
                OwnChanges::BringBack => entry.state == State::Removed,
                OwnChanges::Replace => entry.is_replaceable(),
            };
            is_let_go && day.is_some_and(|day| ahead.has(day))
        };
        let is_placed = |workout: &TypicalWorkout| {
            stock.entries.iter().any(|entry| {
                entry.stands_for(monday).is_some_and(|(id, day)| {
                    let is_by_hand = matches!(entry.state, State::Own | State::Removed);
                    let stays =
                        day <= today || entry.done.is_some() || (is_by_hand && !is_undone(entry));
                    let is_off = is_called_off(entry)
                        || (entry.state == State::Off && !stock.is_there(entry));
                    workout.id.as_deref() == Some(id) && stays && !is_off
                })
            })
        };
        let unplaced: Vec<_> = typical.iter().filter(|w| !is_placed(w)).collect();
        // Time off that has begun is no reason to do more later this week.
        let is_lost = |day: Date| {
            let has_begun = stock.time_off(day).any(|date| date.first_day <= today);
            day <= today || (has_begun && monday == monday_of(today))
        };
        let gone = |workout: &TypicalWorkout| {
            let day = workout.day_in(monday);
            // It is what was filled there from another typical week, or entered instead.
            let is_there = stock.entries.iter().any(|entry| {
                let from = entry.stands_for(monday).map(|(_, day)| day);
                let is_that_day = stock.is_there(entry) && entry.day() == day;
                let is_here = is_that_day || (from == Some(day) && entry.state != State::Off);
                is_here && entry.kind().is_like(workout.kind) && !is_called_off(entry)
            });
            let planned = stock.entries.iter().find(|entry| {
                let from = entry.stands_for(monday);
                let is_it = from.is_some_and(|(id, _)| workout.id.as_deref() == Some(id));
                is_it && matches!(entry.state, State::Filled | State::Off)
            });
            let planned = planned.map(|entry| entry.workout.draft.clone());
            let is_gone = is_lost(day) && !is_there;
            is_gone.then(|| planned.unwrap_or_else(|| workout.on(day)))
        };
        let (own, others): (Vec<&Entry>, Vec<_>) = fixed
            .into_iter()
            .partition(|entry| entry.state == State::Own);
        let week = Week {
            monday,
            targets,
            gone: unplaced.iter().filter_map(|w| gone(w)).collect(),
            planned: replaced
                .iter()
                .copied()
                .filter(|entry| entry.state == State::Filled)
                // What time off took comes back in the size it had.
                .chain(stock.entries.iter().filter(|e| e.state == State::Off))
                .filter_map(|entry| Some((entry.stands_for(monday)?.0, &entry.workout.draft)))
                .collect(),
            before: stock.before.as_ref(),
            limit: match stock.limit {
                Limit::None if stock.smaller.contains(&monday) => Limit::Usual,
                limit => limit,
            },
            typical: unplaced,
            long: LongDay::new(monday, targets, typical),
            own: own
                .into_iter()
                .map(|entry| Own {
                    planned: &entry.workout.draft,
                    is_race: entry.workout.race.is_some(),
                    is_entered: entry.from.is_none(),
                    done: entry.done.as_ref(),
                })
                .collect(),
            fixed: others.into_iter().map(Entry::size).collect(),
            dates: stock.dates.iter().collect(),
            has_open_race: stock.open_races.contains(&monday),
            real: stock.put_back.contains(&monday).then(|| {
                let is_this_week = monday == monday_of(today);
                if is_this_week {
                    stock.real
                } else {
                    Real::default()
                }
            }),
        };
        Self {
            gone: week.gone_on_foot(),
            filled: fill(&week, today),
            undone: stock.entries.iter().filter(|e| is_undone(e)).collect(),
            replaced,
        }
    }
}

fn write(
    conn: &Connection,
    edit: &Edit,
    stock: &Stock,
    monday: Date,
    targets: &WeekDraft,
    typical: &[TypicalWorkout],
) -> Result<(), TrainingError> {
    let today = edit.today;
    let Filling {
        replaced,
        undone,
        filled,
        ..
    } = Filling::of(stock, Ahead { monday, today }, targets, typical);

    // What was changed or moved away by hand is no longer the workout that is filled again.
    for entry in undone {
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
            let is_filled = entry.state == State::Filled;
            let is_off = is_filled && stock.time_off(entry.day()).next().is_some();
            // One moved here from another week must not come back there unasked.
            conn.execute(
                "UPDATE plan_workout SET updated_at = ?1, deleted_at = ?1, state = CASE
                     WHEN ?3 THEN 'off'
                     WHEN state = 'own' AND filled_day IS NOT NULL THEN 'removed'
                     ELSE state END
                 WHERE id = ?2",
                (edit.now, &entry.workout.id, is_off),
            )?;
        }
    }
    let bring_back = |entry: &Entry| {
        conn.execute(
            "UPDATE plan_workout SET updated_at = ?1, deleted_at = NULL, state = 'filled'
             WHERE id = ?2",
            (edit.now, &entry.workout.id),
        )
    };
    let in_week = stock
        .entries
        .iter()
        .filter(|e| monday_of(e.day()) == monday);
    for entry in in_week.filter(|e| stock.called_on.contains(&e.workout.id)) {
        bring_back(entry)?;
    }
    let off = |typical: &TypicalWorkout| {
        let mut off = stock.entries.iter().filter(|e| e.state == State::Off);
        off.find(|entry| {
            let from = entry.stands_for(monday).map(|(id, _)| id);
            from == typical.id.as_deref()
        })
    };
    for (typical, draft) in &filled {
        let from = typical.id.as_deref();
        match old(typical) {
            Some(old) if old.workout.draft == *draft => {}
            Some(old) => write_workout(conn, &old.workout.id, edit.now, draft, from)?,
            None => {
                let id = match off(typical) {
                    Some(off) => {
                        bring_back(off)?;
                        forget(conn, &off.workout.id)?;
                        off.workout.id.clone()
                    }
                    None => (edit.new_id)().to_string(),
                };
                write_workout(conn, &id, edit.now, draft, from)?;
            }
        }
    }
    Ok(())
}

fn entries(conn: &Connection) -> rusqlite::Result<Vec<Entry>> {
    let actual = Actual::load(conn)?;
    conn.prepare(&format!(
        "SELECT id, day, kind, is_hard, minutes, distance, climb, note, race, state,
             typical_workout, filled_day FROM {WORKOUTS}
         UNION ALL
         SELECT id, day, kind, is_hard, minutes, distance, climb, note, NULL, state,
             typical_workout, filled_day
         FROM plan_workout WHERE deleted_at IS NOT NULL AND state IN ('removed', 'off')"
    ))?
    .query_map((), |row| {
        let from: Option<String> = row.get(10)?;
        let day: Option<Date> = row.get(11)?;
        let (workout, state) = (workout_of(row)?, row.get(9)?);
        let done = actual.as_linked(&workout);
        Ok(Entry {
            done: done.filter(|_| matches!(state, State::Filled | State::Own)),
            workout,
            state,
            from: from.zip(day),
        })
    })?
    .collect()
}

/// The ids of the workouts the user entered or changed.
pub fn set_by_hand(store: &Store) -> Result<Vec<String>, TrainingError> {
    let sql = format!("SELECT id FROM {WORKOUTS} WHERE state = 'own'");
    let mut stmt = store.conn().prepare(&sql)?;
    let ids = stmt.query_map((), |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Weekday, date};

    use super::*;
    use crate::fixture::{
        add_build_week, add_typical_week, add_workout, build, date_of, done, edit, minutes,
        publish, store, typical, workout, workouts,
    };
    use crate::{
        DateKind, Kind, Source, TrainingError, TypicalWeekDraft, delete_date, delete_typical_week,
        delete_week, delete_workout, read, replace, save_date, save_typical_week, save_week,
        save_workout, set_usual_week, typical_weeks,
    };

    const BEFORE: Date = date(2026, 12, 27);
    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);
    const NEXT: Date = date(2027, 1, 4);
    const USUAL: [(i8, u32); 6] = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];

    /// Two weeks as the usual one, which has 260 minutes.
    fn filled() -> Store {
        let store = store();
        add_build_week(&store);
        for monday in [MONDAY, NEXT] {
            save_week(&store, &edit(BEFORE), monday, usual(260)).unwrap();
            assert_eq!(minutes(&store, monday), USUAL);
        }
        store
    }

    fn usual(minutes: u32) -> WeekDraft {
        WeekDraft {
            source: Source::Usual,
            ..build(minutes)
        }
    }

    fn save(store: &Store, minutes: u32) {
        save_week(store, &edit(BEFORE), MONDAY, usual(minutes)).unwrap();
    }

    /// Changes the workout at `index` of the week.
    fn change(store: &Store, index: usize, change: impl Fn(&mut Workout)) {
        let mut workout = workouts(store, MONDAY).remove(index);
        change(&mut workout);
        save_workout(store, &workout.id, 2, None, workout.draft).unwrap();
    }

    #[test]
    fn a_run_without_a_time_makes_no_other_longer() {
        let wednesday = date(2026, 12, 30);
        // Tuesday, which is to come or gone by, then Friday.
        for (index, is_done, today, day, expected) in [
            (3, false, BEFORE, 2, 40),
            (0, false, wednesday, 5, 60),
            // With the 30 min it took there is something left for the others.
            (0, true, wednesday, 5, 70),
        ] {
            let store = filled();
            change(&store, index, |w| w.draft.minutes = None);
            if is_done {
                publish(&store, &done(1, date(2026, 12, 29), "running", 30, 5000));
            }
            save_week(&store, &edit(today), MONDAY, usual(261)).unwrap();
            let all = minutes(&store, MONDAY);
            assert!(all.contains(&(day, expected)), "{index} {is_done}: {all:?}");
        }
    }

    #[test]
    fn own_entries_stay_until_they_are_replaced() {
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
        save(&store, 320);
        // 50, 60, 30 and 100 are there, so Friday takes 80.
        let sorted = || {
            let mut all = minutes(&store, MONDAY);
            all.sort_unstable();
            all
        };
        let kept = [(1, 60), (2, 50), (5, 80), (6, 30), (6, 90), (7, 100)];
        assert_eq!(sorted(), kept);
        replace_own(&store, &edit(BEFORE), MONDAY).unwrap();
        let anew = [(2, 60), (3, 60), (4, 30), (5, 90), (6, 90), (7, 100)];
        assert_eq!(sorted(), anew);
        assert_eq!(minutes(&store, NEXT), USUAL);
    }

    #[test]
    fn days_gone_by_before_a_plan_make_the_others_no_longer() {
        let store = store();
        add_build_week(&store);
        let id = typical_weeks(&store).unwrap()[0].id.clone();
        let thursday = edit(date(2026, 12, 31));
        set_usual_week(&store, &thursday, &id).unwrap();
        crate::edit::add_week(&store, &thursday).unwrap();
        // Of 260 minutes 40 and 60 are gone by.
        let rest = [(5, 60), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), rest);
        // More than the usual 260 are for all of them, and fewer for what is left.
        for (goal, friday) in [(280, 80), (190, 60), (130, 30)] {
            save_week(&store, &thursday, MONDAY, usual(goal)).unwrap();
            assert_eq!(minutes(&store, MONDAY)[0], (5, friday), "{goal}");
        }
    }

    #[test]
    fn nothing_alike_is_filled_beside_what_was_entered() {
        let entered = |offset: i8, kind| {
            let store = filled();
            let own = WorkoutDraft {
                minutes: Some(20),
                ..workout(date(2026, 12, 28 + offset), kind)
            };
            add_workout(&store, own);
            save(&store, 261);
            let mut days = minutes(&store, MONDAY);
            days.retain(|(day, _)| *day == offset + 1);
            days
        };
        // Neither a run beside a hike nor strength beside strength, but another type.
        assert_eq!(entered(1, Kind::Hike), [(2, 20)]);
        assert_eq!(entered(2, Kind::Run), [(3, 20)]);
        assert_eq!(entered(3, Kind::Strength), [(4, 20)]);
        assert_eq!(entered(3, Kind::Run), [(4, 30), (4, 20)]);
        assert_eq!(entered(1, Kind::Bike), [(2, 40), (2, 20)]);
        // One that was only moved there leaves both.
        let store = filled();
        change(&store, 1, |w| w.draft.day = date(2027, 1, 1));
        save(&store, 261);
        let friday = minutes(&store, MONDAY).into_iter();
        assert_eq!(friday.filter(|(day, _)| *day == 5).count(), 2);
    }

    #[test]
    fn a_workout_moved_to_today_or_another_week_is_not_filled_twice() {
        let store = filled();
        let tuesday = edit(date(2026, 12, 29));
        // Friday's run was done on Tuesday.
        change(&store, 3, |w| w.draft.day = tuesday.today);
        save_week(&store, &tuesday, MONDAY, usual(250)).unwrap();
        let kept = [(2, 40), (2, 60), (3, 60), (4, 30), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), kept);

        let store = filled();
        change(&store, 5, |w| w.draft.day = NEXT);
        save(&store, 200);
        assert_eq!(minutes(&store, MONDAY).last(), Some(&(6, 90)));
        assert_eq!(minutes(&store, NEXT)[0], (1, 100));
        // Filling a week anew leaves the other as it is.
        save(&store, 260);
        replace_own(&store, &edit(BEFORE), MONDAY).unwrap();
        assert_eq!(minutes(&store, MONDAY), USUAL);
        assert_eq!(minutes(&store, NEXT).len(), 7);
    }

    #[test]
    fn a_race_is_never_replaced() {
        let store = filled();
        let sunday = date(2027, 1, 3);
        let ride = DateDraft {
            sport: Some(Kind::Bike),
            minutes: Some(200),
            ..date_of(DateKind::Race, sunday)
        };
        save_date(&store, &edit(BEFORE), "ride", ride).unwrap();
        // Of the runs only the long one leaves, for a race is no day for another.
        let with_race = minutes(&store, MONDAY);
        assert_eq!(with_race.last(), Some(&(7, 200)));
        assert_eq!(with_race.len(), 6);
        replace_own(&store, &edit(BEFORE), sunday).unwrap();
        assert_eq!(minutes(&store, MONDAY), with_race);
        delete_date(&store, &edit(BEFORE), "ride").unwrap();
        assert_eq!(minutes(&store, MONDAY), USUAL);
    }

    #[test]
    fn the_workouts_of_a_day_keep_their_order() {
        let store = store();
        let kinds = [Kind::Run, Kind::Strength];
        let both = kinds.map(|kind| typical(Weekday::Tuesday, kind, 60, 0, 0));
        add_typical_week(&store, "Build", both.to_vec());
        save(&store, 60);
        let shown = || workouts(&store, MONDAY).into_iter().map(|w| w.draft.kind);
        assert!(shown().eq(kinds));
        change(&store, 0, |w| w.draft.minutes = Some(50));
        replace_own(&store, &edit(BEFORE), MONDAY).unwrap();
        assert!(shown().eq(kinds));
    }

    #[test]
    fn the_usual_week_fills_all_weeks_to_come_that_have_a_goal() {
        let store = filled();
        let later = date(2027, 1, 11);
        let put = |source| {
            let draft = WeekDraft {
                source,
                ..WeekDraft::default()
            };
            save_week(&store, &edit(BEFORE), later, draft).unwrap();
        };
        put(Source::Usual);
        assert_eq!(minutes(&store, later), []);
        let mut draft = typical_weeks(&store).unwrap().remove(0).draft;
        let save = |today, draft: &TypicalWeekDraft| {
            save_typical_week(&store, &edit(today), "Build", draft.clone()).unwrap();
        };
        change(&store, 3, |w| w.draft.minutes = Some(70));
        // Thursday's strength moves to Monday and Saturday's bike is something else.
        draft.workouts[2].weekday = Weekday::Monday;
        draft.workouts[4] = typical(Weekday::Saturday, Kind::Other, 45, 0, 0);
        save(BEFORE, &draft);
        let new = [(1, 30), (2, 40), (3, 60), (5, 60), (6, 45), (7, 100)];
        assert_eq!(minutes(&store, NEXT), new);
        let own = [(1, 30), (2, 30), (3, 60), (5, 70), (6, 45), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), own);
        assert_eq!(minutes(&store, later), []);
        // Asked for it, a week without a goal has it as it is.
        put(Source::Other("Build".to_owned()));
        assert_eq!(minutes(&store, later), new);

        // Another usual week is for those without their own.
        let run = typical(Weekday::Friday, Kind::Run, 200, 0, 0);
        add_typical_week(&store, "Camp", vec![run]);
        assert_eq!(minutes(&store, NEXT), new);
        set_usual_week(&store, &edit(date(2027, 1, 3)), "Camp").unwrap();
        assert_eq!(minutes(&store, NEXT), [(5, 260)]);
        assert_eq!(
            (minutes(&store, MONDAY).len(), minutes(&store, later)),
            (6, new.into())
        );

        delete_typical_week(&store, 3, "Camp").unwrap();
        assert_eq!(minutes(&store, NEXT), [(5, 260)]);
        let gone = WeekDraft {
            source: Source::Other("Camp".to_owned()),
            ..usual(100)
        };
        let gone = save_week(&store, &edit(BEFORE), NEXT, gone);
        assert!(matches!(gone, Err(TrainingError::Deleted)));
    }

    #[test]
    fn a_date_refits_the_weeks_it_leaves_and_enters() {
        let store = filled();
        let save = |date| save_date(&store, &edit(BEFORE), "race", date).unwrap();
        save(date_of(DateKind::Race, sunday_of(MONDAY)));
        assert_eq!(minutes(&store, MONDAY)[4..], [(6, 90), (7, 0)]);
        assert_eq!(minutes(&store, NEXT), USUAL);
        save(date_of(DateKind::Race, sunday_of(NEXT)));
        assert_eq!(minutes(&store, MONDAY), USUAL);
        assert_eq!(minutes(&store, NEXT)[4..], [(6, 90), (7, 0)]);
        delete_date(&store, &edit(BEFORE), "race").unwrap();
        assert_eq!(minutes(&store, NEXT), USUAL);
    }

    #[test]
    fn another_plan_is_filled_around_its_workouts() {
        let store = filled();
        delete_workout(&store, 2, &workouts(&store, MONDAY)[0].id).unwrap();
        delete_week(&store, 2, MONDAY).unwrap();
        // Put back, a week does not remember what was deleted in it.
        save(&store, 260);
        assert_eq!(minutes(&store, MONDAY), USUAL);

        let file = r#"{"weeks": [{"monday": "2026-12-28", "hours": 5}, {"monday": "2027-01-04"}],
            "workouts": [{"day": "2026-12-29", "type": "run", "minutes": 90}]}"#;
        replace(&store, &edit(BEFORE), &read(file.as_bytes()).unwrap()).unwrap();
        // 90, 60 and 100 are fixed, so Friday has 50.
        let around = [(2, 90), (3, 60), (4, 30), (5, 50), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), around);
        assert_eq!(minutes(&store, NEXT), []);
        replace_own(&store, &edit(BEFORE), MONDAY).unwrap();
        assert_eq!(minutes(&store, MONDAY)[0], (2, 55));
    }
}
