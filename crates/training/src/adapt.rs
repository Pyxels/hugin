//! Making up for missed workouts: what is missing of the easy ones of this week goes to the easy
//! ones still to come.

use std::collections::{HashMap, HashSet};

use hugin_store::{Store, Transaction};
use jiff::civil::Date;
use rusqlite::Connection;

use crate::TrainingError;
use crate::actual::{Actual, How, Outcome, take_back};
use crate::easier::unease;
use crate::fill::{CLIMB_STEP, LongDay, MINUTES_STEP};
use crate::load::{Growth, load};
use crate::plan::{DateKind, Plan, WORKOUTS, Workout, WorkoutDraft, monday_of};
use crate::spread::{Part, highest, spread};

/// How the body is, as a morning check-in says.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Condition {
    /// None if it is not known.
    pub signal: Option<Signal>,
    /// Whether there is noticeable pain.
    pub hurts: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    Green,
    Amber,
    Red,
}

/// What became of the missed workouts of this week.
#[derive(Debug, Clone, PartialEq)]
pub struct Adapting {
    /// Those that are made up for, by day. A missed one that never is, is not among them.
    pub missed: Vec<Missed>,
    /// The workouts that make up for them, by day, also those that are done meanwhile.
    pub changes: Vec<MadeUp>,
    /// Of all `changes`.
    pub added: Amount,
    /// What does not fit. Nothing while it is held back or put back.
    pub left_out: Amount,
    /// Why nothing is spread. Empty if nothing is missing.
    pub held_back: Vec<HoldBack>,
    /// The user wants this week as it was planned, or made it smaller.
    pub is_put_back: bool,
    /// Today is on time off, and nothing is spread until that is over.
    pub is_off: bool,
    /// Whether a workout that is not done yet is changed.
    pub can_be_put_back: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Missed {
    pub workout: Workout,
    /// What is missing of its planned size.
    pub amount: Amount,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadeUp {
    /// The id of the workout.
    pub workout: String,
    /// More than planned.
    pub added: Amount,
    /// The days of the missed ones. Empty once these were done after all.
    pub from: Vec<Date>,
}

/// What a workout has more than planned.
#[derive(Debug, Clone, PartialEq)]
pub struct Share {
    pub amount: Amount,
    /// As in [`MadeUp`].
    pub from: Vec<Date>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Amount {
    pub minutes: u32,
    pub climb: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldBack {
    /// The last signal.
    Amber,
    Red,
    /// Noticeable, in the last morning check-in.
    Pain,
    /// The load of the last week is this many times the usual one.
    TooFast(f64),
}

impl Amount {
    fn of(workout: &WorkoutDraft) -> Self {
        Self {
            minutes: workout.minutes.unwrap_or(0),
            climb: workout.climb.unwrap_or(0),
        }
    }

    fn is_none(self) -> bool {
        self == Self::default()
    }

    /// Never below 0.
    pub(crate) fn less(self, other: Self) -> Self {
        Self {
            minutes: self.minutes.saturating_sub(other.minutes),
            climb: self.climb.saturating_sub(other.climb),
        }
    }

    /// Less than a step is only rounding.
    pub(crate) fn in_steps(self) -> Self {
        let from = |amount, step| if amount < step { 0 } else { amount };
        Self {
            minutes: from(self.minutes, MINUTES_STEP),
            climb: from(self.climb, CLIMB_STEP),
        }
    }

    pub(crate) fn sum(amounts: impl Iterator<Item = Self>) -> Self {
        amounts.fold(Self::default(), |sum, amount| Self {
            minutes: sum.minutes + amount.minutes,
            climb: sum.climb + amount.climb,
        })
    }
}

/// What the screens show instead of the planned workouts.
pub(crate) struct Overlay {
    /// By the id of the workout: minutes, distance and climbing, and the days these are from.
    adapted: HashMap<String, ([Option<u32>; 3], Vec<Date>)>,
    eased: HashSet<String>,
}

impl Overlay {
    pub fn load(conn: &Connection) -> rusqlite::Result<Self> {
        Ok(Self {
            adapted: conn
                .prepare("SELECT workout, minutes, distance, climb, made_up FROM plan_adapted")?
                .query_map((), |row| {
                    let size = [row.get(1)?, row.get(2)?, row.get(3)?];
                    let from: String = row.get(4)?;
                    let from = from.split_whitespace().filter_map(|day| day.parse().ok());
                    Ok((row.get(0)?, (size, from.collect())))
                })?
                .collect::<Result<_, _>>()?,
            eased: conn
                .prepare("SELECT workout FROM plan_eased WHERE deleted_at IS NULL")?
                .query_map((), |row| row.get(0))?
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn shown(&self, planned: &Workout) -> WorkoutDraft {
        let mut draft = planned.draft.clone();
        if let Some((size, _)) = self.adapted.get(&planned.id) {
            draft.set_size(*size);
        }
        draft.is_hard &= !self.is_eased(planned);
        draft
    }

    /// What `shown` has more than planned.
    pub fn share(&self, planned: &Workout, shown: &WorkoutDraft) -> Option<Share> {
        let amount = Amount::of(shown).less(Amount::of(&planned.draft));
        (!amount.is_none()).then(|| Share {
            amount,
            from: self.from(planned),
        })
    }

    fn from(&self, planned: &Workout) -> Vec<Date> {
        let adapted = self.adapted.get(&planned.id);
        adapted.map(|(_, from)| from.clone()).unwrap_or_default()
    }

    pub fn is_eased(&self, planned: &Workout) -> bool {
        self.eased.contains(&planned.id)
    }
}

impl WorkoutDraft {
    fn size(&self) -> [Option<u32>; 3] {
        [self.minutes, self.distance, self.climb]
    }

    fn set_size(&mut self, size: [Option<u32>; 3]) {
        [self.minutes, self.distance, self.climb] = size;
    }
}

/// What to save of a workout.
pub(crate) struct ByHand {
    /// As it is planned from now on.
    pub draft: WorkoutDraft,
    /// Whether the user changed anything, also to what is planned.
    pub is_own: bool,
}

/// What the user made of `planned` with a form that began with `start`, by default what the screens
/// show, and ended with `draft`. A field left as it began stays as it is planned and shown by now;
/// one that was changed is both planned and shown like that.
pub(crate) fn by_hand(
    conn: &Connection,
    now: i64,
    planned: &Workout,
    start: Option<WorkoutDraft>,
    draft: WorkoutDraft,
) -> rusqlite::Result<ByHand> {
    fn merge<T: PartialEq>(start: &T, end: T, stored: T) -> T {
        if end == *start { stored } else { end }
    }
    let overlay = Overlay::load(conn)?;
    let shown = overlay.shown(planned);
    let start = start.unwrap_or_else(|| shown.clone());
    let is_own = draft != start;
    let sizes = |stored: [Option<u32>; 3]| {
        let ends = start.size().into_iter().zip(draft.size());
        let mut merged = stored;
        for (size, (start, end)) in merged.iter_mut().zip(ends) {
            *size = merge(&start, end, *size);
        }
        merged
    };
    let [size, shown_size] = [planned.draft.size(), shown.size()].map(sizes);
    let is_hard = draft.is_hard;
    let stored = planned.draft.clone();
    let mut merged = WorkoutDraft {
        day: merge(&start.day, draft.day, stored.day),
        kind: merge(&start.kind, draft.kind, stored.kind),
        is_hard: merge(&start.is_hard, is_hard, stored.is_hard),
        note: merge(&start.note, draft.note, stored.note),
        ..stored
    };
    merged.set_size(size);
    // What was skipped or made easy was so for its day.
    let moves = merged.day != planned.draft.day;
    if moves {
        take_back(conn, now, &planned.id, How::Skipped)?;
    }
    if overlay.is_eased(planned) {
        if moves || merged.kind != planned.draft.kind {
            merged.is_hard = is_hard;
            unease(conn, now, &planned.id)?;
        } else if is_hard != start.is_hard {
            unease(conn, now, &planned.id)?;
        }
    }
    // Its share is one of its week.
    if monday_of(merged.day) == monday_of(planned.draft.day) {
        write(conn, &planned.id, size, shown_size, &overlay.from(planned))?;
    } else {
        forget(conn, &planned.id)?;
    }
    Ok(ByHand {
        is_own,
        draft: merged,
    })
}

pub(crate) fn forget(conn: &Connection, workout: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM plan_adapted WHERE workout = ?1", [workout])?;
    Ok(())
}

/// Where a workout comes from.
struct Origin {
    /// By filling, and not changed by hand since.
    is_filled: bool,
    is_long: bool,
    /// The size in the typical week. None for what was entered by hand.
    minutes: Option<u32>,
    climb: Option<u32>,
}

/// A workout of this week.
struct Entry {
    planned: Workout,
    shown: WorkoutDraft,
    /// The days what it has more than planned is from.
    from: Vec<Date>,
    outcome: Option<Outcome>,
    origin: Origin,
    /// Whether it is an easy run or hike, not the long one, and not on time off.
    is_flexible: bool,
}

impl Entry {
    /// Whether it can still change by itself.
    fn is_open(&self, today: Date) -> bool {
        let is_ahead = self.outcome == Some(Outcome::Ahead);
        self.origin.is_filled && self.planned.draft.day > today && is_ahead
    }

    /// What was done of one that is made up for. What was not measured counts as planned.
    fn done_instead(&self) -> Option<Amount> {
        let planned = Amount::of(&self.planned.draft);
        match &self.outcome {
            Some(Outcome::NotDone) if self.is_flexible => Some(Amount::default()),
            Some(Outcome::Done {
                activity: Some(activity),
                is_shorter: true,
                ..
            }) if self.is_flexible => Some(Amount {
                minutes: activity.minutes().unwrap_or(planned.minutes),
                climb: activity.climb().unwrap_or(planned.climb),
            }),
            _ => None,
        }
    }

    /// What it has instead of its planned size, for one that no longer changes.
    fn settled(&self) -> Amount {
        self.done_instead().unwrap_or(Amount::of(&self.shown))
    }
}

/// This week, if it is in the plan.
struct Week {
    is_put_back: bool,
    is_off: bool,
    /// Whether nothing gets longer before a race, as for filling.
    is_held: bool,
    entries: Vec<Entry>,
}

impl Week {
    fn load(conn: &Connection, today: Date) -> rusqlite::Result<Option<Self>> {
        let monday = monday_of(today);
        let plan = Plan::load(conn)?;
        let Some(week) = plan.week(monday) else {
            return Ok(None);
        };
        let shown = Plan::adapted(conn)?.workouts;
        let overlay = Overlay::load(conn)?;
        let actual = Actual::load(conn)?;
        let completing = actual.completing(&shown);
        let mut origins = origins(conn)?;
        let typical = plan
            .typical_of(week)
            .map(|typical| &*typical.draft.workouts);
        let long = LongDay::new(monday, week, typical.unwrap_or_default());
        let entries = plan.workouts.iter().zip(&shown);
        let entries = entries.filter(|(planned, _)| monday_of(planned.draft.day) == monday);
        let entries = entries.filter_map(|(planned, shown)| {
            let origin = origins.remove(&planned.id)?;
            Some(Entry {
                is_flexible: is_flexible(&long, &planned.draft, &origin)
                    && !plan.is_off(planned.draft.day),
                outcome: actual.outcome(shown, &completing, today),
                shown: shown.draft.clone(),
                from: overlay.from(planned),
                planned: planned.clone(),
                origin,
            })
        });
        Ok(Some(Self {
            is_off: plan.is_off(today),
            is_held: actual
                .open_races(&shown, &completing, today)
                .contains(&monday),
            entries: entries.collect(),
            is_put_back: conn.query_row(
                "SELECT is_put_back OR full_minutes IS NOT NULL FROM plan_week WHERE monday = ?1",
                [monday],
                |row| row.get(0),
            )?,
        }))
    }
}

fn origins(conn: &Connection) -> rusqlite::Result<HashMap<String, Origin>> {
    // The typical workout may be deleted by now.
    conn.prepare(&format!(
        "SELECT w.id, w.state = 'filled', coalesce(t.is_long, 0), t.minutes, t.climb
         FROM {WORKOUTS} w LEFT JOIN typical_workout t ON t.id = w.typical_workout"
    ))?
    .query_map((), |row| {
        let origin = Origin {
            is_filled: row.get(1)?,
            is_long: row.get(2)?,
            minutes: row.get(3)?,
            climb: row.get(4)?,
        };
        Ok((row.get(0)?, origin))
    })?
    .collect()
}

fn is_flexible(long: &LongDay<'_>, workout: &WorkoutDraft, origin: &Origin) -> bool {
    // One entered by hand can be the long one. A race is always hard.
    let is_easy = workout.kind.is_on_foot() && !workout.is_hard;
    is_easy && !origin.is_long && (origin.is_filled || !long.is_like(workout, false))
}

impl Plan {
    pub(crate) fn has_race_on(&self, day: Date) -> bool {
        self.has(DateKind::Race, day)
    }

    /// Whether there is time off.
    pub(crate) fn is_off(&self, day: Date) -> bool {
        self.has(DateKind::TimeOff, day)
    }

    fn has(&self, kind: DateKind, day: Date) -> bool {
        let mut dates = self.dates.iter().map(|date| &date.draft);
        dates.any(|date| date.kind == kind && date.covers(day))
    }
}

/// Works out this week anew from the planned one and keeps the sizes for the screens. A workout
/// changes only before its day: from then on it stays as it was last worked out. `last` is what the
/// last check-ins said. None if the plan does not have this week.
pub fn adapt(
    store: &Store,
    today: Date,
    last: Condition,
) -> Result<Option<Adapting>, TrainingError> {
    let tx = store.transaction()?;
    let Some(week) = Week::load(&tx, today)? else {
        return Ok(None);
    };
    let (open, settled): (Vec<_>, Vec<_>) =
        week.entries.iter().partition(|entry| entry.is_open(today));

    // What a workout has more than planned is made up for already.
    let planned = |entry: &&Entry| Amount::of(&entry.planned.draft);
    let missed: Vec<_> = settled
        .iter()
        .filter_map(|entry| {
            let amount = planned(entry).less(entry.done_instead()?);
            let workout = entry.planned.clone();
            (!amount.is_none()).then_some(Missed { workout, amount })
        })
        .collect();
    let is_missed = |day: &Date| missed.iter().any(|m| m.workout.draft.day == *day);
    let mut changes: Vec<_> = settled
        .iter()
        .map(|entry| MadeUp {
            workout: entry.planned.id.clone(),
            added: entry.settled().less(planned(entry)),
            from: entry.from.iter().copied().filter(is_missed).collect(),
        })
        .collect();
    let missing = Amount::sum(missed.iter().map(|missed| missed.amount));
    let missing = missing.less(Amount::sum(changes.iter().map(|change| change.added)));
    let missing = missing.in_steps();

    let taken = |sizes: &[WorkoutDraft]| -> Vec<_> {
        let sizes = open.iter().zip(sizes);
        sizes
            .map(|(entry, size)| Amount::of(size).less(planned(entry)))
            .collect()
    };
    let spread = if week.is_held {
        Amount::default()
    } else {
        missing
    };
    let mut sizes = make_up(&open, spread);
    let mut left_out = missing.less(Amount::sum(taken(&sizes).into_iter()));
    // Where nothing takes any of it, there is nothing to hold back.
    let is_as_planned = week.is_put_back || week.is_off;
    let held_back = if left_out == missing || is_as_planned {
        Vec::new()
    } else {
        reasons(store, today, last)?
    };
    if is_as_planned || !held_back.is_empty() {
        sizes = make_up(&open, Amount::default());
        left_out = Amount::default();
    }
    let added = taken(&sizes);
    let mut spread: Vec<_> = open
        .iter()
        .zip(added)
        .map(|(entry, added)| {
            let mut from: Vec<_> = missed.iter().map(|m| m.workout.draft.day).collect();
            from.retain(|day| *day < entry.planned.draft.day);
            from.dedup();
            MadeUp {
                workout: entry.planned.id.clone(),
                added,
                from: if added.is_none() { Vec::new() } else { from },
            }
        })
        .collect();
    if keep(tx, (&settled, &changes), (&open, &sizes, &spread)).is_err() {
        // As on a full phone. The screens still have the sizes from before.
        let shown: Vec<_> = open.iter().map(|entry| entry.shown.clone()).collect();
        for ((change, added), entry) in spread.iter_mut().zip(taken(&shown)).zip(&open) {
            change.added = added;
            change.from.clone_from(&entry.from);
        }
        left_out = Amount::default();
    }

    changes.extend(spread);
    changes.retain(|change| !change.added.is_none());
    let day_of = |change: &MadeUp| {
        week.entries
            .iter()
            .position(|e| e.planned.id == change.workout)
    };
    changes.sort_by_key(day_of);
    Ok(Some(Adapting {
        added: Amount::sum(changes.iter().map(|change| change.added)),
        left_out: left_out.in_steps(),
        can_be_put_back: changes.iter().any(|change| {
            let mut entries = week.entries.iter();
            entries.any(|e| e.planned.id == change.workout && e.outcome == Some(Outcome::Ahead))
        }),
        is_put_back: week.is_put_back,
        is_off: week.is_off,
        missed,
        changes,
        held_back,
    }))
}

fn reasons(store: &Store, today: Date, last: Condition) -> Result<Vec<HoldBack>, TrainingError> {
    let signal = match last.signal {
        Some(Signal::Amber) => Some(HoldBack::Amber),
        Some(Signal::Red) => Some(HoldBack::Red),
        Some(Signal::Green) | None => None,
    };
    let pain = last.hurts.then_some(HoldBack::Pain);
    let load = load(store, today)?.filter(|load| load.growth == Growth::TooFast);
    let load = load.map(|load| HoldBack::TooFast(load.ratio));
    Ok([signal, pain, load].into_iter().flatten().collect())
}

/// The planned workouts with `missing` spread over those that take some, as filling does it.
fn make_up(open: &[&Entry], missing: Amount) -> Vec<WorkoutDraft> {
    let planned = open.iter().map(|entry| entry.planned.draft.clone());
    let mut sizes: Vec<_> = planned.collect();
    for (index, minutes) in share_out(open, missing.minutes, MINUTES_STEP, |entry| {
        entry.planned.draft.minutes.zip(entry.origin.minutes)
    }) {
        sizes[index].resize(minutes);
    }
    for (index, climb) in share_out(open, missing.climb, CLIMB_STEP, |entry| {
        entry.planned.draft.climb.zip(entry.origin.climb)
    }) {
        sizes[index].climb = Some(climb);
    }
    sizes
}

/// The indexes of the workouts that take some of `missing`, with their new size. `sizes` gives the
/// planned and the usual size of one.
fn share_out(
    open: &[&Entry],
    missing: u32,
    step: u32,
    sizes: impl Fn(&Entry) -> Option<(u32, u32)>,
) -> Vec<(usize, u32)> {
    if missing == 0 {
        return Vec::new();
    }
    let flexible = open
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.is_flexible);
    let taking: Vec<_> = flexible
        .filter_map(|(index, entry)| Some((index, sizes(entry)?)))
        .filter(|(_, (planned, usual))| {
            let highest = highest(i64::from(*usual), i64::from(step));
            *planned > 0 && i64::from(planned + step) <= highest
        })
        .collect();
    let parts: Vec<_> = taking
        .iter()
        .map(|(_, (planned, usual))| Part {
            usual: *usual,
            least: Some(*planned),
            is_limited: true,
            most: None,
        })
        .collect();
    let planned: u32 = taking.iter().map(|(_, (planned, _))| planned).sum();
    let indexes = taking.iter().map(|(index, _)| *index);
    indexes
        .zip(spread(planned + missing, &parts, step))
        .collect()
}

/// Writes what is new of the workouts that no longer change, and of those still open.
fn keep(
    tx: Transaction<'_>,
    (settled, made_up): (&[&Entry], &[MadeUp]),
    (open, sizes, spread): (&[&Entry], &[WorkoutDraft], &[MadeUp]),
) -> rusqlite::Result<()> {
    let settled = settled.iter().map(|entry| (*entry, entry.shown.size()));
    let open = open.iter().zip(sizes);
    let open = open.map(|(entry, size)| (*entry, size.size()));
    let changes = made_up.iter().chain(spread);
    for ((entry, size), change) in settled.chain(open).zip(changes) {
        if entry.shown.size() != size || entry.from != change.from {
            let planned = entry.planned.draft.size();
            write(&tx, &entry.planned.id, planned, size, &change.from)?;
        }
    }
    tx.commit()
}

/// Keeps the `shown` size of a workout, with the days it is `from`, if it is not the `planned` one.
fn write(
    conn: &Connection,
    workout: &str,
    planned: [Option<u32>; 3],
    shown: [Option<u32>; 3],
    from: &[Date],
) -> rusqlite::Result<()> {
    if shown == planned {
        return forget(conn, workout);
    }
    let [minutes, distance, climb] = shown;
    let from: Vec<_> = from.iter().map(Date::to_string).collect();
    conn.execute(
        "INSERT INTO plan_adapted (workout, minutes, distance, climb, made_up)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (workout) DO UPDATE SET minutes = excluded.minutes,
             distance = excluded.distance, climb = excluded.climb, made_up = excluded.made_up",
        (workout, minutes, distance, climb, from.join(" ")),
    )?;
    Ok(())
}

/// Gives this week its planned workouts back, except those that are done, and keeps them.
pub fn put_back(store: &Store, now: i64, today: Date) -> Result<(), TrainingError> {
    let tx = store.transaction()?;
    let week = Week::load(&tx, today)?.ok_or(TrainingError::DayOutsidePlan)?;
    tx.execute(
        "UPDATE plan_week SET updated_at = ?1, is_put_back = 1 WHERE monday = ?2",
        (now, monday_of(today)),
    )?;
    let ahead = week.entries.iter();
    for entry in ahead.filter(|entry| entry.outcome == Some(Outcome::Ahead)) {
        forget(&tx, &entry.planned.id)?;
    }
    Ok(tx.commit()?)
}

#[cfg(test)]
mod tests {
    use hugin_store::{activity, metric};
    use jiff::civil::{Weekday, date};
    use uuid::Uuid;

    use super::*;
    use crate::easier::{Relief, make_easier};
    use crate::fixture::{
        add_date, add_typical_week, add_workout, date_of, done, edit, minutes, publish, store,
        typical, workout, workouts,
    };
    use crate::{
        Change, Correction, DateDraft, Kind, Source, TypicalWorkout, WeekDraft, WeekSize, correct,
        delete_date, delete_workout, make_change, read, replace, save_date, save_week,
        save_workout, week_actual,
    };

    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);
    const TUE: Date = date(2026, 12, 29);
    const WED: Date = date(2026, 12, 30);
    const THU: Date = date(2026, 12, 31);
    const FRI: Date = date(2027, 1, 1);
    const SAT: Date = date(2027, 1, 2);
    const SUN: Date = date(2027, 1, 3);
    const FINE: Condition = Condition {
        signal: Some(Signal::Green),
        hurts: false,
    };

    /// |     | type      | min | m      | climb |
    /// | --- | --------- | --- | ------ | ----- |
    /// | Tue | easy run  | 40  | 6 000  | 100   |
    /// | Wed | hard run  | 60  | 10 000 | 100   |
    /// | Thu | easy run  | 60  | 9 000  | 100   |
    /// | Fri | strength  | 30  | 0      | 0     |
    /// | Sat | easy hike | 80  | 8 000  | 300   |
    /// | Sun | long run  | 100 | 15 000 | 150   |
    ///
    /// The watch has uploaded everything before `until`.
    fn planned(until: Date) -> Store {
        planned_for(340, until)
    }

    fn planned_for(goal: u32, until: Date) -> Store {
        let store = store();
        let hard = TypicalWorkout {
            is_hard: true,
            ..typical(Weekday::Wednesday, Kind::Run, 60, 10_000, 100)
        };
        let long = TypicalWorkout {
            is_long: true,
            ..typical(Weekday::Sunday, Kind::Run, 100, 15_000, 150)
        };
        let workouts = vec![
            typical(Weekday::Tuesday, Kind::Run, 40, 6000, 100),
            hard,
            typical(Weekday::Thursday, Kind::Run, 60, 9000, 100),
            typical(Weekday::Friday, Kind::Strength, 30, 0, 0),
            typical(Weekday::Saturday, Kind::Hike, 80, 8000, 300),
            long,
        ];
        add_typical_week(&store, "Base", workouts);
        save_week(&store, &before(), MONDAY, base(goal)).unwrap();
        upload(&store, until);
        store
    }

    fn before() -> crate::Edit {
        edit(date(2026, 12, 27))
    }

    fn base(minutes: u32) -> WeekDraft {
        WeekDraft {
            minutes: Some(minutes),
            source: Source::Other("Base".to_owned()),
            ..WeekDraft::default()
        }
    }

    fn upload(store: &Store, until: Date) {
        let days = date(2026, 1, 1)..until;
        metric::set_complete(store.conn(), activity::COMPLETE, days).unwrap();
    }

    fn adapted(store: &Store, today: Date) -> Adapting {
        adapt(store, today, FINE).unwrap().unwrap()
    }

    fn sizes(store: &Store) -> Vec<[u32; 3]> {
        let all = workouts(store, MONDAY).into_iter();
        all.map(|w| w.draft.size().map(Option::unwrap_or_default))
            .collect()
    }

    /// Those of Tuesday, Thursday and Saturday, for the others never change.
    fn easy_ones(store: &Store) -> [[u32; 3]; 3] {
        let all = sizes(store);
        let others = [[60, 10_000, 100], [30, 0, 0], [100, 15_000, 150]];
        assert_eq!([all[1], all[3], all[5]], others);
        [all[0], all[2], all[4]]
    }

    fn easy_minutes(store: &Store) -> [u32; 3] {
        easy_ones(store).map(|size| size[0])
    }

    fn id(store: &Store, index: usize) -> String {
        workouts(store, MONDAY)[index].id.clone()
    }

    fn amount(minutes: u32, climb: u32) -> Amount {
        Amount { minutes, climb }
    }

    const TUESDAY: [u32; 3] = [40, 6000, 100];
    const THURSDAY: [u32; 3] = [60, 9000, 100];
    const SATURDAY: [u32; 3] = [80, 8000, 300];

    /// On Wednesday the 40 min and 100 m of Tuesday are missing.
    ///
    /// - Thursday and Saturday have 140 min, so they get 180: 77.1 and 102.9, rounded to 75 and
    ///   105. Their distance grows along: 9 km * 75 / 60 = 11.25 and 8 km * 105 / 80 = 10.5.
    /// - They have 400 m, so they get 500: 125 and 375, of which the first is rounded up.
    ///
    /// On Friday Thursday was not done either. It has taken 15 min and 50 m of Tuesday, which are
    /// lost with it, so 40 + 60 min and 100 + 100 m are missing. Saturday takes no more than one and
    /// a half times its usual size, 120 min and 450 m, and 60 min and 50 m are left out.
    #[test]
    fn a_week_worked_out_by_hand() {
        let store = planned(WED);
        let week = adapted(&store, WED);
        let thursday = [75, 11_300, 150];
        assert_eq!(easy_ones(&store), [TUESDAY, thursday, [105, 10_500, 350]]);
        assert_eq!(week.missed.len(), 1);
        assert_eq!(week.missed[0].workout.draft.day, TUE);
        assert_eq!(week.missed[0].amount, amount(40, 100));
        let changes: Vec<_> = week
            .changes
            .iter()
            .map(|c| (&*c.workout, c.added))
            .collect();
        let shown = workouts(&store, MONDAY).remove(2);
        assert_eq!(shown.planned.unwrap().size(), THURSDAY.map(Some));
        let from_tuesday = Share {
            amount: amount(15, 50),
            from: vec![TUE],
        };
        assert_eq!(shown.added, Some(from_tuesday.clone()));
        let (first, second) = (id(&store, 2), id(&store, 4));
        let expected = [(&*first, amount(15, 50)), (&*second, amount(25, 50))];
        assert_eq!(changes, expected);
        assert_eq!((week.added, week.left_out), (amount(40, 100), amount(0, 0)));
        assert!(week.held_back.is_empty() && week.can_be_put_back);
        // Again it is the same, for nothing is added to what was added.
        assert_eq!(adapted(&store, WED), week);
        assert_eq!(easy_ones(&store), [TUESDAY, thursday, [105, 10_500, 350]]);

        upload(&store, FRI);
        let week = adapted(&store, FRI);
        assert_eq!(easy_ones(&store), [TUESDAY, thursday, [120, 12_000, 450]]);
        let missed: Vec<_> = week.missed.iter().map(|missed| missed.amount).collect();
        assert_eq!(missed, [amount(40, 100), amount(60, 100)]);
        let from: Vec<_> = week.changes.iter().map(|change| &*change.from).collect();
        assert_eq!(from, [[TUE, THU]]);
        assert_eq!(
            (week.added, week.left_out),
            (amount(40, 150), amount(60, 50))
        );

        // Thursday still says what it got, which was not of its own day.
        let shown = workouts(&store, MONDAY).remove(2);
        assert_eq!(shown.added, Some(from_tuesday));

        // The week lacks what was left out and the hard hour, which is never made up.
        let totals = week_actual(&store, MONDAY, FRI).unwrap().totals.unwrap();
        assert_eq!(totals.minutes.off, Some(-120));
    }

    #[test]
    fn a_late_activity_takes_its_share_back() {
        let store = planned(WED);
        adapted(&store, WED);
        let run = done(1, TUE, "running", 40, 6000);
        publish(&store, &run);
        let week = adapted(&store, WED);
        assert_eq!(easy_ones(&store), [TUESDAY, THURSDAY, SATURDAY]);
        assert_eq!((week.missed, week.changes), (vec![], vec![]));

        // On Thursday the workout of today keeps what it got, and only that is made up for.
        activity::withdraw(store.conn(), 1).unwrap();
        adapted(&store, WED);
        assert_eq!(easy_minutes(&store), [40, 75, 105]);
        assert_eq!(easy_minutes_on(&store, THU), [40, 75, 105]);
        publish(&store, &run);
        let week = adapted(&store, THU);
        assert_eq!(easy_minutes(&store), [40, 75, 80]);
        assert_eq!(week.missed, []);
        assert_eq!(week.added, amount(15, 50));
        assert_eq!(week.changes[0].from, []);
        let shown = workouts(&store, MONDAY).remove(2);
        assert_eq!(shown.added.unwrap().from, []);
        // It can be put back, but not once it is done.
        assert!(week.can_be_put_back);
        publish(&store, &done(2, THU, "running", 75, 11_000));
        assert!(!adapted(&store, THU).can_be_put_back);
    }

    fn easy_minutes_on(store: &Store, today: Date) -> [u32; 3] {
        adapted(store, today);
        easy_minutes(store)
    }

    /// Thursday has 75 min instead of 60 in place of Tuesday.
    #[test]
    fn a_workout_is_measured_against_its_size_on_its_day() {
        let saturday = |minutes| {
            let store = planned(WED);
            adapted(&store, WED);
            upload(&store, FRI);
            publish(&store, &done(1, THU, "running", minutes, 5000));
            let week = adapted(&store, FRI);
            (easy_minutes(&store)[2], week.left_out.minutes)
        };
        // Half of 75: of the 40 of Tuesday 25 are still to be made up for.
        assert_eq!(saturday(38), (105, 0));
        // Shorter, 23 of its own 60 are missing as well: 63, of which 40 fit.
        assert_eq!(saturday(37), (120, 23));
        assert_eq!(saturday(150), (105, 0));
    }

    #[test]
    fn climbing_that_was_not_measured_is_not_missing() {
        let store = planned(WED);
        publish(&store, &done(1, TUE, "treadmill_running", 10, 1500));
        assert_eq!(adapted(&store, WED).missed[0].amount, amount(30, 0));
        let mut run = done(1, TUE, "running", 10, 1500);
        run.climb = Some(20.0);
        publish(&store, &run);
        assert_eq!(adapted(&store, WED).missed[0].amount, amount(30, 80));
    }

    #[test]
    fn only_what_is_known_to_be_missed_is_made_up_for() {
        let is_made_up = |store: &Store, today| {
            adapted(store, today);
            easy_minutes(store)[2] > 80
        };
        // Neither while the watch may still upload it, nor without Garmin.
        let store = planned(TUE);
        assert!(!is_made_up(&store, WED));
        upload(&store, WED);
        assert!(is_made_up(&store, WED));
        let tuesday = id(&store, 0);
        let put_right = |correction| {
            correct(&store, Uuid::now_v7(), 1, &tuesday, correction).unwrap();
        };
        put_right(Correction::Mark);
        assert!(!is_made_up(&store, WED));
        put_right(Correction::Unmark);
        assert!(is_made_up(&store, WED));
        publish(&store, &done(1, MONDAY, "running", 40, 6000));
        put_right(Correction::Link(1));
        assert!(!is_made_up(&store, WED));
        put_right(Correction::Unlink(1));
        assert!(is_made_up(&store, WED));
        metric::set_complete(store.conn(), activity::COMPLETE, WED..WED).unwrap();
        assert!(!is_made_up(&store, WED));

        // A new week starts anew.
        let store = planned(date(2027, 1, 4));
        save_week(&store, &before(), date(2027, 1, 4), base(340)).unwrap();
        assert_eq!(adapted(&store, date(2027, 1, 4)).missed, []);
        assert_eq!(adapt(&store, date(2027, 1, 11), FINE).unwrap(), None);
    }

    #[test]
    fn hard_ones_the_long_one_and_races_are_not_made_up_for() {
        let missed = |store: &Store, today| {
            let missed = adapted(store, today).missed.into_iter();
            missed.map(|m| m.workout.draft.day).collect::<Vec<_>>()
        };
        let store = planned(SUN);
        // The hard run made easy stays a hard one, and the long one comes earlier.
        make_easier(&store, Uuid::now_v7(), 1, &id(&store, 1), Relief::Easy).unwrap();
        let mut long = workouts(&store, MONDAY)[5].clone();
        long.draft.day = FRI;
        save_workout(&store, &long.id, 1, None, long.draft).unwrap();
        add_date(&store, "Town Run", DateKind::Race, MONDAY, MONDAY);
        let bike = WorkoutDraft {
            minutes: Some(60),
            ..workout(MONDAY, Kind::Bike)
        };
        add_workout(&store, bike);
        assert_eq!(missed(&store, SUN), [TUE, THU, SAT]);

        // By hand: a race, and nearly as far as the longest day.
        let run = |day, distance| WorkoutDraft {
            minutes: Some(60),
            distance: Some(distance),
            ..workout(day, Kind::Run)
        };
        let store = planned(SUN);
        let draft = WeekDraft {
            longest: Some(15_000),
            ..base(340)
        };
        save_week(&store, &before(), MONDAY, draft).unwrap();
        add_date(&store, "Town Run", DateKind::Race, MONDAY, MONDAY);
        add_workout(&store, run(FRI, 13_500));
        assert_eq!(missed(&store, SUN), [TUE, THU, SAT]);
        add_workout(&store, run(FRI, 13_400));
        assert_eq!(missed(&store, SUN), [TUE, THU, FRI, SAT]);
    }

    #[test]
    fn each_reason_holds_it_back() {
        let store = planned(WED);
        let hold = |signal, hurts| {
            let week = adapt(&store, WED, Condition { signal, hurts }).unwrap();
            (week.unwrap().held_back, easy_minutes(&store)[2])
        };
        assert_eq!(hold(None, false), (vec![], 105));
        assert_eq!(
            hold(Some(Signal::Amber), false),
            (vec![HoldBack::Amber], 80)
        );
        assert_eq!(hold(Some(Signal::Green), false), (vec![], 105));
        assert_eq!(hold(Some(Signal::Red), false), (vec![HoldBack::Red], 80));
        assert_eq!(hold(None, true), (vec![HoldBack::Pain], 80));
        // 100 this week and 60 before make 40 a week.
        for (id, day, load) in [
            (1, date(2026, 11, 1), 0.0),
            (2, date(2026, 12, 14), 60.0),
            (3, MONDAY, 100.0),
        ] {
            let mut ride = done(id, day, "road_biking", 60, 0);
            ride.load = Some(load);
            publish(&store, &ride);
        }
        let too_fast = HoldBack::TooFast(2.5);
        assert_eq!(hold(None, false), (vec![too_fast], 80));
        let all = vec![HoldBack::Red, HoldBack::Pain, too_fast];
        assert_eq!(hold(Some(Signal::Red), true), (all, 80));
        let week = adapt(&store, WED, FINE).unwrap().unwrap();
        assert_eq!(week.missed.len(), 1);
        assert_eq!((week.added, week.left_out), (amount(0, 0), amount(0, 0)));

        // With nothing left that could take it, holding back is not the reason.
        upload(&store, SUN);
        let last = Condition {
            signal: Some(Signal::Red),
            hurts: true,
        };
        let week = adapt(&store, SUN, last).unwrap().unwrap();
        assert!(week.held_back.is_empty() && week.left_out.minutes > 0);

        // Without anything missing there is nothing to explain.
        publish(&store, &done(4, TUE, "running", 40, 6000));
        assert_eq!(hold(Some(Signal::Red), true), (vec![], 80));
    }

    #[test]
    fn a_week_put_back_stays_as_planned() {
        let store = planned(WED);
        adapted(&store, WED);
        put_back(&store, 2, WED).unwrap();
        assert_eq!(easy_ones(&store), [TUESDAY, THURSDAY, SATURDAY]);
        upload(&store, FRI);
        let week = adapted(&store, FRI);
        assert!(week.is_put_back && !week.can_be_put_back);
        assert!(week.held_back.is_empty() && week.changes.is_empty());
        assert_eq!(easy_minutes(&store), [40, 60, 80]);
        // Changing its target keeps that.
        save_week(&store, &before(), MONDAY, base(345)).unwrap();
        assert!(adapted(&store, FRI).is_put_back);

        // The workout of today is put back too, and one that is done keeps its size.
        for (today, thursday) in [(THU, 60), (FRI, 75)] {
            let store = planned(WED);
            adapted(&store, WED);
            put_back(&store, 2, today).unwrap();
            assert_eq!(easy_minutes(&store), [40, thursday, 80]);
        }
    }

    #[test]
    fn workouts_changed_by_hand_stay_and_the_others_take_it() {
        let store = planned(WED);
        adapted(&store, WED);
        let mut thursday = workouts(&store, MONDAY)[2].clone();
        // Saved as shown it is no own change, and with a note it keeps what it got.
        save_workout(&store, &thursday.id, 1, None, thursday.draft.clone()).unwrap();
        save_week(&store, &before(), MONDAY, base(341)).unwrap();
        adapted(&store, WED);
        thursday.draft.note = Some("Along the lake".to_owned());
        save_workout(&store, &thursday.id, 1, None, thursday.draft.clone()).unwrap();
        assert_eq!(easy_minutes_on(&store, WED), [40, 75, 105]);
        publish(&store, &done(1, TUE, "running", 40, 6000));
        assert_eq!(easy_minutes_on(&store, WED), [40, 75, 80]);
        activity::withdraw(store.conn(), 1).unwrap();

        // With another size it is as entered, and Saturday takes all that fits.
        thursday.draft.minutes = Some(50);
        save_workout(&store, &thursday.id, 1, None, thursday.draft.clone()).unwrap();
        assert_eq!(easy_minutes_on(&store, WED), [40, 50, 120]);
        delete_workout(&store, 1, &id(&store, 4)).unwrap();
        // Thursday still has the climbing it got.
        assert_eq!(adapted(&store, WED).left_out, amount(40, 50));
    }

    /// Changes a workout in a form that began with `start`.
    fn save(store: &Store, start: &Workout, change: impl Fn(&mut WorkoutDraft)) {
        let mut draft = start.draft.clone();
        change(&mut draft);
        crate::save_workout(store, &start.id, 1, Some(start.draft.clone()), draft).unwrap();
    }

    #[test]
    fn a_form_open_during_a_sync_does_not_bring_the_share_back() {
        let store = planned(WED);
        adapted(&store, WED);
        let saturday = workouts(&store, MONDAY)[4].clone();
        assert_eq!(saturday.draft.minutes, Some(105));
        publish(&store, &done(1, TUE, "running", 40, 6000));
        adapted(&store, WED);
        save(&store, &saturday, |draft| {
            draft.note = Some("Hut open".to_owned());
        });
        adapted(&store, WED);
        assert_eq!(easy_ones(&store), [TUESDAY, THURSDAY, SATURDAY]);
        assert_eq!(planned_minutes(&store), [40, 60, 80]);
        let note = workouts(&store, MONDAY)[4].draft.note.clone();
        assert_eq!(note.as_deref(), Some("Hut open"));

        // Typed back to what is planned it is an own one, which no longer grows.
        let store = planned(WED);
        adapted(&store, WED);
        let saturday = workouts(&store, MONDAY)[4].clone();
        publish(&store, &done(1, TUE, "running", 40, 6000));
        adapted(&store, WED);
        save(&store, &saturday, |draft| draft.minutes = Some(80));
        activity::withdraw(store.conn(), 1).unwrap();
        assert_eq!(easy_minutes_on(&store, WED), [40, 90, 80]);
    }

    /// Thursday has 75 min and 150 m instead of 60 and 100. With 200 m by hand its 15 min stay made
    /// up for, and Saturday takes the other 25 and all 100 m.
    #[test]
    fn a_changed_size_leaves_the_others_adapted() {
        let store = planned(WED);
        adapted(&store, WED);
        let thursday = workouts(&store, MONDAY)[2].clone();
        save(&store, &thursday, |draft| draft.climb = Some(200));
        let week = adapted(&store, WED);
        let expected = [TUESDAY, [75, 11_300, 200], [105, 10_500, 400]];
        assert_eq!(easy_ones(&store), expected);
        assert_eq!(week.added, amount(40, 100));
        assert_eq!(planned_minutes(&store), [40, 60, 80]);
        let planned = workouts(&store, MONDAY).remove(2).planned.unwrap();
        assert_eq!(planned.size(), [60, 9000, 200].map(Some));

        // Entered by hand, the planned time is an own one too.
        let saturday = workouts(&store, MONDAY)[4].clone();
        save(&store, &saturday, |draft| draft.minutes = Some(80));
        assert_eq!(adapted(&store, WED).left_out.minutes, 25);
        assert_eq!(easy_minutes(&store), [40, 75, 80]);
    }

    #[test]
    fn a_workout_moved_to_another_week_leaves_its_share() {
        let store = planned(WED);
        let next = date(2027, 1, 4);
        save_week(&store, &before(), next, WeekDraft::default()).unwrap();
        adapted(&store, WED);
        let thursday = workouts(&store, MONDAY)[2].clone();
        save(&store, &thursday, |draft| draft.day = next);
        adapted(&store, WED);
        let moved = workouts(&store, next).remove(0);
        assert_eq!(
            (moved.draft.size(), moved.planned),
            (THURSDAY.map(Some), None)
        );
        let saturday = workouts(&store, MONDAY)[3].draft.minutes;
        assert_eq!(saturday, Some(120));

        // Within the week it takes it along.
        let store = planned(WED);
        adapted(&store, WED);
        let thursday = workouts(&store, MONDAY)[2].clone();
        save(&store, &thursday, |draft| draft.day = FRI);
        adapted(&store, WED);
        let friday = workouts(&store, FRI).into_iter();
        let mut friday = friday.filter(|w| w.id == thursday.id);
        assert_eq!(friday.next().unwrap().draft.minutes, Some(75));
    }

    #[test]
    fn a_full_phone_shows_the_sizes_from_before() {
        let store = planned(WED);
        let block = "CREATE TEMP TRIGGER full BEFORE INSERT ON main.plan_adapted
                     BEGIN SELECT raise(ABORT, 'full'); END";
        store.conn().execute_batch(block).unwrap();
        let week = adapted(&store, WED);
        assert_eq!(easy_ones(&store), [TUESDAY, THURSDAY, SATURDAY]);
        assert_eq!((week.changes, week.left_out), (vec![], amount(0, 0)));
        assert_eq!(week.missed.len(), 1);
        store.conn().execute_batch("DROP TRIGGER full").unwrap();
        assert_eq!(adapted(&store, WED).added, amount(40, 100));
    }

    #[test]
    fn filling_starts_from_the_planned_sizes() {
        let store = planned(WED);
        adapted(&store, WED);
        // 220 are there until Wednesday, for strength, and for the long one: 170 are left for 140.
        let wednesday = edit(WED);
        save_week(&store, &wednesday, MONDAY, base(370)).unwrap();
        let fitted = [40, 75, 95];
        assert_eq!(planned_minutes(&store), fitted);
        // Of 40 more, 15 and 25 fit below 90 and 120.
        assert_eq!(easy_minutes_on(&store, WED), [40, 90, 120]);
        // On Thursday its workout stays, and the target still counts it as planned.
        save_week(&store, &edit(THU), MONDAY, base(375)).unwrap();
        assert_eq!(planned_minutes(&store), [40, 75, 100]);
        assert_eq!(easy_minutes_on(&store, THU), [40, 90, 120]);
    }

    #[test]
    fn a_week_made_smaller_catches_nothing_up_and_holds_its_hours() {
        let hours = |store: &Store, today| {
            let week = week_actual(store, MONDAY, today).unwrap();
            week.totals.unwrap().minutes.total
        };
        for (size, minutes) in [(WeekSize::Less, Some(300)), (WeekSize::Easy, None)] {
            let store = planned(WED);
            assert_eq!(easy_minutes_on(&store, WED), [40, 75, 105]);
            let (day, now) = (MONDAY, edit(WED));
            let change = Change::ResizeWeek { day, size, minutes };
            make_change(&store, &now, FINE, change, "it").unwrap();
            assert!(adapted(&store, WED).is_put_back);
            let chosen = Plan::load(store.conn())
                .unwrap()
                .week(MONDAY)
                .unwrap()
                .minutes;
            // Of the hard hour and 100 long minutes none go, and the others not below their half.
            let least = 60 + 100 + 30 + 40;
            assert!(hours(&store, WED) <= chosen.unwrap().max(least));
            // It was 60 and 80 before, and Friday changes nothing.
            let [_, thursday, saturday] = easy_minutes_on(&store, WED);
            assert!(thursday <= 60 && saturday <= 80);
            upload(&store, FRI);
            assert_eq!(easy_minutes_on(&store, FRI), [40, thursday, saturday]);
        }
        // What was done counts as it was: 90 instead of 40 minutes leave 250 of 340 for the rest.
        let store = planned(TUE);
        publish(&store, &done(1, TUE, "running", 90, 13_000));
        save_week(&store, &edit(WED), MONDAY, base(338)).unwrap();
        assert_eq!(easy_minutes_on(&store, WED), [40, 35, 50]);
        assert_eq!(hours(&store, WED), 335);
        // So does a week to come.
        let store = planned(MONDAY);
        save_week(&store, &before(), MONDAY, base(330)).unwrap();
        assert_eq!(easy_minutes_on(&store, WED), [40, 55, 75]);
        assert!(adapted(&store, WED).is_put_back);
    }

    #[test]
    fn a_run_missed_on_time_off_is_not_made_up_for() {
        let store = planned(WED);
        assert_eq!(easy_minutes_on(&store, WED), [40, 75, 105]);
        let flu = DateDraft {
            last_day: WED,
            ..date_of(DateKind::TimeOff, TUE)
        };
        save_date(&store, &edit(WED), "flu", flu).unwrap();
        // The hard run of today goes too, and nothing gets longer for either.
        assert_eq!(adapted(&store, WED).missed, []);
        let left = [(2, 40), (4, 60), (5, 30), (6, 80), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), left);
    }

    fn ill(first_day: Date, last_day: Date) -> DateDraft {
        DateDraft {
            last_day,
            ..date_of(DateKind::TimeOff, first_day)
        }
    }

    /// The minutes there are on a weekday, counted from 1.
    fn on(store: &Store, weekday: i8) -> Vec<u32> {
        let all = minutes(store, MONDAY).into_iter();
        let on_day = all.filter(|(day, _)| *day == weekday);
        on_day.map(|(_, minutes)| minutes).collect()
    }

    #[test]
    fn what_is_missed_or_called_off_makes_nothing_longer() {
        let today = edit(WED);
        let easy = |store: &Store| {
            adapted(store, WED);
            (on(store, 4)[0], on(store, 6)[0])
        };
        // With fewer hours than usual, once made smaller and once planned like that.
        for is_smaller in [true, false] {
            let start = || {
                let store = planned_for(if is_smaller { 340 } else { 280 }, WED);
                save_week(&store, &before(), MONDAY, base(280)).unwrap();
                if !is_smaller {
                    put_back(&store, 1, WED).unwrap();
                }
                store
            };
            let sizes = (40, 55);
            let climbing = |climb| WeekDraft {
                climb: Some(climb),
                ..base(280)
            };
            let store = start();
            assert_eq!(easy(&store), sizes);
            for climb in [500, 700] {
                save_week(&store, &today, MONDAY, climbing(climb)).unwrap();
                assert_eq!(easy(&store), sizes, "{is_smaller} {climb}");
            }
            let store = start();
            save_date(&store, &today, "flu", ill(TUE, WED)).unwrap();
            assert_eq!(easy(&store), sizes, "{is_smaller}");
            save_week(&store, &today, MONDAY, climbing(500)).unwrap();
            assert_eq!(easy(&store), sizes, "{is_smaller}");
        }
        // Neither does time off alone in a week that is nothing of this.
        let store = planned_for(280, TUE);
        save_date(&store, &today, "flu", ill(WED, WED)).unwrap();
        assert_eq!(easy(&store), (40, 55));
        // Only a higher goal does, by as much as it is higher.
        save_week(&store, &today, MONDAY, base(300)).unwrap();
        assert_eq!(easy(&store), (50, 65));
    }

    #[test]
    fn what_comes_back_from_time_off_has_its_size_from_before() {
        const SUN: Date = date(2027, 1, 3);
        // Today, the time off, and what becomes of it: other days, or None once it is deleted.
        type Case<'a> = (Date, (Date, Date), &'a [Option<(Date, Date)>]);
        let cases: [Case<'_>; 8] = [
            (WED, (WED, SAT), &[Some((WED, WED))]),
            (WED, (TUE, THU), &[Some((TUE, WED))]),
            (WED, (WED, SAT), &[None]),
            (WED, (WED, WED), &[Some((SAT, SAT)), None]),
            (WED, (TUE, SUN), &[Some((TUE, FRI)), Some((WED, WED)), None]),
            (WED, (SAT, SAT), &[Some((THU, THU)), None]),
            (THU, (TUE, SAT), &[Some((TUE, WED))]),
            (THU, (WED, SAT), &[Some((SAT, SAT)), None]),
        ];
        for (goal, is_smaller) in [(270, false), (300, false), (270, true), (300, true)] {
            for (today, (first, last), then) in cases {
                let store = planned_for(if is_smaller { 340 } else { goal }, today);
                save_week(&store, &before(), MONDAY, base(goal)).unwrap();
                let easy = || (on(&store, 4), on(&store, 6));
                let planned = easy();
                let now = edit(today);
                save_date(&store, &now, "flu", ill(first, last)).unwrap();
                for days in then {
                    adapted(&store, today);
                    match days {
                        Some((first, last)) => {
                            save_date(&store, &now, "flu", ill(*first, *last)).unwrap();
                        }
                        None => delete_date(&store, &now, "flu").unwrap(),
                    }
                }
                let case = (goal, is_smaller, today, first, last, then);
                let plan = Plan::load(store.conn()).unwrap().workouts;
                let size = |day| {
                    let mut on_day = plan.iter().filter(|w| w.draft.day == day);
                    let sizes = on_day.next().and_then(|w| w.draft.minutes);
                    sizes.into_iter().collect::<Vec<_>>()
                };
                assert_eq!((size(THU), size(SAT)), planned, "{case:?}");
            }
        }
    }

    #[test]
    fn a_week_with_its_goal_back_catches_up_again() {
        let store = planned(WED);
        let save = |goal| save_week(&store, &edit(WED), MONDAY, base(goal)).unwrap();
        let caught_up = || {
            let week = adapted(&store, WED);
            (week.is_put_back, week.added.minutes)
        };
        assert_eq!(caught_up(), (false, 40));
        for goal in [300, 280, 320] {
            save(goal);
            assert_eq!(caught_up(), (true, 0), "{goal}");
        }
        save(340);
        assert_eq!(caught_up(), (false, 40));
        // What was taken back stays so, also in another plan.
        put_back(&store, 1, WED).unwrap();
        save(300);
        save(360);
        assert_eq!(caught_up(), (true, 0));
        // One without a goal is smaller only while it is marked as easy.
        let easy = |is_lighter| WeekDraft {
            minutes: None,
            is_lighter,
            ..base(0)
        };
        let free = planned(WED);
        save_week(&free, &before(), MONDAY, easy(false)).unwrap();
        for is_lighter in [true, false] {
            save_week(&free, &edit(WED), MONDAY, easy(is_lighter)).unwrap();
            assert_eq!(adapted(&free, WED).is_put_back, is_lighter);
        }
        let file = r#"{"weeks": [{"monday": "2026-12-28", "hours": 6}]}"#;
        replace(&store, &edit(WED), &read(file.as_bytes()).unwrap()).unwrap();
        assert!(adapted(&store, WED).is_put_back);
    }

    #[test]
    fn nothing_is_caught_up_while_today_is_off() {
        let store = planned(WED);
        assert_eq!(easy_minutes_on(&store, WED), [40, 75, 105]);
        save_date(&store, &edit(WED), "flu", ill(WED, WED)).unwrap();
        let week = adapted(&store, WED);
        assert!(week.is_off && week.missed.len() == 1 && week.changes.is_empty());
        assert_eq!((on(&store, 4), on(&store, 6)), (vec![60], vec![80]));
        // Tuesday counts again once it is over, and today's hard run never did.
        upload(&store, THU);
        assert_eq!(adapted(&store, THU).added.minutes, 40);
    }

    #[test]
    fn what_time_off_took_from_today_comes_back() {
        let store = planned(TUE);
        let today = edit(THU);
        upload(&store, WED);
        adapted(&store, WED);
        adapted(&store, THU);
        let all = minutes(&store, MONDAY);
        // With the share of Tuesday it had got.
        assert_eq!(on(&store, 4), [75]);
        let id = id(&store, 2);
        let save = |id, days| save_date(&store, &today, id, days).unwrap();
        save("cough", ill(WED, FRI));
        assert!(on(&store, 4).is_empty());
        delete_date(&store, &today, "cough").unwrap();
        adapted(&store, THU);
        assert_eq!(minutes(&store, MONDAY), all);
        for later in [ill(WED, WED), ill(SAT, SAT)] {
            save("flu", ill(THU, THU));
            assert!(on(&store, 4).is_empty());
            save("flu", later);
            assert_eq!(workouts(&store, MONDAY)[2].id, id);
            assert_eq!(on(&store, 4), [75]);
        }
        // Not while another one covers it, and not beside what was entered meanwhile.
        save("flu", ill(THU, THU));
        save("cold", ill(WED, FRI));
        delete_date(&store, &today, "flu").unwrap();
        assert!(on(&store, 4).is_empty());
        let walk = crate::WorkoutDraft {
            minutes: Some(20),
            ..workout(THU, Kind::Hike)
        };
        add_workout(&store, walk);
        delete_date(&store, &today, "cold").unwrap();
        assert_eq!(on(&store, 4), [20]);
    }

    #[test]
    fn time_off_takes_strength_too_and_gives_it_back() {
        // Its day is Friday. More hours than usual, and fewer.
        for goal in [360, 270] {
            let store = planned_for(goal, FRI);
            let today = edit(FRI);
            let save = |id, days| save_date(&store, &today, id, days).unwrap();
            let end = |id| delete_date(&store, &today, id).unwrap();
            let all = minutes(&store, MONDAY);
            let strength = id(&store, 3);
            // Today and to come, all of it or only a part of the days.
            save("flu", ill(FRI, SAT));
            assert!(on(&store, 5).is_empty() && on(&store, 6).is_empty());
            save("flu", ill(SAT, SAT));
            assert_eq!(on(&store, 5), [30], "{goal}");
            end("flu");
            assert_eq!(minutes(&store, MONDAY), all, "{goal}");
            assert_eq!(id(&store, 3), strength);

            // What is done stays.
            let correct = |what| correct(&store, Uuid::now_v7(), 1, &strength, what).unwrap();
            correct(Correction::Mark);
            save("cold", ill(FRI, SAT));
            assert_eq!(on(&store, 5), [30], "{goal}");
            correct(Correction::Unmark);
            end("cold");

            // Own strength stays, and what is filled does not come back beside it. A run is no reason.
            for (id, kind, sizes) in [
                ("run", Kind::Run, &[30, 20][..]),
                ("lift", Kind::Strength, &[20]),
            ] {
                let own = crate::WorkoutDraft {
                    minutes: Some(20),
                    ..workout(FRI, kind)
                };
                let own = add_workout(&store, own);
                save(id, ill(FRI, FRI));
                assert_eq!(on(&store, 5), [20], "{goal}");
                end(id);
                assert_eq!(on(&store, 5), sizes, "{goal} {kind:?}");
                delete_workout(&store, 1, &own).unwrap();
            }
        }
    }

    fn planned_minutes(store: &Store) -> [u32; 3] {
        let plan = Plan::load(store.conn()).unwrap().workouts;
        [0, 2, 4].map(|index: usize| plan[index].draft.minutes.unwrap())
    }

    #[test]
    fn a_week_entered_by_hand_never_changes_by_itself() {
        let store = planned(WED);
        let file = r#"{"weeks": [{"monday": "2026-12-28"}], "workouts": [
            {"day": "2026-12-29", "type": "run", "minutes": 45},
            {"day": "2026-12-31", "type": "run", "minutes": 60}]}"#;
        adapted(&store, WED);
        replace(&store, &before(), &read(file.as_bytes()).unwrap()).unwrap();
        let week = adapted(&store, WED);
        assert_eq!(week.left_out, amount(45, 0));
        assert_eq!(sizes(&store), [[45, 0, 0], [60, 0, 0]]);
    }

    #[test]
    fn nothing_is_made_up_for_before_a_race_without_a_time() {
        const SUN: Date = date(2027, 1, 3);
        // What Thursday and Saturday then have, and what is left out.
        for (goal, minutes, is_skipped, easy, left) in [
            (340, None, false, [60, 80], 40),
            (260, None, false, [60, 80], 40),
            (340, Some(100), false, [75, 105], 0),
            (340, None, true, [75, 105], 0),
        ] {
            let store = planned_for(goal, WED);
            let race = DateDraft {
                minutes,
                ..date_of(DateKind::Race, SUN)
            };
            save_date(&store, &before(), "race", race).unwrap();
            assert_eq!(on(&store, 2), [40]);
            if is_skipped {
                let skip = Change::SkipWorkout("race".to_owned());
                make_change(&store, &edit(WED), FINE, skip, "it").unwrap();
            }
            let week = adapted(&store, WED);
            let shown = Plan::adapted(store.conn()).unwrap().workouts;
            let sizes = [2, 4].map(|index: usize| shown[index].draft.minutes.unwrap());
            let case = format!("{goal} {minutes:?} {is_skipped}");
            assert_eq!(sizes, easy, "{case}");
            let missing = (week.missed.len(), week.left_out.minutes);
            assert_eq!(missing, (1, left), "{case}");
        }
    }

    #[test]
    fn a_skipped_workout_is_neither_missed_nor_made_up_for() {
        let store = planned(WED);
        let tuesday = id(&store, 0);
        make_easier(&store, Uuid::now_v7(), 1, &tuesday, Relief::Rest).unwrap();
        // What was done that day is extra.
        publish(&store, &done(1, TUE, "walking", 15, 1000));
        assert_eq!(adapted(&store, WED).missed, []);
        let day = |store: &Store| week_actual(store, MONDAY, WED).unwrap().days.remove(1);
        assert_eq!(day(&store).workouts[0].outcome, Some(Outcome::Skipped));
        assert_eq!(day(&store).extra.len(), 1);
        correct(&store, Uuid::now_v7(), 1, &tuesday, Correction::Unmark).unwrap();
        assert_eq!(adapted(&store, WED).missed[0].amount.minutes, 25);
        assert_eq!(day(&store).extra.len(), 0);
    }
}
