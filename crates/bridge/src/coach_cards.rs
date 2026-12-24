//! The changes the coach proposes: `coach` keeps the cards, `training` and `nutrition` say what a
//! change leads to and make it.

use hugin_checkins as checkins;
use hugin_coach::{self as coach, Change, Checked, Fit, Verdict};
use hugin_nutrition::aim::{self, Aim, Aimed};
use hugin_nutrition::plan::TargetError;
use hugin_store::{Store, StoreError};
use hugin_training::{self as training, Refusal, Wish};
use jiff::civil::{Date, DateTime};
use uuid::Uuid;

use crate::plan::{
    PlanDateDraft, PlanHint, PlanTypicalWorkout, PlanWeekDraft, PlanWorkoutDraft, edit,
};
use crate::plan_adapting::{follow, of_body};
use crate::target::{TargetGoal, TargetLimit, goal};
use crate::{BridgeError, Hugin, now};

/// Changes that belong together, for the user to accept or decline.
#[derive(uniffi::Record)]
pub struct CoachCard {
    pub id: String,
    /// One sentence of Claude's.
    pub reason: String,
    pub change: CoachChange,
    pub state: CoachCardState,
    /// Stands for all that the card shows. `accept_coach_card` wants it back.
    pub seen: String,
}

#[derive(Debug, uniffi::Enum)]
pub enum CoachCardState {
    /// It shows what would change now.
    Open,
    /// What it changes was changed since, is over or done. This and the decided ones show what they
    /// did when they still fitted.
    Outdated,
    Accepted {
        /// Not once any of it was changed again, is over or done.
        can_be_taken_back: bool,
    },
    Declined,
    TakenBack,
}

#[derive(uniffi::Enum)]
pub enum CoachChange {
    /// Also with what follows from the change itself, such as the workouts of a week that is filled
    /// anew.
    Plan {
        /// Those that change themselves or in their workouts or hints.
        weeks: Vec<CoachWeekChange>,
        /// By day.
        workouts: Vec<CoachWorkoutChange>,
        dates: Vec<CoachDateChange>,
        typical_weeks: Vec<CoachTypicalWeekChange>,
    },
    Goal {
        /// None without a goal so far.
        before: Option<CoachGoal>,
        after: CoachGoal,
        /// Why `after` has other kcal than the goal asks for.
        limit: Option<TargetLimit>,
    },
    /// Decided in another version of Hugin, which showed it in a way this one does not know.
    Unreadable,
}

/// Here and below None before is something new, and None afterwards something deleted.
#[derive(uniffi::Record)]
pub struct CoachWeekChange {
    pub monday: Date,
    pub before: Option<CoachWeek>,
    pub after: Option<CoachWeek>,
}

#[derive(uniffi::Record)]
pub struct CoachWeek {
    /// Its targets and marks. `typical_week` is a name here, not an id.
    pub draft: PlanWeekDraft,
    /// What its workouts add up to on foot.
    pub minutes: u32,
    pub climb: u32,
    /// Its longest day in metres.
    pub longest: u32,
    pub hints: Vec<PlanHint>,
}

#[derive(uniffi::Record)]
pub struct CoachWorkoutChange {
    pub before: Option<PlanWorkoutDraft>,
    pub after: Option<PlanWorkoutDraft>,
    /// Whether the coach proposes it, and it does not only follow from the rest.
    pub is_proposed: bool,
}

#[derive(uniffi::Record)]
pub struct CoachDateChange {
    pub before: Option<PlanDateDraft>,
    pub after: Option<PlanDateDraft>,
}

#[derive(uniffi::Record)]
pub struct CoachTypicalWeekChange {
    pub name: String,
    pub is_new: bool,
    /// Those that change, without ids.
    pub workouts: Vec<CoachTypicalWorkoutChange>,
}

#[derive(uniffi::Record)]
pub struct CoachTypicalWorkoutChange {
    pub before: Option<PlanTypicalWorkout>,
    pub after: Option<PlanTypicalWorkout>,
}

#[derive(uniffi::Record)]
pub struct CoachGoal {
    pub goal: TargetGoal,
    /// 0 to hold.
    pub weekly_percent: f64,
    /// The mean of the week.
    pub kcal: u32,
    /// Below 0 for a loss.
    pub weekly_kg: f64,
}

#[uniffi::export]
impl Hugin {
    /// Makes the changes of an open card. `seen` is that of the card the user looked at: if it would
    /// do anything else by now, nothing is changed and the error is `CoachCardChanged`, or
    /// `CoachCardOutdated` if it no longer fits at all. Does nothing once the card is decided.
    pub fn accept_coach_card(
        &self,
        id: String,
        seen: String,
        now: DateTime,
    ) -> Result<(), BridgeError> {
        let today = now.date();
        let store = self.adapted(today)?;
        let tx = store.transaction().map_err(StoreError::from)?;
        let Some(card) = open_card(&store, &id)? else {
            return Ok(());
        };
        let made = make(&store, today, &card.changes)?.ok();
        match card.fit(made.as_ref().map(|(checked, _)| checked), &seen) {
            Fit::Yes => {}
            Fit::Changed => return Err(BridgeError::CoachCardChanged),
            Fit::Outdated => return Err(BridgeError::CoachCardOutdated),
        }
        let undo = made.map(|(_, undo)| undo).unwrap_or_default();
        coach::accept_card(&store, crate::now(), &id, &seen, &undo)?;
        tx.commit().map_err(StoreError::from)?;
        follow(&store, today)
    }

    pub fn decline_coach_card(&self, id: String) -> Result<(), BridgeError> {
        Ok(coach::decline_card(&self.store(), now(), &id)?)
    }

    /// Takes the changes of an accepted card back. If that is no longer possible, the error is
    /// `CoachCardOutdated`.
    pub fn take_back_coach_card(&self, id: String, now: DateTime) -> Result<(), BridgeError> {
        let today = now.date();
        let store = self.adapted(today)?;
        let tx = store.transaction().map_err(StoreError::from)?;
        let Some(card) = coach::card(&store, &id)? else {
            return Err(BridgeError::CoachConversationDeleted);
        };
        let Verdict::Accepted { undo } = &card.verdict else {
            return Ok(());
        };
        let at = crate::now();
        let is_done = if is_goal(&card.changes) {
            aim::take_back(&store, Uuid::now_v7(), at, today, undo)?
        } else {
            training::take_back(&store, at, today, undo)?
        };
        if !is_done {
            return Err(BridgeError::CoachCardOutdated);
        }
        coach::take_back_card(&store, at, &id)?;
        tx.commit().map_err(StoreError::from)?;
        follow(&store, today)
    }
}

/// None if it is decided.
fn open_card(store: &Store, id: &str) -> Result<Option<coach::Card>, BridgeError> {
    let card = coach::card(store, id)?.ok_or(BridgeError::CoachConversationDeleted)?;
    Ok((card.verdict == Verdict::Open).then_some(card))
}

fn is_goal(changes: &[Change]) -> bool {
    changes.iter().any(Change::is_goal)
}

/// What changes lead to, or what is wrong with them, in words for Claude. Nothing is changed.
pub(crate) fn check(
    store: &Store,
    today: Date,
    changes: &[Change],
) -> Result<Result<Checked, String>, BridgeError> {
    let _undone = store.transaction().map_err(StoreError::from)?;
    Ok(make(store, today, changes)?.map(|(checked, _)| checked))
}

/// Makes the changes, and returns what is needed to take them back too.
fn make(
    store: &Store,
    today: Date,
    changes: &[Change],
) -> Result<Result<(Checked, String), String>, BridgeError> {
    if is_goal(changes) {
        return make_goal(store, today, changes);
    }
    let wishes = changes.iter().map(|change| Wish {
        item: change.item.clone(),
        action: change.action.clone(),
        day: change.day.clone(),
        name: change.name.clone(),
        number: change.number,
        values: change.values.clone(),
    });
    let wishes: Vec<_> = wishes.collect();
    let last = of_body(checkins::last_condition(store, today)?);
    let proposal = match training::accept(store, &edit(today, None), last, &wishes) {
        Ok(proposal) => proposal,
        Err(Refusal::Wrong(problem)) => return Ok(Err(problem)),
        Err(Refusal::Failed(error)) => return Err(error.into()),
    };
    let shown = serde_json::to_string(&proposal.preview).map_err(|_| BridgeError::DataDamaged)?;
    let checked = Checked {
        shown,
        basis: proposal.basis,
    };
    Ok(Ok((checked, proposal.undo)))
}

fn make_goal(
    store: &Store,
    today: Date,
    changes: &[Change],
) -> Result<Result<(Checked, String), String>, BridgeError> {
    let [change] = changes else {
        return Err(BridgeError::DataDamaged);
    };
    let percent = match aim::read(&change.action, &change.values) {
        Ok(percent) => percent,
        Err(problem) => return Ok(Err(problem)),
    };
    let wrong = |error: TargetError| aim::problem(&error).ok_or(BridgeError::from(error));
    let aim = match aim::aim(store, today, percent) {
        Ok(Some(aim)) => aim,
        Ok(None) => return Ok(Err("that is the goal already".to_owned())),
        Err(error) => return wrong(error).map(Err),
    };
    let undo = aim::accept(store, Uuid::now_v7, now(), today, percent)?;
    let checked = Checked {
        shown: aim.json(),
        basis: aim.basis(),
    };
    Ok(Ok((checked, undo)))
}

/// The open cards of a conversation that no longer fit.
pub(crate) fn outdated(
    store: &Store,
    today: Date,
    conversation: &str,
) -> Result<Vec<String>, BridgeError> {
    let mut ids = Vec::new();
    let exchanges = coach::conversation(store, conversation)?;
    for exchange in exchanges.into_iter().flat_map(|c| c.exchanges) {
        let coach::State::Answered { cards, .. } = exchange.state else {
            continue;
        };
        for card in cards {
            if card.verdict == Verdict::Open && fitting(store, today, &card)?.is_none() {
                ids.push(card.id);
            }
        }
    }
    Ok(ids)
}

/// What an open card leads to by now. None if it no longer fits.
fn fitting(store: &Store, today: Date, card: &coach::Card) -> Result<Option<Checked>, BridgeError> {
    let checked = check(store, today, &card.changes)?.ok();
    Ok(checked.filter(|checked| card.fit(Some(checked), &checked.shown) == Fit::Yes))
}

pub(crate) fn card(
    store: &Store,
    today: Date,
    card: coach::Card,
) -> Result<CoachCard, BridgeError> {
    let (shown, state) = match &card.verdict {
        Verdict::Open => match fitting(store, today, &card)? {
            Some(checked) => (checked.shown, CoachCardState::Open),
            None => (card.checked.shown, CoachCardState::Outdated),
        },
        Verdict::Accepted { undo } => {
            let can_be_taken_back = if is_goal(&card.changes) {
                aim::can_take_back(store, today, undo)?
            } else {
                training::can_take_back(store, today, undo)?
            };
            let state = CoachCardState::Accepted { can_be_taken_back };
            (card.checked.shown, state)
        }
        Verdict::Declined => (card.checked.shown, CoachCardState::Declined),
        Verdict::TakenBack => (card.checked.shown, CoachCardState::TakenBack),
    };
    let change = if is_goal(&card.changes) {
        Aim::read(&shown).map(Into::into)
    } else {
        let preview = serde_json::from_str::<training::Preview>(&shown);
        preview.ok().map(Into::into)
    };
    Ok(CoachCard {
        id: card.id,
        reason: card.reason,
        change: change.unwrap_or(CoachChange::Unreadable),
        state,
        seen: shown,
    })
}

impl From<training::Preview> for CoachChange {
    fn from(preview: training::Preview) -> Self {
        let weeks = preview.weeks.into_iter().map(|week| CoachWeekChange {
            monday: week.monday,
            before: week.before.map(Into::into),
            after: week.after.map(Into::into),
        });
        let workouts = preview.workouts.into_iter();
        let workouts = workouts.map(|workout| CoachWorkoutChange {
            before: workout.before.map(Into::into),
            after: workout.after.map(Into::into),
            is_proposed: workout.is_proposed,
        });
        let dates = preview.dates.into_iter().map(|date| CoachDateChange {
            before: date.before.map(Into::into),
            after: date.after.map(Into::into),
        });
        let typical = preview.typical_weeks.into_iter();
        let typical = typical.map(|week| {
            let workouts = week.workouts.into_iter();
            let workouts = workouts.map(|workout| CoachTypicalWorkoutChange {
                before: workout.before.map(Into::into),
                after: workout.after.map(Into::into),
            });
            CoachTypicalWeekChange {
                name: week.name,
                is_new: week.is_new,
                workouts: workouts.collect(),
            }
        });
        Self::Plan {
            weeks: weeks.collect(),
            workouts: workouts.collect(),
            dates: dates.collect(),
            typical_weeks: typical.collect(),
        }
    }
}

impl From<training::WeekSums> for CoachWeek {
    fn from(week: training::WeekSums) -> Self {
        Self {
            draft: week.draft.into(),
            minutes: week.minutes,
            climb: week.climb,
            longest: week.longest,
            hints: week.hints.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Aimed> for CoachGoal {
    fn from(aimed: Aimed) -> Self {
        let (goal, weekly_percent) = goal(aimed.goal);
        Self {
            goal,
            weekly_percent,
            kcal: aimed.kcal,
            weekly_kg: aimed.weekly_kg,
        }
    }
}

impl From<Aim> for CoachChange {
    fn from(aim: Aim) -> Self {
        Self::Goal {
            before: aim.before.map(Into::into),
            after: aim.after.into(),
            limit: aim.limit.map(Into::into),
        }
    }
}
