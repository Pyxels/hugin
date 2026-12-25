//! Training: a week as columns with its status, and one of its days with what can be done. The card
//! on Today and Health shows the same of today.

use hugin_checkins as checkins;
use hugin_store::{Store, StoreError, day};
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::checkins::MorningSignal;
use crate::plan::{PlanDate, PlanHint, PlanNumber, PlanRace, PlanWeekState, PlanWorkout};
use crate::plan_actual::{PlanActivity, PlanEasyShare, PlanLoad, PlanOutcome};
use crate::plan_adapting::{PlanAmount, of_body};
use crate::plan_column::PlanColumn;
use crate::training_calories::{self, TrainingDay};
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
    /// What the check-in of this morning says, whatever day this is.
    pub signal: Option<MorningSignal>,
    /// Whether there was noticeable pain this morning.
    pub hurts: bool,
    /// None in the first 28 days since the first activity, and when Garmin gave no load.
    pub load: Option<PlanLoad>,
}

#[derive(uniffi::Record)]
pub struct PlanTrainingWeek {
    pub monday: Date,
    pub state: PlanWeekState,
    /// From Monday to Sunday.
    pub columns: Vec<PlanColumn>,
    /// None outside the plan.
    pub bars: Option<PlanBars>,
    /// What it is measured in: `WeekMinutes`, or `WeekDistance` if its runs and hikes have km instead
    /// of times, even with a goal for the hours. None if it is filled without a goal and has neither.
    pub number: Option<PlanNumber>,
    /// Whether a race to come has no time yet, for which the hours stay below their goal.
    pub is_held_by_race: bool,
    /// Of all activities on foot. None without any heart rate.
    pub easy_share: Option<PlanEasyShare>,
    /// Empty outside the plan.
    pub hints: Vec<PlanHint>,
    /// Whether it is in the plan and has days after today, the only ones that are filled.
    pub can_be_filled: bool,
    /// From missed days to where their time went.
    pub moves: Vec<PlanMove>,
    pub left_out: PlanAmount,
    /// The workouts that are made up for.
    pub missed: Vec<PlanDayWorkout>,
    /// Why nothing more is moved. Empty if nothing is missing.
    pub held_back: Vec<PlanHoldBack>,
    /// None outside the plan, and once the week is over while nothing is known of it.
    pub status: Option<PlanStatus>,
    /// The days with other calories for training.
    pub calories: Vec<TrainingDay>,
}

#[derive(uniffi::Enum)]
pub enum PlanHoldBack {
    /// The last one was red or amber.
    Signal,
    Pain,
    Load,
}

#[derive(uniffi::Record)]
pub struct PlanBars {
    /// On foot.
    pub minutes: PlanBar,
    /// On foot and touring.
    pub climb: PlanBar,
    /// The distance on foot of the longest day.
    pub longest: PlanBar,
    /// All on foot, without a goal.
    pub distance: PlanBar,
}

/// The shares are of the whole bar: the goal, or what is done and planned if that is more.
#[derive(uniffi::Record)]
pub struct PlanBar {
    pub goal: Option<u32>,
    /// None if nothing is known.
    pub done: Option<u32>,
    pub planned: u32,
    /// Both together.
    pub all: u32,
    pub done_share: f64,
    pub planned_share: f64,
    /// Where the line of the goal is. None without one, and when it is the end.
    pub goal_share: Option<f64>,
    /// Something in it has no value, so that `all` is at least this.
    pub lacks_some: bool,
    /// The same for `done`.
    pub lacks_done: bool,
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
    /// Today, or in a week to come every day.
    TimeOff,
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
    /// Filled without any goal, and nothing was missed or moved.
    AsPlanned,
    /// More than a tenth below the goal, because of what was missed or without that.
    Missed,
    Short,
    /// All of it fell on time off, or on days before the week was filled.
    NothingOnFoot,
    /// Below its goal, but not every run or hike has a time. `has_some` is whether any has.
    HoursUnknown {
        has_some: bool,
    },
    /// On track in a week marked as easy, with nothing moved.
    EasyWeek {
        goal: u32,
    },
    /// On track with just as much planned as the goal.
    AsGoal,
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
    /// The id of the one a card shows. None if there is nothing but rest.
    pub foremost: Option<String>,
    /// What was done and not planned. It counts too.
    pub extra: Vec<PlanActivity>,
    /// Those the day belongs to, but for a race that is one of the workouts.
    pub dates: Vec<PlanDate>,
}

#[derive(uniffi::Record)]
pub struct PlanDayWorkout {
    pub workout: PlanWorkout,
    /// None for a rest.
    pub outcome: Option<PlanOutcome>,
    /// In the order of the bar.
    pub actions: Vec<PlanDayAction>,
    /// The one of them that is most likely right.
    pub main: Option<PlanDayAction>,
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
    /// Opens the race.
    Edit,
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
    /// It is next to a day with a long one, which a hard one should not be.
    NextToLong,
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
        let store = self.adapted(day::of(now))?;
        let moment = moment(&store, now)?;
        let Some(training) = training::training(&store, day, moment)? else {
            return Ok(None);
        };
        let week = training.week;
        Ok(Some(PlanTraining {
            week: PlanTrainingWeek {
                monday: week.monday,
                state: week.state.into(),
                columns: week.columns.into_iter().map(Into::into).collect(),
                bars: week.bars.map(|bars| PlanBars {
                    minutes: bars.minutes.into(),
                    climb: bars.climb.into(),
                    longest: bars.longest.into(),
                    distance: bars.distance.into(),
                }),
                number: week.number.map(Into::into),
                is_held_by_race: week.is_held_by_race,
                easy_share: week.easy_share.map(Into::into),
                hints: week.hints.into_iter().map(Into::into).collect(),
                can_be_filled: week.can_be_filled,
                moves: week.moves.into_iter().map(Into::into).collect(),
                left_out: week.left_out.into(),
                missed: week.missed.into_iter().map(Into::into).collect(),
                held_back: week.held_back.into_iter().map(Into::into).collect(),
                status: week.status.map(Into::into),
                calories: training_calories::week(&store, day)?,
            },
            day: training.day.into(),
            next: training.next.map(|next| PlanNextDay {
                day: next.day,
                workouts: next.workouts.into_iter().map(Into::into).collect(),
            }),
            race: training.race.map(Into::into),
            read_at: moment.read,
            signal: checkins::day(&store, moment.today)?.signal.map(Into::into),
            hurts: moment.morning.hurts,
            load: training.load.map(Into::into),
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
        let store = self.adapted(day::of(now))?;
        let days = training::move_days(&store, &workout, moment(&store, now)?)?;
        Ok(days.into_iter().map(Into::into).collect())
    }
}

fn moment(store: &Store, now: DateTime) -> Result<training::Moment, BridgeError> {
    let today = day::of(now);
    let status = hugin_garmin::status(store.conn(), today).map_err(StoreError::from)?;
    let synced = status.synced_at;
    Ok(training::Moment {
        today,
        now,
        read: synced.map(|at| now.saturating_sub((crate::now() - at).max(0).milliseconds())),
        morning: of_body(checkins::condition(store, today)?),
        last: of_body(checkins::last_condition(store, today)?),
    })
}

same_variants!(training::DayAction => PlanDayAction:
    MarkDone Easier Move Skip Edit Rest Keep StopMakingUp Unskip);
same_variants!(training::Objection => PlanObjection: TimeOff Race NextToHard LongDay NextToLong OnFoot);

impl From<training::Bar> for PlanBar {
    fn from(bar: training::Bar) -> Self {
        Self {
            goal: bar.goal,
            done: bar.done,
            planned: bar.planned,
            all: bar.all,
            done_share: bar.done_share,
            planned_share: bar.planned_share,
            goal_share: bar.goal_share,
            lacks_some: bar.lacks_some,
            lacks_done: bar.lacks_done,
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
                StatusKind::TimeOff => PlanStatusKind::TimeOff,
                StatusKind::Red => PlanStatusKind::Red,
                StatusKind::Amber => PlanStatusKind::Amber,
                StatusKind::TooFast(ratio) => PlanStatusKind::TooFast { ratio },
                StatusKind::Waiting(day) => PlanStatusKind::Waiting { day },
                StatusKind::Good(off) => PlanStatusKind::Good { off },
                StatusKind::Under(off) => PlanStatusKind::Under { off },
                StatusKind::NothingPlanned => PlanStatusKind::NothingPlanned,
                StatusKind::NoGoal => PlanStatusKind::NoGoal,
                StatusKind::AsPlanned => PlanStatusKind::AsPlanned,
                StatusKind::Missed => PlanStatusKind::Missed,
                StatusKind::Short => PlanStatusKind::Short,
                StatusKind::NothingOnFoot => PlanStatusKind::NothingOnFoot,
                StatusKind::HoursUnknown { has_some } => PlanStatusKind::HoursUnknown { has_some },
                StatusKind::EasyWeek(goal) => PlanStatusKind::EasyWeek { goal },
                StatusKind::AsGoal => PlanStatusKind::AsGoal,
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
        Self {
            day: day.day,
            foremost: day.foremost,
            workouts: day.workouts.into_iter().map(Into::into).collect(),
            extra: day.extra.into_iter().map(Into::into).collect(),
            dates: day.dates.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<training::DayWorkout> for PlanDayWorkout {
    fn from(day: training::DayWorkout) -> Self {
        Self {
            workout: day.workout.into(),
            outcome: day.outcome.map(Into::into),
            actions: day.actions.into_iter().map(Into::into).collect(),
            main: day.main.map(Into::into),
            moves: day.moves.into_iter().map(Into::into).collect(),
            left_out: day.left_out.into(),
        }
    }
}

impl From<training::HoldBack> for PlanHoldBack {
    fn from(reason: training::HoldBack) -> Self {
        match reason {
            training::HoldBack::Amber | training::HoldBack::Red => Self::Signal,
            training::HoldBack::Pain => Self::Pain,
            training::HoldBack::TooFast(_) => Self::Load,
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
