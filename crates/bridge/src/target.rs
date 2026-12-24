//! The targets on Food and Today, the targets screen, and which days they are learned from.

use hugin_nutrition::days::{self, Mark};
use hugin_nutrition::expenditure::{self, Hold, Origin};
use hugin_nutrition::plan::{self, TargetError};
use hugin_nutrition::target::{self, Choice, Goal};
use hugin_store::Store;
use jiff::civil::{Date, Weekday};
use uuid::Uuid;

use crate::food::MacroShares;
use crate::training_calories::{self, TrainingDay};
use crate::weight::ChartLine;
use crate::{BridgeError, Hugin, now};

/// The target of a day beside what was eaten.
#[derive(uniffi::Record)]
pub struct DayTarget {
    pub kcal: u32,
    /// Below 0 when more was eaten.
    pub left: i32,
    /// How much of the target is eaten, from 0 to 1.
    pub share: f64,
    /// How many of the kcal are for training: "+600 for training". Below 0 for fewer, 0 for none.
    pub training: i32,
    pub protein: MacroTarget,
    pub carbs: MacroTarget,
    pub fat: MacroTarget,
}

#[derive(uniffi::Record)]
pub struct MacroTarget {
    pub grams: u32,
    pub share: f64,
}

#[derive(uniffi::Enum)]
pub enum TargetGoal {
    Lose,
    Hold,
    Gain,
}

/// What the user chooses. The sheets change it with [`step_target`], [`aim_target`] and
/// [`toggle_higher_day`].
#[derive(uniffi::Record)]
pub struct TargetChoice {
    pub goal: TargetGoal,
    /// 0 to hold.
    pub weekly_percent: f64,
    /// In kcal.
    pub floor: u32,
    pub protein_per_kg: f64,
    pub fat_percent: u32,
    pub higher_days: Vec<Weekday>,
    pub higher_percent: u32,
}

#[derive(uniffi::Enum)]
pub enum TargetNumber {
    WeeklyPercent,
    Floor,
    ProteinPerKg,
    FatPercent,
    HigherPercent,
}

/// Why a target is not what the goal asks for.
#[derive(uniffi::Enum)]
pub enum TargetLimit {
    WeeklyLoss,
    Share,
    Floor,
}

/// What a choice leads to.
#[derive(uniffi::Record)]
pub struct TargetOutlook {
    /// The mean of the week.
    pub kcal: u32,
    pub protein: u32,
    pub carbs: u32,
    pub fat: u32,
    pub shares: MacroShares,
    pub limit: Option<TargetLimit>,
    /// What the goal means at the weight of today, below 0 for a loss.
    pub goal_kg: f64,
    /// Whether the target clearly leads to another change than the goal, `weekly_kg`.
    pub is_off_goal: bool,
    /// Below 0 for a loss.
    pub weekly_kg: f64,
    /// The protein that was chosen, if it does not fit.
    pub protein_chosen: Option<u32>,
    /// The same for the fat.
    pub fat_given_up: Option<FatGivenUp>,
    /// How much more the higher days get in percent, if the floor allows less than chosen.
    pub higher_limit: Option<u32>,
    /// From Monday on.
    pub week: Vec<TargetWeekday>,
}

#[derive(uniffi::Record)]
pub struct FatGivenUp {
    pub chosen: u32,
    pub reason: FatReason,
}

/// Why the fat is not what was chosen.
#[derive(uniffi::Enum)]
pub enum FatReason {
    /// It is more: the least for the weight.
    Least,
    /// It is more, but the calories do not allow the least for the weight.
    BelowLeast,
    /// The calories do not allow more.
    Calories,
}

#[derive(uniffi::Record)]
pub struct TargetWeekday {
    pub day: Weekday,
    pub kcal: u32,
    pub is_higher: bool,
}

#[derive(uniffi::Enum)]
pub enum ExpenditureOrigin {
    Garmin,
    Typed,
    Learned,
}

/// How the learning of the expenditure goes.
#[derive(uniffi::Enum)]
pub enum LearningState {
    Ready,
    NeverWeighed,
    NoRecentWeight,
    FewDays { counted: u32, needed: u32 },
    ShortWindow { days: u32, needed: u32 },
    FewRecentDays { counted: u32, needed: u32 },
}

#[derive(uniffi::Record)]
pub struct ExpenditureCourse {
    pub start: Date,
    pub line: ChartLine,
}

#[derive(uniffi::Record)]
pub struct TargetStart {
    pub kcal: f64,
    pub origin: ExpenditureOrigin,
}

#[derive(uniffi::Enum)]
pub enum TargetsScreen {
    /// Before the first goal, with what it needs.
    Setup {
        trend_kg: Option<f64>,
        expenditure: Option<TargetStart>,
        choice: TargetChoice,
    },
    Targets {
        choice: TargetChoice,
        outlook: Box<TargetOutlook>,
        expenditure: TargetStart,
        course: ExpenditureCourse,
        learning: LearningState,
        /// Whether water weight can still shift the expenditure.
        is_goal_new: bool,
        /// The outlook is that of the target before it.
        proposal: Option<TargetProposal>,
        /// With the question whether calories should follow training, once there is no proposal and
        /// until it is answered.
        training_suggestion: Vec<TrainingDay>,
        /// The answer, which is the switch.
        follows_training: Option<bool>,
        /// The days of this week that follow it.
        training_week: Vec<TrainingDay>,
    },
}

#[derive(uniffi::Enum)]
pub enum ProposalReason {
    BurnsLess,
    BurnsMore,
    Weight,
}

#[derive(uniffi::Record)]
pub struct TargetProposal {
    /// The day it is shown on, by which it is answered.
    pub day: Date,
    pub kcal: u32,
    pub kcal_before: u32,
    /// Below 0 when the new one is less.
    pub change: i32,
    /// Whether they are the mean of a week with higher days.
    pub is_mean: bool,
    pub reason: ProposalReason,
    pub limit: Option<TargetLimit>,
}

/// What the user said about a day of the food log.
#[derive(uniffi::Enum)]
pub enum DayMark {
    Incomplete,
    Fasted,
    /// Also takes the others back.
    Complete,
}

/// A day to ask about whether everything was logged.
#[derive(uniffi::Record)]
pub struct DayDoubt {
    pub day: Date,
    pub kcal: f64,
}

/// The choice with the next value of a number, None past its last one.
#[uniffi::export]
pub fn step_target(choice: TargetChoice, number: TargetNumber, up: bool) -> Option<TargetChoice> {
    Choice::from(choice)
        .stepped(number.into(), up)
        .map(Into::into)
}

/// The choice with another goal, at its default rate.
#[uniffi::export]
pub fn aim_target(choice: TargetChoice, goal: TargetGoal) -> TargetChoice {
    let goal = match goal {
        TargetGoal::Lose => Goal::LOSE_DEFAULT,
        TargetGoal::Hold => Goal::Hold,
        TargetGoal::Gain => Goal::GAIN_DEFAULT,
    };
    Choice {
        goal,
        ..choice.into()
    }
    .into()
}

/// The choice with `day` as a higher day or no longer one, None if there are too many.
#[uniffi::export]
pub fn toggle_higher_day(choice: TargetChoice, day: Weekday) -> Option<TargetChoice> {
    Choice::from(choice).toggled(day).map(Into::into)
}

#[uniffi::export]
impl Hugin {
    /// Checks the expenditure for the Mondays since the last time. Called when the app opens and
    /// when a new day begins, before a screen reads.
    pub fn begin_day(&self, today: Date) -> Result<(), BridgeError> {
        begin_day(&self.store(), today)
    }

    pub fn targets_screen(&self, today: Date) -> Result<TargetsScreen, BridgeError> {
        let store = self.adapted(today)?;
        if let Some(screen) = plan::screen(&store, today)? {
            return targets(&store, today, screen);
        }
        let setup = plan::setup(&store, today)?;
        Ok(TargetsScreen::Setup {
            trend_kg: setup.trend_kg,
            expenditure: setup.expenditure.map(Into::into),
            choice: Choice::new(Goal::LOSE_DEFAULT).into(),
        })
    }

    /// What `choose_target` would lead to.
    pub fn target_preview(
        &self,
        choice: TargetChoice,
        today: Date,
    ) -> Result<TargetOutlook, BridgeError> {
        Ok(plan::preview(&self.store(), today, choice.into())?.into())
    }

    pub fn choose_target(&self, choice: TargetChoice, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(plan::choose(
            &store,
            Uuid::now_v7,
            now(),
            today,
            choice.into(),
        )?)
    }

    pub fn set_expenditure(&self, kcal: f64, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(plan::set_expenditure(
            &store,
            Uuid::now_v7,
            now(),
            today,
            kcal,
        )?)
    }

    /// `day` is that of the proposal.
    pub fn accept_target(&self, day: Date) -> Result<(), BridgeError> {
        Ok(plan::accept(&self.store(), Uuid::now_v7(), now(), day)?)
    }

    pub fn keep_target(&self, day: Date) -> Result<(), BridgeError> {
        Ok(plan::keep(&self.store(), now(), day)?)
    }

    pub fn mark_day(&self, day: Date, mark: DayMark, today: Date) -> Result<(), BridgeError> {
        let (store, id) = (self.store(), Uuid::now_v7());
        Ok(days::mark(&store, id, now(), today, day, mark.into())?)
    }
}

pub(crate) fn begin_day(store: &Store, today: Date) -> Result<(), BridgeError> {
    Ok(expenditure::catch_up(store, Uuid::now_v7, now(), today)?)
}

/// The questions about calories, one at a time: the training one waits for the proposal.
pub(crate) fn questions(
    store: &Store,
    today: Date,
) -> Result<(Option<TargetProposal>, Vec<TrainingDay>), BridgeError> {
    let proposal = proposal(store, today)?;
    let suggestion = if proposal.is_none() {
        training_calories::suggestion(store, today)?
    } else {
        Vec::new()
    };
    Ok((proposal, suggestion))
}

fn proposal(store: &Store, today: Date) -> Result<Option<TargetProposal>, BridgeError> {
    let proposal = plan::proposal(store, today)?;
    Ok(proposal.map(|proposal| TargetProposal {
        day: today,
        kcal: proposal.kcal,
        kcal_before: proposal.kcal_before,
        change: proposal.change,
        is_mean: proposal.is_mean,
        reason: proposal.reason.into(),
        limit: proposal.limit.map(Into::into),
    }))
}

impl From<TargetError> for BridgeError {
    fn from(e: TargetError) -> Self {
        match e {
            TargetError::Sqlite(e) => Self::Store(e.to_string()),
            TargetError::Store(e) => Self::Store(e.to_string()),
            TargetError::Food(e) => e.into(),
            TargetError::Weight(e) => e.into(),
            TargetError::NoWeight => Self::TargetWithoutWeight,
            TargetError::NoExpenditure => Self::TargetWithoutExpenditure,
            TargetError::OutOfRange => Self::ExpenditureOutOfRange {
                low: *expenditure::KCAL.start(),
                high: *expenditure::KCAL.end(),
            },
            TargetError::FutureDay => Self::FutureDay,
        }
    }
}

impl From<plan::Day> for DayTarget {
    fn from(day: plan::Day) -> Self {
        let [protein, carbs, fat] = day.macro_shares;
        let of = |grams, share| MacroTarget { grams, share };
        Self {
            kcal: day.target.kcal,
            left: day.left,
            share: day.share,
            training: day.target.training,
            protein: of(day.target.protein, protein),
            carbs: of(day.target.carbs, carbs),
            fat: of(day.target.fat, fat),
        }
    }
}

/// With its weekly percent, 0 to hold.
pub(crate) fn goal(goal: Goal) -> (TargetGoal, f64) {
    match goal {
        Goal::Lose(percent) => (TargetGoal::Lose, percent),
        Goal::Hold => (TargetGoal::Hold, 0.0),
        Goal::Gain(percent) => (TargetGoal::Gain, percent),
    }
}

impl From<Choice> for TargetChoice {
    fn from(choice: Choice) -> Self {
        let (goal, weekly_percent) = goal(choice.goal);
        Self {
            goal,
            weekly_percent,
            floor: choice.floor,
            protein_per_kg: choice.protein_per_kg,
            fat_percent: choice.fat_percent,
            higher_days: choice.higher_days,
            higher_percent: choice.higher_percent,
        }
    }
}

impl From<TargetChoice> for Choice {
    fn from(choice: TargetChoice) -> Self {
        Self {
            goal: match choice.goal {
                TargetGoal::Lose => Goal::Lose(choice.weekly_percent),
                TargetGoal::Hold => Goal::Hold,
                TargetGoal::Gain => Goal::Gain(choice.weekly_percent),
            },
            floor: choice.floor,
            protein_per_kg: choice.protein_per_kg,
            fat_percent: choice.fat_percent,
            higher_days: choice.higher_days,
            higher_percent: choice.higher_percent,
        }
    }
}

same_variants!(TargetNumber => target::Number:
    WeeklyPercent Floor ProteinPerKg FatPercent HigherPercent);
same_variants!(target::FatReason => FatReason: Least BelowLeast Calories);
same_variants!(target::Limit => TargetLimit: WeeklyLoss Share Floor);

impl From<plan::Outlook> for TargetOutlook {
    fn from(outlook: plan::Outlook) -> Self {
        let weekday = |(day, target): (Weekday, target::Target)| TargetWeekday {
            day,
            kcal: target.kcal,
            is_higher: target.is_higher,
        };
        let fat_given_up = |(chosen, reason): (u32, target::FatReason)| FatGivenUp {
            chosen,
            reason: reason.into(),
        };
        Self {
            kcal: outlook.mean.kcal,
            protein: outlook.mean.protein,
            carbs: outlook.mean.carbs,
            fat: outlook.mean.fat,
            shares: outlook.mean.shares().into(),
            limit: outlook.limit.map(Into::into),
            goal_kg: outlook.goal_kg,
            is_off_goal: outlook.is_off_goal,
            weekly_kg: outlook.weekly_kg,
            protein_chosen: outlook.given_up.protein,
            fat_given_up: outlook.given_up.fat.map(fat_given_up),
            higher_limit: outlook.higher_limit,
            week: outlook.week.into_iter().map(weekday).collect(),
        }
    }
}

fn targets(store: &Store, today: Date, screen: plan::Screen) -> Result<TargetsScreen, BridgeError> {
    let expenditure = screen.expenditure;
    let (proposal, training_suggestion) = questions(store, today)?;
    Ok(TargetsScreen::Targets {
        choice: screen.choice.into(),
        outlook: Box::new(screen.outlook.into()),
        expenditure: (expenditure.kcal, expenditure.origin).into(),
        course: ExpenditureCourse {
            start: screen.chart.start,
            line: ChartLine {
                values: screen.chart.values,
                low: screen.chart.low,
                high: screen.chart.high,
            },
        },
        learning: screen.hold.into(),
        is_goal_new: screen.is_goal_new,
        proposal,
        training_suggestion,
        follows_training: hugin_nutrition::training::follows(store)?,
        training_week: training_calories::week(store, today)?,
    })
}

impl From<(f64, Origin)> for TargetStart {
    fn from((kcal, origin): (f64, Origin)) -> Self {
        Self {
            kcal,
            origin: match origin {
                Origin::Garmin => ExpenditureOrigin::Garmin,
                Origin::Typed => ExpenditureOrigin::Typed,
                Origin::Learned => ExpenditureOrigin::Learned,
            },
        }
    }
}

impl From<Option<Hold>> for LearningState {
    fn from(hold: Option<Hold>) -> Self {
        match hold {
            None => Self::Ready,
            Some(Hold::NeverWeighed) => Self::NeverWeighed,
            Some(Hold::NoWeight) => Self::NoRecentWeight,
            Some(Hold::FewDays { counted, needed }) => Self::FewDays { counted, needed },
            Some(Hold::ShortWindow { days, needed }) => Self::ShortWindow { days, needed },
            Some(Hold::FewRecentDays { counted, needed }) => {
                Self::FewRecentDays { counted, needed }
            }
        }
    }
}

same_variants!(plan::Reason => ProposalReason: BurnsLess BurnsMore Weight);
same_variants!(Mark => DayMark: Incomplete Fasted Complete);
same_variants!(DayMark => Mark: Incomplete Fasted Complete);

impl From<days::Doubt> for DayDoubt {
    fn from(doubt: days::Doubt) -> Self {
        Self {
            day: doubt.day,
            kcal: doubt.kcal,
        }
    }
}
