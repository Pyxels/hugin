//! Changes that someone else proposes and the user accepts: tried out to show what they lead to,
//! made by the same functions as the user's own, and taken back.

use std::collections::HashSet;

use hugin_store::Store;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::TrainingError;
use crate::actual::{Actual, Completing, Outcome, Progress, own_without_climb};
use crate::adapt::{Condition, adapt};
use crate::edit::{delete_date, delete_workout, save_date, save_week, save_workout};
use crate::hint::{Hint, hints};
use crate::plan::{
    DateDraft, KeyDate, Plan, WeekDraft, Workout, WorkoutDraft, monday_of, sunday_of,
};
use crate::refill::{Edit, OwnChanges};
use crate::typical::{
    TypicalWeek, TypicalWeekDraft, TypicalWorkout, save_typical_week, typical_weeks,
};
use crate::undo;
use crate::wish::{Action, Item, TypicalChange, Wish, list};

/// Why a proposal is none.
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    /// It breaks a rule, in words for whoever proposed it.
    #[error("{0}")]
    Wrong(String),
    #[error(transparent)]
    Failed(TrainingError),
}

impl From<rusqlite::Error> for Refusal {
    fn from(e: rusqlite::Error) -> Self {
        Self::Failed(e.into())
    }
}

impl From<TrainingError> for Refusal {
    fn from(e: TrainingError) -> Self {
        match e {
            TrainingError::Sqlite(_) => Self::Failed(e),
            TrainingError::OutOfRange { number, .. } => Self::Wrong(format!(
                "a {number:?} is at most {} minutes or metres",
                number.max()
            )),
            e => Self::Wrong(e.to_string()),
        }
    }
}

fn wrong<T>(problem: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::Wrong(problem.into()))
}

/// A proposal that keeps every rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub preview: Preview,
    /// What it changes as it is now. The proposal fits only as long as this stays the same.
    pub basis: String,
    /// What [`take_back`] needs.
    pub undo: String,
}

/// Everything that changes, also what filling and adapting then do by themselves. Old ones are read
/// again, so a field added here or in what it holds needs a default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preview {
    pub weeks: Vec<WeekPreview>,
    /// By day. Their sizes are those the screens show.
    pub workouts: Vec<Changed<WorkoutDraft>>,
    pub dates: Vec<Changed<DateDraft>>,
    pub typical_weeks: Vec<TypicalWeekPreview>,
}

/// At least one of the two is there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Changed<T> {
    pub before: Option<T>,
    pub after: Option<T>,
    /// Whether it was proposed itself, and does not only follow from that.
    pub is_proposed: bool,
}

/// All that changes in it was proposed itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypicalWeekPreview {
    pub name: String,
    pub is_new: bool,
    /// Without ids.
    pub workouts: Vec<Changed<TypicalWorkout>>,
}

/// A week that changes, or that has other hints or workouts afterwards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekPreview {
    pub monday: Date,
    /// None if it is not in the plan.
    pub before: Option<WeekSums>,
    pub after: Option<WeekSums>,
}

/// In `draft` the typical week is named, not by its id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekSums {
    pub draft: WeekDraft,
    /// What is done and still planned on foot, as the week shows it.
    pub minutes: u32,
    /// On foot and touring.
    pub climb: u32,
    /// The longest day on foot in metres.
    pub longest: u32,
    pub hints: Vec<Hint>,
}

/// Tries out what is proposed. Nothing is changed. `last` is as for [`adapt`]. Own changes in weeks
/// that are filled again are kept.
pub fn propose(
    store: &Store,
    edit: &Edit,
    last: Condition,
    wishes: &[Wish],
) -> Result<Proposal, Refusal> {
    let _undone = store.transaction()?;
    make(store, edit, last, wishes)
}

/// Like [`propose`], and changes the plan.
pub fn accept(
    store: &Store,
    edit: &Edit,
    last: Condition,
    wishes: &[Wish],
) -> Result<Proposal, Refusal> {
    let tx = store.transaction()?;
    let proposal = make(store, edit, last, wishes)?;
    tx.commit()?;
    Ok(proposal)
}

/// Takes back what an accepted proposal changed, with its `undo`. False, and nothing is changed, if
/// any of it was changed again since, is done or in the past.
pub fn take_back(store: &Store, now: i64, today: Date, undo: &str) -> Result<bool, TrainingError> {
    let tx = store.transaction()?;
    let is_possible = undo::restore(store, now, today, undo)?;
    if is_possible {
        tx.commit()?;
    }
    Ok(is_possible)
}

/// Whether [`take_back`] would do it.
pub fn can_take_back(store: &Store, today: Date, undo: &str) -> Result<bool, TrainingError> {
    let _undone = store.transaction()?;
    undo::restore(store, 0, today, undo)
}

/// What is there to change, as the user sees it.
struct Known {
    planned: Plan,
    /// As the screens show them, in the same order.
    shown: Vec<Workout>,
    actual: Actual,
    without_climb: HashSet<String>,
    typical: Vec<TypicalWeek>,
    /// The ids of the workouts that can still change.
    open: Vec<String>,
    today: Date,
}

/// Something found by its name or day, ready to be changed. Of several, the ones that others are
/// fitted to come first.
enum Step<'a> {
    Workout {
        id: String,
        /// None deletes it.
        draft: Option<WorkoutDraft>,
        /// Whether its week comes into the plan only now.
        is_late: bool,
    },
    Typical {
        id: String,
        /// As it was, by which all its changes are meant.
        old: TypicalWeekDraft,
        changes: Vec<TypicalChange>,
    },
    Date {
        id: String,
        draft: Option<DateDraft>,
    },
    Week {
        monday: Date,
        wish: &'a Wish,
    },
}

impl Step<'_> {
    fn rank(&self) -> (u8, Date) {
        match self {
            Self::Workout { is_late, .. } => (if *is_late { 4 } else { 0 }, Date::MIN),
            Self::Typical { .. } => (1, Date::MIN),
            Self::Date { .. } => (2, Date::MIN),
            Self::Week { monday, .. } => (3, *monday),
        }
    }

    fn id(&self) -> Option<&str> {
        match self {
            Self::Workout { id, .. } | Self::Typical { id, .. } | Self::Date { id, .. } => Some(id),
            Self::Week { .. } => None,
        }
    }
}

fn make(store: &Store, edit: &Edit, last: Condition, wishes: &[Wish]) -> Result<Proposal, Refusal> {
    let edit = &Edit {
        own_changes: Some(OwnChanges::Keep),
        ..*edit
    };
    adapt(store, edit.today, last)?;
    let known = Known::load(store, edit.today)?;
    let rows = undo::Rows::load(store.conn())?;

    let mut steps = Vec::new();
    let mut basis = Vec::new();
    for wish in wishes {
        let (step, now) = known.step(wish, &mut steps, edit)?;
        steps.extend(step);
        basis.push(now);
    }
    steps.sort_by_key(Step::rank);
    let proposed: Vec<_> = steps
        .iter()
        .filter_map(Step::id)
        .map(str::to_owned)
        .collect();
    for step in steps {
        carry_out(store, edit, step)?;
    }
    adapt(store, edit.today, last)?;

    let after = Known::load(store, edit.today)?;
    let preview = known.compared(&after, &proposed);
    if preview == Preview::default() {
        return wrong("nothing would change");
    }
    Ok(Proposal {
        preview,
        basis: Value::from(basis).to_string(),
        undo: rows.undo(store.conn())?,
    })
}

fn carry_out(store: &Store, edit: &Edit, step: Step) -> Result<(), Refusal> {
    match step {
        Step::Workout {
            id,
            draft: Some(draft),
            ..
        } => save_workout(store, &id, edit.now, None, draft)?,
        Step::Workout {
            id, draft: None, ..
        } => delete_workout(store, edit.now, &id)?,
        Step::Typical { id, old, changes } => {
            let mut draft = old;
            let mut workouts: Vec<_> = draft.workouts.into_iter().map(Some).collect();
            for change in changes {
                match change.index.and_then(|index| workouts.get_mut(index)) {
                    Some(workout) => *workout = change.new,
                    None => workouts.push(change.new),
                }
            }
            draft.workouts = workouts.into_iter().flatten().collect();
            save_typical_week(store, edit, &id, draft)?;
        }
        Step::Date {
            id,
            draft: Some(draft),
        } => {
            save_date(store, edit, &id, draft)?;
        }
        Step::Date { id, draft: None } => {
            delete_date(store, edit, &id)?;
        }
        Step::Week { monday, wish } => {
            let known = Known::load(store, edit.today)?;
            let before = known.addable(monday)?;
            save_week(store, edit, monday, wish.week(before, &known.typical)?)?;
        }
    }
    Ok(())
}

impl Known {
    fn load(store: &Store, today: Date) -> Result<Self, TrainingError> {
        let conn = store.conn();
        let planned = Plan::load(conn)?;
        let shown = Plan::adapted(conn)?.workouts;
        let actual = Actual::load(conn)?;
        let completing = actual.completing(&shown);
        let is_open = |workout: &&Workout| {
            let outcome = actual.outcome(workout, &completing, today);
            workout.draft.day >= today && matches!(outcome, None | Some(Outcome::Ahead))
        };
        let open = shown.iter().filter(is_open).map(|w| w.id.clone()).collect();
        Ok(Self {
            planned,
            shown,
            typical: typical_weeks(store)?,
            open,
            without_climb: own_without_climb(conn)?,
            actual,
            today,
        })
    }

    /// What to do, and what it concerns as it is now. None if it only changes an earlier step.
    fn step<'a>(
        &self,
        wish: &'a Wish,
        steps: &mut [Step],
        edit: &Edit,
    ) -> Result<(Option<Step<'a>>, Value), Refusal> {
        wish.check_fields()?;
        let new_id = || (edit.new_id)().to_string();
        match wish.item()? {
            Item::Week => {
                let monday = wish.date()?;
                if monday != monday_of(monday) {
                    return wrong(format!("{monday} is no Monday"));
                }
                if wish.action()? == Action::Delete {
                    return wrong("a week cannot be deleted, only its workouts");
                }
                let mut weeks = self.planned.weeks.iter();
                let before = weeks.find(|(m, _)| *m == monday).map(|(_, week)| week);
                let basis = json!([monday, before]);
                Ok((Some(Step::Week { monday, wish }), basis))
            }
            Item::Workout => self.workout_step(wish, steps, new_id()),
            Item::KeyDate => {
                let (step, basis) = self.date_step(wish, new_id())?;
                if steps.iter().any(|other| other.id() == step.id()) {
                    return wrong(format!("the key date \"{}\" is changed twice", wish.name()));
                }
                Ok((Some(step), basis))
            }
            Item::TypicalWorkout => {
                let mut typical = self.typical.iter();
                let old = typical.find(|week| wish.names(&week.draft.name));
                let basis = json!([wish.name(), old.map(|week| (&week.id, &week.draft))]);
                // All that is said about one typical week is one change of it.
                for step in steps {
                    if let Step::Typical { old, changes, .. } = step
                        && wish.names(&old.name)
                    {
                        let change = wish.typical(old)?;
                        let is_twice = |other: &TypicalChange| other.index == change.index;
                        if change.index.is_some() && changes.iter().any(is_twice) {
                            return wrong(format!(
                                "a workout of {} in \"{}\" is changed twice",
                                wish.day.trim(),
                                old.name
                            ));
                        }
                        changes.push(change);
                        return Ok((None, basis));
                    }
                }
                let (id, old) = match old {
                    Some(week) => (week.id.clone(), week.draft.clone()),
                    None => {
                        let name = wish.name().to_owned();
                        let workouts = Vec::new();
                        (new_id(), TypicalWeekDraft { name, workouts })
                    }
                };
                let changes = vec![wish.typical(&old)?];
                Ok((Some(Step::Typical { id, old, changes }), basis))
            }
        }
    }

    fn workout_step<'a>(
        &self,
        wish: &Wish,
        steps: &[Step],
        new_id: String,
    ) -> Result<(Option<Step<'a>>, Value), Refusal> {
        let day = wish.date()?;
        self.check_ahead(day)?;
        let on_day: Vec<_> = self.shown.iter().filter(|w| w.draft.day == day).collect();
        let planned = |id: &str| {
            let mut planned = self.planned.workouts.iter();
            planned.find(|w| w.id == id).map(|w| (&w.id, &w.draft))
        };
        if wish.action()? == Action::Add {
            let draft = wish.workout(None, day)?;
            self.check_ahead(draft.day)?;
            // Another workout there could be the same one, entered meanwhile.
            let basis: Vec<_> = on_day.iter().map(|w| planned(&w.id)).collect();
            let step = self.workout(new_id, Some(draft));
            return Ok((Some(step), json!([day, basis])));
        }
        let workout = match on_day.as_slice() {
            [] => return wrong(format!("nothing is planned on {day}")),
            [only] => only,
            several => {
                let index = usize::try_from(wish.number).unwrap_or_default();
                let named = index.checked_sub(1).and_then(|index| several.get(index));
                match named {
                    Some(workout) => workout,
                    None => {
                        let all = list(several.iter().map(|w| w.draft.words()));
                        return wrong(format!("on {day} are, from number 1 on: {all}"));
                    }
                }
            }
        };
        if !self.open.contains(&workout.id) {
            return wrong(format!("the workout of {day} is done or skipped already"));
        }
        if steps.iter().any(|step| step.id() == Some(&*workout.id)) {
            return wrong(format!("a workout of {day} is changed twice"));
        }
        let draft = match wish.action()? {
            Action::Delete => None,
            _ => {
                let draft = wish.workout(Some(&workout.draft), day)?;
                self.check_ahead(draft.day)?;
                Some(draft)
            }
        };
        let id = workout.id.clone();
        let basis = json!(planned(&id));
        Ok((Some(self.workout(id, draft)), basis))
    }

    fn workout<'a>(&self, id: String, draft: Option<WorkoutDraft>) -> Step<'a> {
        let has_week = |day| {
            let mut weeks = self.planned.weeks.iter();
            weeks.any(|(monday, _)| *monday == monday_of(day))
        };
        Step::Workout {
            is_late: draft.as_ref().is_some_and(|draft| !has_week(draft.day)),
            id,
            draft,
        }
    }

    fn date_step<'a>(&self, wish: &Wish, new_id: String) -> Result<(Step<'a>, Value), Refusal> {
        let dates = self.planned.dates.iter();
        let ahead: Vec<_> = dates.filter(|d| d.draft.last_day >= self.today).collect();
        let same: Vec<_> = ahead
            .iter()
            .filter(|date| wish.names(&date.draft.name))
            .collect();
        let day = wish.date();
        if wish.action()? == Action::Add {
            let day = day?;
            let draft = wish.key_date(None, day)?;
            self.check_ahead(draft.first_day)?;
            let step = Step::Date {
                id: new_id,
                draft: Some(draft),
            };
            return Ok((
                step,
                json!([day, same.iter().map(|d| &d.id).collect::<Vec<_>>()]),
            ));
        }
        let of_day = |date: &&&&KeyDate| Some(date.draft.first_day) == day.as_ref().ok().copied();
        let found = match same.as_slice() {
            [only] => Some(only),
            several => several.iter().find(of_day),
        };
        let Some(date) = found else {
            let all = ahead.iter().map(|date| date.draft.name.clone());
            return wrong(format!(
                "there is no key date \"{}\" ahead, only: {}",
                wish.name(),
                list(all)
            ));
        };
        self.check_ahead(date.draft.first_day)?;
        let draft = match wish.action()? {
            Action::Delete => None,
            _ => {
                let draft = wish.key_date(Some(&date.draft), date.draft.first_day)?;
                self.check_ahead(draft.first_day)?;
                Some(draft)
            }
        };
        let id = date.id.clone();
        Ok((Step::Date { id, draft }, json!([&date.id, &date.draft])))
    }

    fn check_ahead(&self, day: Date) -> Result<(), Refusal> {
        if day < self.today {
            return wrong(format!("{day} is over, only today and later can change"));
        }
        Ok(())
    }

    /// The week as it is, or an empty one that can come into the plan, as the user can add one: in a
    /// gap, right after the last one, or for a plan that is empty or over this week or the next.
    fn addable(&self, monday: Date) -> Result<WeekDraft, Refusal> {
        let this_week = monday_of(self.today);
        if monday < this_week {
            return wrong(format!("the week from {monday} is over"));
        }
        let weeks = &self.planned.weeks;
        if let Some((_, week)) = weeks.iter().find(|(m, _)| *m == monday) {
            return Ok(week.clone());
        }
        let after = |sunday: Date| sunday.tomorrow().unwrap_or(sunday);
        let first = weeks.first().map(|(first, _)| *first);
        let last = weeks.last().map(|(last, _)| *last);
        let next = last.map_or(this_week, |last| after(sunday_of(last)));
        let is_gap = first < Some(monday) && Some(monday) < last;
        let is_next = monday == next;
        let is_start = next <= this_week && monday <= after(sunday_of(this_week));
        if is_gap || is_next || is_start {
            return Ok(WeekDraft::default());
        }
        wrong(format!(
            "the week from {monday} is not in the plan, and only the one from {} can be added to it",
            next.max(this_week)
        ))
    }

    fn compared(&self, after: &Self, proposed: &[String]) -> Preview {
        let drafts = |known: &Self| -> Vec<_> {
            let workouts = known.shown.iter();
            workouts.map(|w| (w.id.clone(), w.draft.clone())).collect()
        };
        let mut workouts = changed(drafts(self), drafts(after), proposed);
        workouts.sort_by_key(|w| w.before.as_ref().or(w.after.as_ref()).map(|w| w.day));
        let dates = |known: &Self| -> Vec<_> {
            let dates = known.planned.dates.iter();
            dates.map(|d| (d.id.clone(), d.draft.clone())).collect()
        };
        Preview {
            weeks: self.weeks_compared(after, &workouts),
            workouts,
            dates: changed(dates(self), dates(after), proposed),
            typical_weeks: self.typical_compared(after),
        }
    }

    fn typical_compared(&self, after: &Self) -> Vec<TypicalWeekPreview> {
        let drafts = |week: &TypicalWeek| -> Vec<_> {
            let workouts = week.draft.workouts.iter().map(|workout| {
                let id = workout.id.clone().unwrap_or_default();
                (
                    id,
                    TypicalWorkout {
                        id: None,
                        ..workout.clone()
                    },
                )
            });
            workouts.collect()
        };
        let weeks = after.typical.iter().map(|week| {
            let old = self.typical.iter().find(|old| old.id == week.id);
            let workouts = changed(old.map(drafts).unwrap_or_default(), drafts(week), &[]);
            TypicalWeekPreview {
                name: week.draft.name.clone(),
                is_new: old.is_none(),
                workouts: workouts
                    .into_iter()
                    .map(|workout| Changed {
                        is_proposed: true,
                        ..workout
                    })
                    .collect(),
            }
        });
        weeks
            .filter(|week| week.is_new || !week.workouts.is_empty())
            .collect()
    }

    fn weeks_compared(&self, after: &Self, workouts: &[Changed<WorkoutDraft>]) -> Vec<WeekPreview> {
        let mondays = |known: &Self| -> Vec<Date> {
            let weeks = known.planned.weeks.iter().map(|(monday, _)| *monday);
            weeks.filter(|m| sunday_of(*m) >= known.today).collect()
        };
        let mut all = mondays(self);
        all.extend(mondays(after));
        all.sort_unstable();
        all.dedup();
        let has_workout = |monday: Date| {
            let drafts = workouts
                .iter()
                .flat_map(|w| w.before.iter().chain(&w.after));
            drafts.into_iter().any(|w| monday_of(w.day) == monday)
        };
        let [completing, completing_after] =
            [self, after].map(|known| known.actual.completing(&known.shown));
        let weeks = all.into_iter().map(|monday| WeekPreview {
            monday,
            before: self.week(monday, &completing),
            after: after.week(monday, &completing_after),
        });
        weeks
            .filter(|week| week.before != week.after || has_workout(week.monday))
            .collect()
    }

    fn week(&self, monday: Date, completing: &Completing<'_>) -> Option<WeekSums> {
        let mut weeks = self.planned.weeks.iter();
        let (_, week) = weeks.find(|(m, _)| *m == monday)?;
        let mut draft = week.clone();
        let typical = self
            .typical
            .iter()
            .find(|typical| Some(&typical.id) == week.typical_week.as_ref());
        draft.typical_week = typical.map(|typical| typical.draft.name.clone());
        let totals = self.actual.totals(
            monday,
            week,
            &self.shown,
            completing,
            self.today,
            &self.without_climb,
        );
        let longest = totals.longest;
        let sum = |progress: Progress| progress.done.unwrap_or(0) + progress.planned;
        Some(WeekSums {
            draft,
            minutes: sum(totals.minutes),
            climb: sum(totals.climb),
            longest: longest.done.unwrap_or(0).max(longest.planned),
            hints: hints(&self.planned, monday),
        })
    }
}

/// Those that differ, the old ones in their order and then the new.
fn changed<T: PartialEq>(
    before: Vec<(String, T)>,
    mut after: Vec<(String, T)>,
    proposed: &[String],
) -> Vec<Changed<T>> {
    let mut all = Vec::new();
    for (id, before) in before {
        let index = after.iter().position(|(other, _)| *other == id);
        let after = index.map(|index| after.remove(index).1);
        if after.as_ref() != Some(&before) {
            all.push(Changed {
                before: Some(before),
                after,
                is_proposed: proposed.contains(&id),
            });
        }
    }
    all.extend(after.into_iter().map(|(id, after)| Changed {
        before: None,
        after: Some(after),
        is_proposed: proposed.contains(&id),
    }));
    all
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Weekday, date};

    use super::*;
    use crate::fixture::{
        add_build_week, add_date, add_weeks, add_workout, build, done, edit, minutes, publish,
        store, workout, workouts,
    };
    use crate::{Correction, DateKind, Kind, Relief, correct, make_easier, week_actual};
    use uuid::Uuid;

    const MONDAY: Date = date(2026, 12, 28);
    const NEXT: Date = date(2027, 1, 4);

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(jiff::Span::new().days(offset))
    }

    fn wish(item: &str, action: &str, day: &str, name: &str, values: &[(&str, &str)]) -> Wish {
        let values = values.iter();
        Wish {
            item: item.to_owned(),
            action: action.to_owned(),
            day: day.to_owned(),
            name: name.to_owned(),
            number: 1,
            values: values
                .map(|(field, value)| ((*field).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    /// On the Sunday before the week.
    fn tried(store: &Store, wishes: &[Wish]) -> Result<Proposal, String> {
        let proposal = propose(store, &edit(day(-1)), Condition::default(), wishes);
        proposal.map_err(|refusal| refusal.to_string())
    }

    fn accepted(store: &Store, wishes: &[Wish]) -> Proposal {
        accept(store, &edit(day(-1)), Condition::default(), wishes).unwrap()
    }

    /// A week of 6 h, filled: Tuesday 55 easy minutes, Wednesday a hard hour, Thursday strength,
    /// Friday 80 easy minutes, Saturday the bike, Sunday the long run. The next one is empty.
    fn filled() -> Store {
        let store = store();
        add_weeks(&store, &[MONDAY, NEXT]);
        add_build_week(&store);
        save_week(&store, &edit(day(-1)), MONDAY, build(300)).unwrap();
        store
    }

    /// Everything of the plan but the times of change.
    fn all(store: &Store) -> String {
        let plan = Plan::adapted(store.conn()).unwrap();
        let typical = typical_weeks(store).unwrap();
        format!(
            "{:?} {:?} {:?} {typical:?}",
            plan.weeks, plan.workouts, plan.dates
        )
    }

    #[test]
    fn each_kind_of_change_is_shown_made_and_taken_back() {
        let store = filled();
        add_workout(&store, workout(NEXT, Kind::Strength));
        add_date(&store, "Town Run", DateKind::Race, day(13), day(13));
        let monday = MONDAY.to_string();
        for (wishes, expected) in [
            (
                vec![wish(
                    "week",
                    "change",
                    &monday,
                    "",
                    &[("minutes", "240"), ("phase", "Rest")],
                )],
                "the week",
            ),
            (
                vec![wish(
                    "workout",
                    "change",
                    "2027-01-04",
                    "",
                    &[("minutes", "50")],
                )],
                "one size",
            ),
            (
                vec![
                    wish(
                        "workout",
                        "change",
                        "2026-12-29",
                        "",
                        &[("day", "2026-12-30")],
                    ),
                    wish(
                        "workout",
                        "change",
                        "2026-12-30",
                        "",
                        &[("day", "2026-12-29")],
                    ),
                ],
                "two that change places",
            ),
            (
                vec![wish(
                    "workout",
                    "add",
                    "2027-01-05",
                    "",
                    &[("kind", "bike"), ("km", "30.5")],
                )],
                "a new one",
            ),
            (
                vec![wish("workout", "delete", "2026-12-30", "", &[])],
                "one less",
            ),
            (
                vec![wish(
                    "key_date",
                    "change",
                    "",
                    "town run",
                    &[("day", "2027-01-03")],
                )],
                "a race in the filled week",
            ),
            (
                vec![wish(
                    "key_date",
                    "add",
                    "2026-12-29",
                    "Trip",
                    &[("kind", "no_running"), ("last_day", "2027-01-01")],
                )],
                "days without running",
            ),
            (
                vec![wish("key_date", "delete", "", "Town Run", &[])],
                "no race",
            ),
            (
                vec![
                    wish(
                        "typical_workout",
                        "change",
                        "tuesday",
                        "build",
                        &[("minutes", "30"), ("km", "4")],
                    ),
                    wish(
                        "typical_workout",
                        "add",
                        "Monday",
                        "Build",
                        &[("kind", "rest")],
                    ),
                    wish("typical_workout", "delete", "Saturday", "Build", &[]),
                ],
                "a typical week",
            ),
            (
                vec![
                    wish(
                        "workout",
                        "add",
                        "2027-01-13",
                        "",
                        &[("kind", "run"), ("hard", "true")],
                    ),
                    wish(
                        "week",
                        "add",
                        "2027-01-11",
                        "",
                        &[("minutes", "200"), ("typical_week", "Easy")],
                    ),
                    wish(
                        "typical_workout",
                        "add",
                        "Tuesday",
                        "Easy",
                        &[("kind", "run"), ("minutes", "60")],
                    ),
                ],
                "a new week with its typical week",
            ),
        ] {
            let before = all(&store);
            let tried = tried(&store, &wishes).unwrap();
            assert_eq!(all(&store), before, "trying {expected}");
            let proposal = accepted(&store, &wishes);
            assert_eq!(proposal.preview, tried.preview, "{expected}");
            assert_eq!(proposal.basis, tried.basis, "{expected}");
            assert_ne!(all(&store), before, "accepting {expected}");
            // As it is stored.
            let json = serde_json::to_string(&proposal.preview).unwrap();
            assert_eq!(
                serde_json::from_str::<Preview>(&json).unwrap(),
                proposal.preview
            );
            assert!(can_take_back(&store, day(-1), &proposal.undo).unwrap());
            assert!(take_back(&store, 2, day(-1), &proposal.undo).unwrap());
            assert_eq!(all(&store), before, "taking back {expected}");
        }
    }

    #[test]
    fn a_preview_pairs_the_workouts_of_a_typical_week() {
        let store = filled();
        let wishes = [
            wish(
                "typical_workout",
                "change",
                "Tuesday",
                "Build",
                &[("weekday", "Monday")],
            ),
            wish("typical_workout", "delete", "Saturday", "Build", &[]),
        ];
        let preview = tried(&store, &wishes).unwrap().preview;
        let [week] = preview.typical_weeks.as_slice() else {
            panic!("{:?}", preview.typical_weeks);
        };
        let days = week.workouts.iter().map(|workout| {
            let day = |workout: &Option<TypicalWorkout>| workout.as_ref().map(|w| w.weekday);
            (day(&workout.before), day(&workout.after))
        });
        assert_eq!(
            (week.name.as_str(), week.is_new, days.collect::<Vec<_>>()),
            (
                "Build",
                false,
                vec![
                    (Some(Weekday::Tuesday), Some(Weekday::Monday)),
                    (Some(Weekday::Saturday), None),
                ]
            )
        );
    }

    #[test]
    fn the_changes_of_a_typical_week_are_meant_for_it_as_it_was() {
        let store = filled();
        let days = |wishes: &[Wish]| {
            let _undone = store.transaction().unwrap();
            accepted(&store, wishes);
            let week = typical_weeks(&store).unwrap().remove(0);
            let workouts = week.draft.workouts.into_iter();
            let kinds = workouts.map(|w| (w.weekday, w.kind, w.minutes));
            kinds.collect::<Vec<_>>()
        };
        let to = |from: &str, to: &str| {
            wish(
                "typical_workout",
                "change",
                from,
                "Build",
                &[("weekday", to)],
            )
        };
        let there = [to("Tuesday", "Thursday"), to("Thursday", "Tuesday")];
        let back = [to("Thursday", "Tuesday"), to("Tuesday", "Thursday")];
        let swapped = days(&there);
        assert!(swapped.contains(&(Weekday::Tuesday, Kind::Strength, Some(30))));
        assert!(swapped.contains(&(Weekday::Thursday, Kind::Run, Some(40))));
        assert_eq!(days(&back), swapped);

        // The second of a day stays the second when the first one goes.
        let bike = [("kind", "bike"), ("minutes", "20")];
        let two = wish("typical_workout", "add", "Thursday", "Build", &bike);
        accepted(&store, &[two]);
        let gone = wish("typical_workout", "delete", "Thursday", "Build", &[]);
        let longer = Wish {
            number: 2,
            ..wish(
                "typical_workout",
                "change",
                "Thursday",
                "Build",
                &[("minutes", "25")],
            )
        };
        let left = days(&[gone.clone(), longer]);
        let left: Vec<_> = left.iter().filter(|w| w.0 == Weekday::Thursday).collect();
        assert_eq!(left, [&(Weekday::Thursday, Kind::Bike, Some(25))]);
        let error = tried(&store, &[to("Thursday", "Friday"), gone]).unwrap_err();
        assert!(error.contains("changed twice"), "{error}");
    }

    #[test]
    fn a_key_date_is_changed_only_once() {
        let store = filled();
        add_date(&store, "Town Run", DateKind::Race, day(6), day(6));
        let change = |field, value| wish("key_date", "change", "", "Town Run", &[(field, value)]);
        let error = tried(
            &store,
            &[change("note", "Start at 9:00"), change("kind", "note")],
        );
        assert!(error.unwrap_err().contains("changed twice"));
    }

    #[test]
    fn a_choice_for_the_new_day_goes_when_a_move_is_taken_back() {
        for relief in [Relief::Rest, Relief::Easy] {
            let store = filled();
            let today = day(1);
            let hard = workouts(&store, MONDAY)
                .into_iter()
                .find(|w| w.draft.is_hard)
                .unwrap();
            let to_today = wish(
                "workout",
                "change",
                &hard.draft.day.to_string(),
                "",
                &[("day", &today.to_string())],
            );
            let at = edit(today);
            let proposal = accept(&store, &at, Condition::default(), &[to_today]).unwrap();
            make_easier(&store, Uuid::now_v7(), 2, &hard.id, Some(relief)).unwrap();
            assert!(take_back(&store, 3, today, &proposal.undo).unwrap());
            let actual = Actual::load(store.conn()).unwrap();
            let shown = Plan::adapted(store.conn()).unwrap().workouts;
            let shown = shown.into_iter().find(|w| w.id == hard.id).unwrap();
            assert_eq!(shown.draft, hard.draft);
            let completing = actual.completing(std::slice::from_ref(&shown));
            assert_eq!(
                actual.outcome(&shown, &completing, today),
                Some(Outcome::Ahead)
            );
        }
    }

    #[test]
    fn a_preview_has_what_follows_too() {
        let store = filled();
        let shorter = wish(
            "week",
            "change",
            &MONDAY.to_string(),
            "",
            &[("minutes", "240")],
        );
        let preview = tried(&store, std::slice::from_ref(&shorter))
            .unwrap()
            .preview;
        let [week] = preview.weeks.as_slice() else {
            panic!("{:?}", preview.weeks);
        };
        let sums = |sums: &Option<WeekSums>| {
            let sums = sums.as_ref().unwrap();
            (
                sums.draft.minutes,
                sums.minutes,
                sums.draft.typical_week.clone(),
            )
        };
        let typical = Some("Build".to_owned());
        assert_eq!(sums(&week.before), (Some(300), 300, typical.clone()));
        assert_eq!(sums(&week.after), (Some(240), 240, typical));
        assert!(!preview.workouts.is_empty());
        assert!(
            preview
                .workouts
                .iter()
                .all(|w| !w.is_proposed && w.before.is_some())
        );

        // What the user changed stays, and the others are fitted to it.
        let mut own = workouts(&store, MONDAY)[0].draft.clone();
        own.minutes = Some(20);
        let id = workouts(&store, MONDAY)[0].id.clone();
        save_workout(&store, &id, 1, None, own).unwrap();
        accepted(&store, &[shorter]);
        let sizes = minutes(&store, MONDAY);
        assert_eq!(sizes[0], (2, 20));
        let on_foot: u32 = [0, 1, 3, 5].map(|index| sizes[index].1).iter().sum();
        assert_eq!(on_foot, 240);
    }

    #[test]
    fn a_preview_adds_a_week_up_like_its_screen() {
        let store = filled();
        let first = workouts(&store, MONDAY).remove(0);
        assert_eq!(first.draft.day, day(1));
        correct(&store, Uuid::now_v7(), 1, &first.id, Correction::Mark).unwrap();
        // The second is missed, so what it had is missing in the week.
        let today = day(4);
        let note = wish(
            "week",
            "change",
            &MONDAY.to_string(),
            "",
            &[("note", "Hot")],
        );
        let proposal = propose(&store, &edit(today), Condition::default(), &[note]).unwrap();
        let sums = proposal.preview.weeks[0].after.clone().unwrap();
        let shown = week_actual(&store, MONDAY, today).unwrap().totals.unwrap();
        let minutes = shown.minutes;
        assert!(minutes.done > Some(0) && minutes.planned > 0 && sums.minutes < 300);
        assert_eq!(sums.minutes, minutes.done.unwrap() + minutes.planned);
        let longest = shown.longest;
        assert_eq!(sums.longest, longest.planned.max(longest.done.unwrap_or(0)));
    }

    #[test]
    fn what_breaks_a_rule_changes_nothing() {
        let store = filled();
        add_workout(&store, workout(day(1), Kind::Strength));
        add_date(&store, "Town Run", DateKind::Race, day(-2), day(-2));
        let change = |item, day, values| wish(item, "change", day, "", values);
        let before = all(&store);
        for (wrong, problem) in [
            (
                change("week", "2026-12-14", &[("minutes", "60")]),
                "is over",
            ),
            (
                change("week", "2026-12-29", &[("minutes", "60")]),
                "no Monday",
            ),
            (
                change("week", "2027-01-18", &[("minutes", "60")]),
                "2027-01-11",
            ),
            (
                change("week", "2026-12-28", &[("minutes", "6001")]),
                "at most 6000",
            ),
            (
                change("week", "2026-12-28", &[("minutes", "300")]),
                "nothing would change",
            ),
            (
                change("week", "2026-12-28", &[("typical_week", "Fast")]),
                "only: Build",
            ),
            (change("week", "2026-12-28", &[("km", "5")]), "no field km"),
            (change("week", "2026-12-28", &[]), "changes nothing"),
            (
                wish("week", "delete", "2026-12-28", "", &[]),
                "cannot be deleted",
            ),
            (
                change("workout", "2026-12-26", &[("minutes", "5")]),
                "is over",
            ),
            (
                change("workout", "2026-12-28", &[("minutes", "5")]),
                "nothing is planned",
            ),
            (
                change("workout", "2026-12-30", &[("minutes", "5")]),
                "km too",
            ),
            (
                change("workout", "2026-12-30", &[("day", "2026-12-26")]),
                "is over",
            ),
            (
                change("workout", "2026-12-30", &[("day", "2027-03-01")]),
                "no week",
            ),
            (
                change("workout", "2026-12-30", &[("climb", "-1")]),
                "no number",
            ),
            (
                change("workout", "2026-12-30", &[("climb", "NaN")]),
                "no number",
            ),
            (change("workout", "2026-12-30", &[("kind", "swim")]), "swim"),
            (change("workout", "tomorrow", &[("kind", "run")]), "no day"),
            (
                wish("workout", "add", "2026-12-30", "", &[("minutes", "9")]),
                "needs a kind",
            ),
            (
                wish("key_date", "delete", "", "Town Run", &[]),
                "only: none",
            ),
            (
                wish("key_date", "add", "2027-01-02", "", &[("kind", "race")]),
                "needs a name",
            ),
            (
                wish(
                    "key_date",
                    "add",
                    "2027-01-02",
                    "X",
                    &[("kind", "race"), ("last_day", "2027-01-01")],
                ),
                "before the first",
            ),
            (
                wish(
                    "typical_workout",
                    "add",
                    "Friday",
                    "Build",
                    &[("kind", "race")],
                ),
                "no race",
            ),
            (
                wish("typical_workout", "delete", "Monday", "Build", &[]),
                "nothing on Monday",
            ),
            (wish("habit", "add", "", "Read", &[]), "habit"),
        ] {
            let refused = tried(&store, &[wrong]).unwrap_err();
            assert!(
                refused.contains(problem),
                "{refused}\nis not about: {problem}"
            );
        }
        // Tuesday has a run and strength.
        let mut second = change("workout", "2026-12-29", &[("minutes", "15")]);
        second.number = 3;
        assert!(
            tried(&store, &[second.clone()])
                .unwrap_err()
                .contains("; strength")
        );
        second.number = 2;
        assert!(tried(&store, &[second.clone()]).is_ok());
        let twice = tried(&store, &[second.clone(), second]).unwrap_err();
        assert!(twice.contains("twice"), "{twice}");
        assert_eq!(all(&store), before);
    }

    #[test]
    fn what_is_done_is_never_changed() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        add_workout(&store, workout(MONDAY, Kind::Run));
        let shorter = wish(
            "workout",
            "change",
            &MONDAY.to_string(),
            "",
            &[("minutes", "30")],
        );
        let try_on = |today| {
            propose(
                &store,
                &edit(today),
                Condition::default(),
                std::slice::from_ref(&shorter),
            )
        };
        assert!(try_on(MONDAY).is_ok());
        let undo = accepted(&store, std::slice::from_ref(&shorter)).undo;
        assert!(can_take_back(&store, MONDAY, &undo).unwrap());
        // On the next day, and once it is done.
        assert!(!can_take_back(&store, day(1), &undo).unwrap());
        publish(&store, &done(1, MONDAY, "running", 30, 5000));
        assert!(!take_back(&store, 2, MONDAY, &undo).unwrap());
        let refused = try_on(MONDAY).unwrap_err().to_string();
        assert!(refused.contains("is done"), "{refused}");
    }

    #[test]
    fn what_was_changed_again_is_not_taken_back() {
        let store = filled();
        let shorter = wish(
            "week",
            "change",
            &MONDAY.to_string(),
            "",
            &[("minutes", "240")],
        );
        let proposal = accepted(&store, std::slice::from_ref(&shorter));
        let basis = |store: &Store| {
            tried(
                store,
                &[wish(
                    "week",
                    "change",
                    &MONDAY.to_string(),
                    "",
                    &[("minutes", "200")],
                )],
            )
            .unwrap()
            .basis
        };
        assert_ne!(proposal.basis, basis(&store));

        // Another week does not matter, one of the refitted workouts does.
        let other = add_workout(&store, workout(NEXT, Kind::Run));
        delete_workout(&store, 1, &other).unwrap();
        assert!(can_take_back(&store, day(-1), &proposal.undo).unwrap());
        let friday = workouts(&store, MONDAY).remove(3);
        assert_eq!(friday.draft.day.weekday(), Weekday::Friday);
        let longer = WorkoutDraft {
            minutes: Some(200),
            ..friday.draft
        };
        save_workout(&store, &friday.id, 1, None, longer).unwrap();
        let before = all(&store);
        assert!(!take_back(&store, 2, day(-1), &proposal.undo).unwrap());
        assert_eq!(all(&store), before);

        // A new week with a workout of the user stays.
        let week = accepted(
            &store,
            &[wish("week", "add", "2027-01-11", "", &[("minutes", "60")])],
        );
        add_workout(&store, workout(date(2027, 1, 12), Kind::Run));
        assert!(!take_back(&store, 2, day(-1), &week.undo).unwrap());
        assert!(!take_back(&store, 2, day(-1), "{}").unwrap());
    }
}
