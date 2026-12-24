//! Training: a week as columns with its status, and one of its days with what can be done. The card
//! on Today and Health shows the same of today.

use hugin_checkins as checkins;
use hugin_nutrition::training as calories;
use hugin_store::{Store, StoreError};
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::plan::{PlanDate, PlanRace, PlanWeekState, PlanWorkout};
use crate::plan_actual::{PlanActivity, PlanOutcome};
use crate::plan_adapting::{PlanAmount, of_body};
use crate::plan_column::PlanColumn;
use crate::training_calories::TrainingDay;
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct PlanTraining {
    pub week: PlanTrainingWeek,
    pub day: PlanTrainingDay,
    /// The next day after it with something to do: "Tomorrow: easy run".
    pub next: Option<PlanNextDay>,
    /// The next race after today.
    pub race: Option<PlanRace>,
    /// When the watch was last read.
    pub read_at: Option<DateTime>,
}

#[derive(uniffi::Record)]
pub struct PlanTrainingWeek {
    pub monday: Date,
    pub state: PlanWeekState,
    /// From Monday to Sunday.
    pub columns: Vec<PlanColumn>,
    /// The time on foot. None outside the plan.
    pub bar: Option<PlanBar>,
    /// From missed days to where their time went.
    pub moves: Vec<PlanMove>,
    pub left_out: PlanAmount,
    /// None outside the plan, and once the week is over while nothing is known of it.
    pub status: Option<PlanStatus>,
    /// The days with other calories for training.
    pub calories: Vec<TrainingDay>,
}

/// The shares are of the whole bar: the goal, or what is done and planned if that is more.
#[derive(uniffi::Record)]
pub struct PlanBar {
    pub goal: Option<u32>,
    /// None if nothing is known.
    pub done: Option<u32>,
    pub planned: u32,
    pub done_share: f64,
    pub planned_share: f64,
    /// Where the line of the goal is. None without one, and when it is the end.
    pub goal_share: Option<f64>,
    /// A workout or race says no time, so that the hours are at least these.
    pub lacks_some: bool,
}

#[derive(uniffi::Record)]
pub struct PlanMove {
    pub from: Date,
    pub to: Date,
    pub amount: PlanAmount,
}

#[derive(uniffi::Record)]
pub struct PlanStatus {
    pub kind: PlanStatusKind,
    pub action: Option<PlanStatusAction>,
}

#[derive(uniffi::Enum)]
pub enum PlanStatusKind {
    /// The three of the morning. The check-in has the reasons.
    Pain,
    Red,
    Amber,
    /// The load of the last week is `ratio` times the usual one.
    TooFast {
        ratio: f64,
    },
    /// For what the watch says of `day`.
    Waiting {
        day: Date,
    },
    /// Of a week that is over: `off` minutes from the goal, less below 0.
    Good {
        off: i32,
    },
    Under {
        off: i32,
    },
    NothingPlanned,
    NoGoal,
    /// More than a tenth below the goal, because of what was missed or without that.
    Missed,
    Short,
    /// `moves` and `left_out` of the week say more.
    OnTrack,
}

/// All but `EaseWeek` and `SetGoal` are one change without a sheet.
#[derive(uniffi::Enum)]
pub enum PlanStatusAction {
    Ease {
        workout: String,
    },
    /// To so many minutes.
    EaseWeek {
        minutes: u32,
    },
    MarkDone {
        workout: String,
    },
    StopMakingUp,
    FillUsualWeek,
    SetUpUsualWeek,
    SetGoal,
}

#[derive(uniffi::Record)]
pub struct PlanTrainingDay {
    pub day: Date,
    pub workouts: Vec<PlanDayWorkout>,
    /// What was done and not planned. It counts too.
    pub extra: Vec<PlanActivity>,
    /// Those the day belongs to.
    pub dates: Vec<PlanDate>,
}

#[derive(uniffi::Record)]
pub struct PlanDayWorkout {
    pub workout: PlanWorkout,
    /// None for a rest.
    pub outcome: Option<PlanOutcome>,
    /// In the order of the bar.
    pub actions: Vec<PlanDayAction>,
    /// Where its missed time went.
    pub moves: Vec<PlanMove>,
    pub left_out: PlanAmount,
}

#[derive(uniffi::Enum)]
pub enum PlanDayAction {
    MarkDone,
    Easier,
    Move,
    Skip,
    /// On a bad morning, the same as `Skip`.
    Rest,
    /// On a bad morning: `keep_plan_today`.
    Keep,
    StopMakingUp,
    /// The correction `Unmark`.
    Unskip,
}

#[derive(uniffi::Record)]
pub struct PlanNextDay {
    pub day: Date,
    pub workouts: Vec<PlanWorkout>,
}

#[derive(uniffi::Record)]
pub struct PlanMoveDay {
    pub column: PlanColumn,
    /// Then the hours of the week change.
    pub is_next_week: bool,
    /// What speaks against it. It can be moved there all the same.
    pub objection: Option<PlanObjection>,
    /// How many workouts the day then has.
    pub workouts: u32,
    /// The one to begin with.
    pub is_proposed: bool,
}

#[derive(uniffi::Enum)]
pub enum PlanObjection {
    TimeOff,
    Race,
    /// A hard one is on the day or next to it.
    NextToHard,
    /// It has a long one.
    LongDay,
    /// It has another one on foot.
    OnFoot,
}

#[uniffi::export]
impl Hugin {
    /// The week of `day` with that day. The card on Today and Health calls it with today. None
    /// without a plan.
    pub fn plan_training(
        &self,
        day: Date,
        now: DateTime,
    ) -> Result<Option<PlanTraining>, BridgeError> {
        let store = self.adapted(now.date())?;
        let moment = moment(&store, now)?;
        let Some(training) = training::training(&store, day, moment)? else {
            return Ok(None);
        };
        let week = training.week;
        let calories = calories::days(&store, week.monday..=week.monday.saturating_add(6.days()))?;
        let calories = calories.into_iter();
        Ok(Some(PlanTraining {
            week: PlanTrainingWeek {
                monday: week.monday,
                state: week.state.into(),
                columns: week.columns.into_iter().map(Into::into).collect(),
                bar: week.bar.map(Into::into),
                moves: week.moves.into_iter().map(Into::into).collect(),
                left_out: week.left_out.into(),
                status: week.status.map(Into::into),
                calories: calories
                    .map(|(day, kcal)| TrainingDay { day, kcal })
                    .collect(),
            },
            day: training.day.into(),
            next: training.next.map(|next| PlanNextDay {
                day: next.day,
                workouts: next.workouts.into_iter().map(Into::into).collect(),
            }),
            race: training.race.map(Into::into),
            read_at: moment.read,
        }))
    }

    /// Keeps the training of `today` in spite of the morning, which then asks no more.
    pub fn keep_plan_today(&self, today: Date) -> Result<(), BridgeError> {
        Ok(training::keep_today(&self.store(), today)?)
    }

    /// The days a workout can be moved to, for `MoveWorkout`: those left in its week and the Monday
    /// after it.
    pub fn plan_move_days(
        &self,
        workout: String,
        now: DateTime,
    ) -> Result<Vec<PlanMoveDay>, BridgeError> {
        let store = self.adapted(now.date())?;
        let days = training::move_days(&store, &workout, moment(&store, now)?)?;
        Ok(days.into_iter().map(Into::into).collect())
    }
}

fn moment(store: &Store, now: DateTime) -> Result<training::Moment, BridgeError> {
    let today = now.date();
    let status = hugin_garmin::status(store.conn(), today).map_err(StoreError::from)?;
    let synced = status.synced_at;
    Ok(training::Moment {
        now,
        read: synced.map(|at| now.saturating_sub((crate::now() - at).max(0).milliseconds())),
        morning: of_body(checkins::condition(store, today)?),
        last: of_body(checkins::last_condition(store, today)?),
    })
}

same_variants!(training::DayAction => PlanDayAction:
    MarkDone Easier Move Skip Rest Keep StopMakingUp Unskip);
same_variants!(training::Objection => PlanObjection: TimeOff Race NextToHard LongDay OnFoot);

impl From<training::Bar> for PlanBar {
    fn from(bar: training::Bar) -> Self {
        Self {
            goal: bar.goal,
            done: bar.done,
            planned: bar.planned,
            done_share: bar.done_share,
            planned_share: bar.planned_share,
            goal_share: bar.goal_share,
            lacks_some: bar.lacks_some,
        }
    }
}

impl From<training::Move> for PlanMove {
    fn from(moved: training::Move) -> Self {
        Self {
            from: moved.from,
            to: moved.to,
            amount: moved.amount.into(),
        }
    }
}

impl From<training::Status> for PlanStatus {
    fn from(status: training::Status) -> Self {
        use training::{StatusAction, StatusKind};
        Self {
            kind: match status.kind {
                StatusKind::Pain => PlanStatusKind::Pain,
                StatusKind::Red => PlanStatusKind::Red,
                StatusKind::Amber => PlanStatusKind::Amber,
                StatusKind::TooFast(ratio) => PlanStatusKind::TooFast { ratio },
                StatusKind::Waiting(day) => PlanStatusKind::Waiting { day },
                StatusKind::Good(off) => PlanStatusKind::Good { off },
                StatusKind::Under(off) => PlanStatusKind::Under { off },
                StatusKind::NothingPlanned => PlanStatusKind::NothingPlanned,
                StatusKind::NoGoal => PlanStatusKind::NoGoal,
                StatusKind::Missed => PlanStatusKind::Missed,
                StatusKind::Short => PlanStatusKind::Short,
                StatusKind::OnTrack => PlanStatusKind::OnTrack,
            },
            action: status.action.map(|action| match action {
                StatusAction::Ease(workout) => PlanStatusAction::Ease { workout },
                StatusAction::EaseWeek(minutes) => PlanStatusAction::EaseWeek { minutes },
                StatusAction::MarkDone(workout) => PlanStatusAction::MarkDone { workout },
                StatusAction::StopMakingUp => PlanStatusAction::StopMakingUp,
                StatusAction::FillUsualWeek => PlanStatusAction::FillUsualWeek,
                StatusAction::SetUpUsualWeek => PlanStatusAction::SetUpUsualWeek,
                StatusAction::SetGoal => PlanStatusAction::SetGoal,
            }),
        }
    }
}

impl From<training::TrainingDay> for PlanTrainingDay {
    fn from(day: training::TrainingDay) -> Self {
        let workouts = day.workouts.into_iter().map(|day| PlanDayWorkout {
            workout: day.workout.into(),
            outcome: day.outcome.map(Into::into),
            actions: day.actions.into_iter().map(Into::into).collect(),
            moves: day.moves.into_iter().map(Into::into).collect(),
            left_out: day.left_out.into(),
        });
        Self {
            day: day.day,
            workouts: workouts.collect(),
            extra: day.extra.into_iter().map(Into::into).collect(),
            dates: day.dates.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::MoveDay> for PlanMoveDay {
    fn from(day: training::MoveDay) -> Self {
        Self {
            column: day.day.into(),
            is_next_week: day.is_next_week,
            objection: day.objection.map(Into::into),
            workouts: day.workouts,
            is_proposed: day.is_proposed,
        }
    }
}
