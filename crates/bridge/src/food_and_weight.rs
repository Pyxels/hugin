//! Food and weight: the pace beside the goal, the week, and how the calorie target comes about.

use hugin_nutrition::pace::{self, Course, Direction, Pace, Verdict};
use hugin_nutrition::question::{self, Answer, Cause, Change};
use hugin_nutrition::{plan, week};
use jiff::civil::Date;

use crate::food::questions;
use crate::recipe::into_all;
use crate::target::{
    ExpenditureOrigin, ProposalReason, TargetChoice, TargetLimit, TargetOutlook, TargetProposal,
    TargetsScreen,
};
use crate::training_calories::TrainingDay;
use crate::{BridgeError, Hugin};

/// How fast the weight changes, on Today, Food, the weight page and Food and weight.
#[derive(uniffi::Record)]
pub struct WeightPace {
    pub state: PaceState,
    /// None without a goal. 0 to hold, below 0 for a loss, in kg a week.
    pub goal_kg: Option<f64>,
    /// None without a pace or a goal.
    pub verdict: Option<PaceVerdict>,
    /// None without a pace or a goal to lose or gain.
    pub bar: Option<PaceBar>,
}

#[derive(uniffi::Enum)]
pub enum PaceState {
    /// `kg` a week is below 0 for a loss.
    Known { kg: f64, direction: PaceDirection },
    /// "It shows after 14 days of weight, 2 so far"
    Early { days: u32, needed: u32 },
    /// The last weigh-in is too long ago.
    Paused,
}

#[derive(uniffi::Enum)]
pub enum PaceDirection {
    Losing,
    Holding,
    Gaining,
}

#[derive(uniffi::Enum)]
pub enum PaceVerdict {
    AsPlanned,
    Slower,
    Faster,
    /// The other way than the goal, or any way when the weight should hold.
    Away,
}

/// Both as shares of the bar.
#[derive(uniffi::Record)]
pub struct PaceBar {
    pub filled: f64,
    pub goal: f64,
}

/// The page without its week, which `food_week` reads.
#[derive(uniffi::Record)]
pub struct FoodAndWeight {
    pub pace: WeightPace,
    /// None before the first goal.
    pub sum: Option<TargetSum>,
    /// All that can be set, and how the learning goes.
    pub targets: TargetsScreen,
    /// None without a weigh-in.
    pub trend_kg: Option<f64>,
}

/// "2,550 you burn, less 440 for the goal, is 2,110 to eat."
#[derive(uniffi::Record)]
pub struct TargetSum {
    pub burned: u32,
    pub origin: ExpenditureOrigin,
    /// Below 0 for less.
    pub for_goal: i32,
    pub kcal: u32,
    pub limit: Option<TargetLimit>,
    /// What made this target last.
    pub since: Option<TargetChange>,
    /// For the row "Changes": the latest of them, also one that was not taken.
    pub latest: Option<TargetChange>,
}

#[derive(uniffi::Enum)]
pub enum TargetChange {
    /// A question of a Monday with its answer.
    Asked { question: TargetQuestion },
    /// A target that came without one.
    Set {
        day: Date,
        kcal: u32,
        /// Below 0 when it is less, 0 for the first.
        change: i32,
        cause: TargetCause,
        burned: u32,
        for_goal: i32,
        limit: Option<TargetLimit>,
    },
}

#[derive(uniffi::Enum)]
pub enum TargetCause {
    First {
        origin: ExpenditureOrigin,
    },
    Goal,
    /// The expenditure was typed.
    Typed,
    /// From before the numbers were kept: only the day and the target are for sure.
    Unknown,
}

/// The question of a Monday with the numbers that lead to its target.
#[derive(uniffi::Record)]
pub struct TargetQuestion {
    /// Of the answer, else of the question.
    pub day: Date,
    pub kcal: u32,
    pub kcal_before: u32,
    /// Below 0 when it is less.
    pub change: i32,
    /// A day.
    pub eaten: u32,
    /// Below 0 for a loss.
    pub weekly_kg: f64,
    pub goal_kg: f64,
    /// A day.
    pub burned: u32,
    pub burned_before: u32,
    /// Below 0 for less.
    pub for_goal: i32,
    /// "From 24 of the last 28 days"
    pub counted: u32,
    pub days: u32,
    pub limit: Option<TargetLimit>,
    pub reason: ProposalReason,
    /// None if there was no answer, or not yet.
    pub answer: Option<TargetAnswer>,
}

#[derive(uniffi::Enum)]
pub enum TargetAnswer {
    Accepted,
    Kept,
}

/// What stands on Today right above food: at most one of the two.
#[derive(uniffi::Record)]
pub struct FoodQuestions {
    /// Answered by `accept_target` and `keep_target`.
    pub proposal: Option<TargetProposal>,
    /// Its numbers. None if days before it were changed since the check.
    pub numbers: Option<TargetQuestion>,
    /// With the question whether calories should follow training.
    pub training_suggestion: Vec<TrainingDay>,
}

/// What another choice leads to, for the sheet of the goal.
#[derive(uniffi::Record)]
pub struct GoalPreview {
    pub outlook: TargetOutlook,
    /// How much more it is than now. None before the first goal.
    pub change: Option<TargetDifference>,
}

/// Below 0 for less.
#[derive(uniffi::Record)]
pub struct TargetDifference {
    pub kcal: i32,
    pub protein: i32,
    pub carbs: i32,
    pub fat: i32,
}

#[derive(uniffi::Record)]
pub struct FoodWeek {
    /// Its Monday.
    pub start: Date,
    pub end: Date,
    /// From Monday on.
    pub days: Vec<FoodWeekDay>,
    /// The mean kcal of the finished days that count.
    pub eaten: Option<u32>,
    /// The mean of the targets of the same days.
    pub target: Option<u32>,
    pub counted: u32,
    pub weight: Option<WeekWeight>,
    pub has_previous: bool,
    pub has_next: bool,
}

#[derive(uniffi::Enum)]
pub enum FoodWeekState {
    Counted,
    /// Not finished, so it is not in the averages.
    Today,
    NotLogged,
    /// Marked as incomplete.
    LeftOut,
    Future,
}

#[derive(uniffi::Record)]
pub struct FoodWeekDay {
    pub day: Date,
    pub state: FoodWeekState,
    pub eaten: f64,
    /// Its own one.
    pub target: Option<u32>,
    /// How many of the target are for training, below 0 for fewer.
    pub training: i32,
    /// The column as shares of the height of the chart: eaten up to the target, and over it.
    pub height: f64,
    pub over: f64,
    pub target_at: Option<f64>,
}

#[derive(uniffi::Record)]
pub struct WeekWeight {
    /// By day from Monday on, here and in `trend`.
    pub weigh_ins: Vec<Option<f64>>,
    pub trend: Vec<Option<f64>>,
    /// The ends of the line of the goal, on Monday and on Sunday.
    pub goal: Vec<f64>,
    pub kg: f64,
    /// In the week, below 0 for a loss.
    pub change: Option<f64>,
    pub low: f64,
    pub high: f64,
}

#[uniffi::export]
impl Hugin {
    pub fn food_and_weight(&self, today: Date) -> Result<FoodAndWeight, BridgeError> {
        let targets = self.targets_screen(today)?;
        let store = self.store();
        Ok(FoodAndWeight {
            pace: pace::read(&store, today)?.into(),
            sum: question::sum(&store, today)?.map(Into::into),
            trend_kg: plan::setup(&store, today)?.trend_kg,
            targets,
        })
    }

    /// The week of `day`, or the one to open with.
    pub fn food_week(&self, day: Option<Date>, today: Date) -> Result<FoodWeek, BridgeError> {
        let store = self.adapted(today)?;
        let day = match day {
            Some(day) => day,
            None => week::opening(&store, today)?,
        };
        Ok(week::read(&store, day, today)?.into())
    }

    /// The latest first.
    pub fn target_changes(&self, today: Date) -> Result<Vec<TargetChange>, BridgeError> {
        Ok(into_all(question::changes(&self.store(), today)?))
    }

    pub fn food_questions(&self, today: Date) -> Result<FoodQuestions, BridgeError> {
        let store = self.adapted(today)?;
        let (proposal, training_suggestion) = questions(&store, today)?;
        let numbers = if proposal.is_some() {
            question::open(&store, today)?
        } else {
            None
        };
        Ok(FoodQuestions {
            proposal,
            numbers: numbers.map(Into::into),
            training_suggestion,
        })
    }

    pub fn goal_preview(
        &self,
        choice: TargetChoice,
        today: Date,
    ) -> Result<GoalPreview, BridgeError> {
        let store = self.store();
        let outlook = plan::preview(&store, today, choice.into())?;
        let change = plan::difference(&store, today, &outlook)?;
        Ok(GoalPreview {
            change: change.map(|[kcal, protein, carbs, fat]| TargetDifference {
                kcal,
                protein,
                carbs,
                fat,
            }),
            outlook: outlook.into(),
        })
    }
}

same_variants!(Direction => PaceDirection: Losing Holding Gaining);
same_variants!(Verdict => PaceVerdict: AsPlanned Slower Faster Away);
same_variants!(Answer => TargetAnswer: Accepted Kept);
same_variants!(week::State => FoodWeekState: Counted Today NotLogged LeftOut Future);

impl From<Course> for WeightPace {
    fn from(course: Course) -> Self {
        Self {
            state: match (course.pace, course.direction) {
                (Pace::Known(kg), Some(direction)) => PaceState::Known {
                    kg,
                    direction: direction.into(),
                },
                (Pace::Early { days }, _) => PaceState::Early {
                    days,
                    needed: pace::LEAST_DAYS,
                },
                _ => PaceState::Paused,
            },
            goal_kg: course.goal_kg,
            verdict: course.verdict.map(Into::into),
            bar: course.bar.map(|(filled, goal)| PaceBar { filled, goal }),
        }
    }
}

impl From<question::Sum> for TargetSum {
    fn from(sum: question::Sum) -> Self {
        Self {
            burned: sum.burned,
            origin: sum.origin.into(),
            for_goal: sum.for_goal,
            kcal: sum.kcal,
            limit: sum.limit.map(Into::into),
            since: sum.since.map(Into::into),
            latest: sum.latest.map(Into::into),
        }
    }
}

impl From<Change> for TargetChange {
    fn from(change: Change) -> Self {
        match change {
            Change::Asked(question) => Self::Asked {
                question: question.into(),
            },
            Change::Set(set) => Self::Set {
                day: set.day,
                kcal: set.kcal,
                change: set.change,
                cause: match set.cause {
                    Cause::First(origin) => TargetCause::First {
                        origin: origin.into(),
                    },
                    Cause::Goal => TargetCause::Goal,
                    Cause::Typed => TargetCause::Typed,
                    Cause::Unknown => TargetCause::Unknown,
                },
                burned: set.burned,
                for_goal: set.for_goal,
                limit: set.limit.map(Into::into),
            },
        }
    }
}

impl From<question::Question> for TargetQuestion {
    fn from(question: question::Question) -> Self {
        Self {
            day: question.answered.unwrap_or(question.monday),
            change: question.change(),
            for_goal: question.for_goal(),
            kcal: question.kcal,
            kcal_before: question.kcal_before,
            eaten: question.eaten,
            weekly_kg: question.weekly_kg,
            goal_kg: question.goal_kg,
            burned: question.burned,
            burned_before: question.burned_before,
            counted: question.counted,
            days: question.days,
            limit: question.limit.map(Into::into),
            reason: question.reason.into(),
            answer: question.answer.map(Into::into),
        }
    }
}

impl From<week::Week> for FoodWeek {
    fn from(week: week::Week) -> Self {
        Self {
            start: week.days[0].day,
            end: week.days[6].day,
            days: into_all(week.days.into()),
            eaten: week.eaten,
            target: week.target,
            counted: week.counted,
            weight: week.weight.map(Into::into),
            has_previous: week.has_previous,
            has_next: week.has_next,
        }
    }
}

impl From<week::Day> for FoodWeekDay {
    fn from(day: week::Day) -> Self {
        Self {
            day: day.day,
            state: day.state.into(),
            eaten: day.eaten,
            target: day.target,
            training: day.training,
            height: day.column.eaten,
            over: day.column.over,
            target_at: day.column.target,
        }
    }
}

impl From<week::Weight> for WeekWeight {
    fn from(weight: week::Weight) -> Self {
        Self {
            weigh_ins: weight.weigh_ins.into(),
            trend: weight.trend.into(),
            goal: weight.goal.map_or(Vec::new(), |(from, to)| vec![from, to]),
            kg: weight.kg,
            change: weight.change,
            low: weight.low,
            high: weight.high,
        }
    }
}
