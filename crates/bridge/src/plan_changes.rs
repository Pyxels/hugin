//! Every change of the plan: tried first or made at once, and one Undo for each.

use hugin_checkins as checkins;
use hugin_training as training;
use jiff::civil::Date;

use crate::plan::{
    PlanDateDraft, PlanHint, PlanNumber, PlanTypicalWeekDraft, PlanTypicalWorkout, PlanWeekDraft,
    PlanWorkoutDraft, edit,
};
use crate::plan_actual::PlanCorrection;
use crate::plan_adapting::{follow, of_body};
use crate::plan_column::{PlanColumn, PlanColumnPart};
use crate::{BridgeError, Hugin, now};

/// An `id` of None is something new. A day names its week. What the user entered stays, and the rest
/// is fitted around it.
#[derive(uniffi::Enum)]
pub enum PlanChange {
    /// `start` is what the form began with, which may be another by now: only what the draft has
    /// otherwise is changed.
    SaveWorkout {
        id: Option<String>,
        start: Option<PlanWorkoutDraft>,
        draft: PlanWorkoutDraft,
    },
    DeleteWorkout {
        id: String,
    },
    /// A hard one is easy with the same size, an easy one a third shorter. Not for races.
    MakeEasier {
        id: String,
    },
    MoveWorkout {
        id: String,
        day: Date,
    },
    /// It stays visible and is never made up for.
    SkipWorkout {
        id: String,
    },
    /// "I did it" and what else the user puts right.
    CorrectWorkout {
        id: String,
        correction: PlanCorrection,
    },
    SaveDate {
        id: Option<String>,
        draft: PlanDateDraft,
    },
    DeleteDate {
        id: String,
    },
    /// After the last one, or this week in an empty or finished plan.
    AddWeek,
    /// After the last one, up to that of a race of `plan_overview` or `PlanWeekState`.
    AddWeeksUntil {
        id: String,
    },
    /// Also puts a week back into a gap.
    SaveWeek {
        day: Date,
        draft: PlanWeekDraft,
    },
    /// To `minutes`, by default what `size` proposes. Nothing without a goal for the hours.
    ResizeWeek {
        day: Date,
        size: PlanWeekSize,
        minutes: Option<u32>,
    },
    /// With its workouts. Dates stay.
    DeleteWeek {
        day: Date,
    },
    /// Fills the days after today anew in place of the own entries.
    ReplaceOwn {
        day: Date,
    },
    /// Fills an empty one from the usual week.
    FillWeek {
        day: Date,
    },
    /// This week keeps its planned workouts, whatever was missed.
    StopMakingUp,
    /// The first one is the usual week.
    SaveTypicalWeek {
        id: Option<String>,
        draft: PlanTypicalWeekDraft,
    },
    /// It fills all weeks to come that have a goal and name no other one.
    SetUsualWeek {
        id: String,
    },
    /// The weeks filled from it keep their workouts.
    DeleteTypicalWeek {
        id: String,
    },
}

#[derive(uniffi::Enum)]
pub enum PlanWeekSize {
    /// "Less time".
    Less,
    /// "Make this week easier". Marks it as an easy one.
    Easier,
    Easy,
    Big,
}

/// Before and after, also with what follows from the change itself, such as the workouts of a week
/// that is filled anew. The coach's cards have the same.
#[derive(uniffi::Record)]
pub struct PlanPreview {
    /// The seven days of each week that changes in more than its hints, all on one scale.
    pub pictures: Vec<PlanPicture>,
    /// The last day of the weeks it adds to the plan, if it does nothing else to weeks.
    pub added_until: Option<Date>,
    /// How many days then have other workouts or dates.
    pub changed_days: u32,
    /// Those that change themselves or in their workouts or hints.
    pub weeks: Vec<PlanWeekChange>,
    /// By day.
    pub workouts: Vec<PlanWorkoutChange>,
    pub dates: Vec<PlanDateChange>,
    pub typical_weeks: Vec<PlanTypicalWeekChange>,
}

#[derive(uniffi::Record)]
pub struct PlanPicture {
    pub monday: Date,
    pub before: Vec<PlanColumn>,
    pub after: Vec<PlanColumn>,
    /// The one day that then has nothing any more.
    pub freed_day: Option<Date>,
    /// One of each workout that is planned and stays as it is.
    pub kept: Vec<PlanColumnPart>,
}

impl From<training::Picture> for PlanPicture {
    fn from(picture: training::Picture) -> Self {
        Self {
            monday: picture.monday,
            freed_day: picture.freed_day(),
            kept: picture
                .kept()
                .into_iter()
                .cloned()
                .map(Into::into)
                .collect(),
            before: picture.before.into_iter().map(Into::into).collect(),
            after: picture.after.into_iter().map(Into::into).collect(),
        }
    }
}

/// A usual week before and after it is edited, from the Monday `monday` on. Reads no data, so the
/// screen calls it directly.
#[uniffi::export]
pub fn plan_typical_picture(
    before: PlanTypicalWeekDraft,
    after: PlanTypicalWeekDraft,
    monday: Date,
) -> PlanPicture {
    training::typical_picture(&before.into(), &after.into(), monday).into()
}

/// The same for what it has on foot. None if nothing is left of that, or some of it is not known.
#[uniffi::export]
pub fn plan_typical_change(
    before: PlanTypicalWeekDraft,
    after: PlanTypicalWeekDraft,
) -> Option<PlanSizeChange> {
    let before = training::TypicalWeekDraft::from(before);
    before.change_to(&after.into()).map(Into::into)
}

/// What a week has on foot, in hours, or in km if not all of it has a time.
#[derive(uniffi::Record)]
pub struct PlanOnFoot {
    pub number: PlanNumber,
    pub amount: u32,
    /// Whether some of it has no value, so that it is at least this.
    pub is_least: bool,
}

/// The same before and after a change, never of a side of which some is not known.
#[derive(uniffi::Record)]
pub struct PlanSizeChange {
    pub number: PlanNumber,
    pub before: Option<u32>,
    pub after: Option<u32>,
}

/// Here and below None before is something new, and None afterwards something deleted.
#[derive(uniffi::Record)]
pub struct PlanWeekChange {
    pub monday: Date,
    pub before: Option<PlanWeekSums>,
    pub after: Option<PlanWeekSums>,
    /// What says what happens to it: another goal for its hours, else what it has on foot. None if
    /// neither does.
    pub size: Option<PlanSizeChange>,
    /// What it has on foot. None if some of it is not known.
    pub sums: Option<PlanSizeChange>,
    /// Why it does not get as few hours as chosen. Empty if it does, or does not get fewer.
    pub floors: Vec<PlanFloor>,
    /// The hours that `floors` leave. None if only km without a time are too much.
    pub least: Option<u32>,
    /// Whether it gets fewer hours and needs no change for that.
    pub fits: bool,
}

/// What keeps some of the hours of a week that is made smaller.
#[derive(uniffi::Enum)]
pub enum PlanFloor {
    Done,
    Race,
    /// What was entered or changed by hand.
    Own,
    Hard,
    Long,
    /// What is planned today.
    Today,
    /// An easy one gets no less than half its usual time.
    Half,
}

#[derive(uniffi::Record)]
pub struct PlanWeekSums {
    /// Its goals and marks. Another typical week than the usual one has its name here, not its id.
    pub draft: PlanWeekDraft,
    /// What its workouts add up to on foot.
    pub on_foot: Option<PlanOnFoot>,
    /// Of those with a time.
    pub minutes: u32,
    /// Whether some have none.
    pub lacks_time: bool,
    /// How much of `minutes` is done.
    pub done: u32,
    pub climb: u32,
    /// Its longest day in metres.
    pub longest: u32,
    pub hints: Vec<PlanHint>,
}

#[derive(uniffi::Record)]
pub struct PlanWorkoutChange {
    pub before: Option<PlanWorkoutDraft>,
    pub after: Option<PlanWorkoutDraft>,
    /// Whether it is meant itself, and does not only follow from the rest.
    pub is_proposed: bool,
    /// Whether the first of the pictures shows it.
    pub is_pictured: bool,
}

#[derive(uniffi::Record)]
pub struct PlanDateChange {
    pub before: Option<PlanDateDraft>,
    pub after: Option<PlanDateDraft>,
}

#[derive(uniffi::Record)]
pub struct PlanTypicalWeekChange {
    pub name: String,
    pub is_new: bool,
    /// Those that change, without ids.
    pub workouts: Vec<PlanTypicalWorkoutChange>,
}

#[derive(uniffi::Record)]
pub struct PlanTypicalWorkoutChange {
    pub before: Option<PlanTypicalWorkout>,
    pub after: Option<PlanTypicalWorkout>,
}

#[derive(uniffi::Record)]
pub struct PlanLastChange {
    pub id: String,
    /// What it was. None for one of an old version.
    pub name: Option<String>,
}

#[uniffi::export]
impl Hugin {
    /// What a change would lead to. Nothing is changed.
    pub fn try_plan_change(
        &self,
        change: PlanChange,
        today: Date,
    ) -> Result<PlanPreview, BridgeError> {
        let store = self.store();
        let last = of_body(checkins::last_condition(&store, today)?);
        let preview = training::try_change(&store, &edit(today), last, change.into())?;
        Ok(preview.into())
    }

    /// Makes a change, which `last_plan_change` calls `name`. Returns the id for `undo_plan_change`, None if nothing is another by it.
    pub fn change_plan(
        &self,
        change: PlanChange,
        name: String,
        today: Date,
    ) -> Result<Option<String>, BridgeError> {
        let store = self.store();
        let last = of_body(checkins::last_condition(&store, today)?);
        let id = training::make_change(&store, &edit(today), last, change.into(), &name)?;
        follow(&store, today)?;
        Ok(id)
    }

    /// False, and nothing is changed, if any of it was changed again since, or got done or over.
    pub fn undo_plan_change(&self, id: String, today: Date) -> Result<bool, BridgeError> {
        let store = self.adapted(today)?;
        let is_undone = training::undo_change(&store, now(), today, &id)?;
        follow(&store, today)?;
        Ok(is_undone)
    }

    /// The last change, if it can still be undone, also after a restart.
    pub fn last_plan_change(&self, today: Date) -> Result<Option<PlanLastChange>, BridgeError> {
        let last = training::last_change(&*self.adapted(today)?, today)?;
        Ok(last.map(|training::LastChange { id, name }| PlanLastChange { id, name }))
    }
}

same_variants!(PlanWeekSize => training::WeekSize: Less Easier Easy Big);

impl From<PlanChange> for training::Change {
    fn from(change: PlanChange) -> Self {
        match change {
            PlanChange::SaveWorkout { id, start, draft } => Self::SaveWorkout {
                id,
                start: start.map(Into::into),
                draft: draft.into(),
            },
            PlanChange::DeleteWorkout { id } => Self::DeleteWorkout(id),
            PlanChange::MakeEasier { id } => Self::MakeEasier(id),
            PlanChange::MoveWorkout { id, day } => Self::MoveWorkout { id, day },
            PlanChange::SkipWorkout { id } => Self::SkipWorkout(id),
            PlanChange::CorrectWorkout { id, correction } => Self::CorrectWorkout {
                id,
                correction: correction.into(),
            },
            PlanChange::SaveDate { id, draft } => Self::SaveDate {
                id,
                draft: draft.into(),
            },
            PlanChange::DeleteDate { id } => Self::DeleteDate(id),
            PlanChange::AddWeek => Self::AddWeek,
            PlanChange::AddWeeksUntil { id } => Self::AddWeeksUntil(id),
            PlanChange::SaveWeek { day, draft } => Self::SaveWeek {
                day,
                draft: draft.into(),
            },
            PlanChange::ResizeWeek { day, size, minutes } => Self::ResizeWeek {
                day,
                size: size.into(),
                minutes,
            },
            PlanChange::DeleteWeek { day } => Self::DeleteWeek(day),
            PlanChange::ReplaceOwn { day } => Self::ReplaceOwn(day),
            PlanChange::FillWeek { day } => Self::FillWeek(day),
            PlanChange::StopMakingUp => Self::StopMakingUp,
            PlanChange::SaveTypicalWeek { id, draft } => Self::SaveTypicalWeek {
                id,
                draft: draft.into(),
            },
            PlanChange::SetUsualWeek { id } => Self::SetUsualWeek(id),
            PlanChange::DeleteTypicalWeek { id } => Self::DeleteTypicalWeek(id),
        }
    }
}

impl From<training::Preview> for PlanPreview {
    fn from(mut preview: training::Preview) -> Self {
        let workouts = std::mem::take(&mut preview.workouts);
        let pictured = workouts.iter().map(|workout| preview.is_pictured(workout));
        let pictured: Vec<_> = pictured.collect();
        let added_until = preview.added_until();
        let sizes: Vec<_> = preview
            .weeks
            .iter()
            .map(|w| {
                let floors = preview.floors(w).iter().copied().map(Into::into);
                (preview.size_change(w), preview.fits(w), floors.collect())
            })
            .collect();
        let pictures = preview.pictures.into_iter().map(Into::into);
        let weeks = preview.weeks.into_iter().zip(sizes);
        let weeks = weeks.map(|(week, (size, fits, floors))| PlanWeekChange {
            fits,
            floors,
            least: week.least(),
            size: size.map(Into::into),
            sums: week.sums().map(Into::into),
            monday: week.monday,
            before: week.before.map(Into::into),
            after: week.after.map(Into::into),
        });
        let workouts = workouts.into_iter().zip(pictured);
        let workouts = workouts.map(|(workout, is_pictured)| PlanWorkoutChange {
            before: workout.before.map(Into::into),
            after: workout.after.map(Into::into),
            is_proposed: workout.is_proposed,
            is_pictured,
        });
        let dates = preview.dates.into_iter().map(|date| PlanDateChange {
            before: date.before.map(Into::into),
            after: date.after.map(Into::into),
        });
        let typical = preview.typical_weeks.into_iter();
        let typical = typical.map(|week| {
            let workouts = week.workouts.into_iter();
            let workouts = workouts.map(|workout| PlanTypicalWorkoutChange {
                before: workout.before.map(Into::into),
                after: workout.after.map(Into::into),
            });
            PlanTypicalWeekChange {
                name: week.name,
                is_new: week.is_new,
                workouts: workouts.collect(),
            }
        });
        Self {
            pictures: pictures.collect(),
            added_until,
            changed_days: preview.changed_days,
            weeks: weeks.collect(),
            workouts: workouts.collect(),
            dates: dates.collect(),
            typical_weeks: typical.collect(),
        }
    }
}

impl From<training::OnFoot> for PlanOnFoot {
    fn from(on_foot: training::OnFoot) -> Self {
        Self {
            number: on_foot.number.into(),
            amount: on_foot.amount,
            is_least: on_foot.is_least,
        }
    }
}

impl From<training::SizeChange> for PlanSizeChange {
    fn from(change: training::SizeChange) -> Self {
        Self {
            number: change.number.into(),
            before: change.before,
            after: change.after,
        }
    }
}

impl From<training::Floor> for PlanFloor {
    fn from(floor: training::Floor) -> Self {
        match floor {
            training::Floor::Done => Self::Done,
            training::Floor::Race => Self::Race,
            training::Floor::Own => Self::Own,
            training::Floor::Hard => Self::Hard,
            training::Floor::Long => Self::Long,
            training::Floor::Today => Self::Today,
            training::Floor::Half => Self::Half,
        }
    }
}

impl From<training::WeekSums> for PlanWeekSums {
    fn from(week: training::WeekSums) -> Self {
        Self {
            on_foot: week.on_foot().map(Into::into),
            draft: week.draft.into(),
            minutes: week.minutes,
            lacks_time: week.lacks_time,
            done: week.done,
            climb: week.climb,
            longest: week.longest,
            hints: week.hints.into_iter().map(Into::into).collect(),
        }
    }
}
