//! What Hugin knows, as the caller hands it over: what other modules return, without anything that
//! names a place or a food. Times are in minutes, distances and climbing in metres.

use hugin_store::{Store, metric};
use jiff::civil::{Date, DateTime, Weekday};

use crate::CoachError;

/// What goes with a question.
#[derive(Debug, Clone)]
pub struct Facts {
    pub now: DateTime,
    /// The weeks from [`crate::first_day`] on, those of the plan to its end, and the days until
    /// today.
    pub past: Past,
    pub dates: Vec<KeyDate>,
    /// Those that weeks can be filled from.
    pub typical_weeks: Vec<TypicalWeek>,
    /// None if the plan does not have this week.
    pub adapting: Option<Adapting>,
    pub load: Option<Load>,
    pub goal: Option<Goal>,
    pub training_calories: Option<TrainingCalories>,
    pub to_avoid: Vec<ToAvoid>,
}

/// A period, with the whole weeks it is in.
#[derive(Debug, Clone, Default)]
pub struct Past {
    pub weeks: Vec<WeekFacts>,
    pub days: Vec<Day>,
    pub weight: Option<WeightTrend>,
}

/// One Monday to Sunday, in the plan or not.
#[derive(Debug, Clone)]
pub struct WeekFacts {
    pub monday: Date,
    pub phase: Option<String>,
    pub note: Option<String>,
    pub is_key: bool,
    pub is_lighter: bool,
    /// The name of the one it is filled from.
    pub typical_week: Option<String>,
    /// None outside the plan.
    pub totals: Option<Totals>,
    /// None if nothing is known of the week.
    pub done: Option<Done>,
    pub easy_share: Option<EasyShare>,
    pub hints: Vec<Hint>,
    /// In order.
    pub workouts: Vec<Workout>,
    /// What was done beside the plan, in order.
    pub extra: Vec<Activity>,
}

/// What was done in a week. Each is None if it is not known.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Done {
    /// On foot.
    pub minutes: Option<u32>,
    /// On foot.
    pub distance: Option<u32>,
    pub climb: Option<u32>,
    /// Garmin's training load.
    pub load: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Totals {
    /// Whether anything is known of what was done.
    pub is_known: bool,
    pub minutes: Progress,
    pub climb: Progress,
    pub longest: Progress,
    pub distance: Progress,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress {
    pub target: Option<u32>,
    pub done: Option<u32>,
    pub planned: u32,
    /// How much more than the target both are together, less below 0. None if it fits, is over or
    /// was never to fit.
    pub off: Option<i32>,
    /// Whether something that is planned has no value, so that it is more than it says.
    pub lacks_planned: bool,
    /// The same for something that is done, also if nothing of it has one.
    pub lacks_done: bool,
}

impl Progress {
    pub(crate) fn lacks_some(&self) -> bool {
        self.lacks_planned || self.lacks_done
    }
}

/// In whole percent of the time on foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EasyShare {
    pub easy: f64,
    pub medium: f64,
    pub hard: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hint {
    MoreMinutes { percent: u32 },
    MoreClimb { percent: u32 },
    NoLighterWeek { weeks: u32 },
}

/// How this week makes up for its missed easy workouts.
#[derive(Debug, Clone, Default)]
pub struct Adapting {
    /// Those that are made up for, with what is missing of each.
    pub missed: Vec<(Date, Amount)>,
    /// What the workouts still to come and those done meanwhile got for them.
    pub added: Amount,
    /// What does not fit in the week.
    pub left_out: Amount,
    /// Why nothing more is added right now.
    pub held_back: Vec<HoldBack>,
    /// The user wants the week as it was planned, or made it smaller.
    pub is_put_back: bool,
    /// Today is on time off, and nothing is caught up until that is over.
    pub is_off: bool,
    /// The last signal of a morning, with its day.
    pub signal: Option<(Level, Date)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Amount {
    pub minutes: u32,
    pub climb: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldBack {
    Signal,
    Pain,
    LoadTooFast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Run,
    Hike,
    Touring,
    Bike,
    Strength,
    Race,
    Rest,
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sizes {
    pub minutes: Option<u32>,
    pub distance: Option<u32>,
    pub climb: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Workout {
    pub day: Date,
    pub kind: Kind,
    pub is_hard: bool,
    pub sizes: Sizes,
    pub note: Option<String>,
    /// Hard and the sizes as it was planned, if it was adapted or made easier since.
    pub planned: Option<(bool, Sizes)>,
    /// Whether filling its week leaves it as it is.
    pub is_by_hand: bool,
    /// None for a rest.
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone)]
pub struct TypicalWeek {
    pub name: String,
    /// It fills the weeks that name no other one.
    pub is_usual: bool,
    /// In order.
    pub workouts: Vec<TypicalWorkout>,
}

#[derive(Debug, Clone)]
pub struct TypicalWorkout {
    pub weekday: Weekday,
    pub kind: Kind,
    pub is_hard: bool,
    /// It takes the longest day of the week.
    pub is_long: bool,
    pub sizes: Sizes,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Ahead,
    Waiting,
    Unknown,
    NotDone,
    /// The user chose to rest after a bad morning.
    Skipped,
    Done {
        /// None if it is only marked as done.
        activity: Option<Activity>,
        is_shorter: bool,
        is_faster: bool,
    },
}

#[derive(Debug, Clone)]
pub struct Activity {
    pub day: Date,
    /// As Garmin names its type, never the title, which can name a place.
    pub sport: Option<String>,
    pub kind: Kind,
    /// Garmin's training load.
    pub load: Option<f64>,
    pub sizes: Sizes,
}

#[derive(Debug, Clone)]
pub struct KeyDate {
    pub name: String,
    pub first_day: Date,
    pub last_day: Date,
    pub kind: Aim,
    /// None for all but a race, which also is the workout of its first day.
    pub sport: Option<Kind>,
    pub sizes: Sizes,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Race,
    NoRunning,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    /// The last 7 days against the weekly average of the last 28.
    pub ratio: f64,
    pub growth: Growth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    Steady,
    Rising,
    TooFast,
}

/// The goal for calories.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goal {
    /// In percent of the weight, below 0 to lose.
    pub weekly_percent: f64,
    /// The mean of the week.
    pub kcal: u32,
    pub expenditure: f64,
}

/// What the days of this week have more or fewer for training.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainingCalories {
    /// Else nobody answered yet whether calories should follow training.
    pub follows: bool,
    /// Those that have any, below 0 for fewer.
    pub days: Vec<(Date, i32)>,
}

/// One value a day from `start` on.
#[derive(Debug, Clone)]
pub struct WeightTrend {
    pub start: Date,
    pub values: Vec<f64>,
    /// The day of the last entry: later values only repeat its own.
    pub last_entry: Date,
    pub weekly_change: Option<f64>,
}

impl WeightTrend {
    pub(crate) fn on(&self, day: Date) -> Option<f64> {
        if day > self.last_entry {
            return None;
        }
        let index = (day - self.start).get_days();
        self.values.get(usize::try_from(index).ok()?).copied()
    }
}

/// What a day has besides its training. The values of the watch come from the store.
#[derive(Debug, Clone)]
pub struct Day {
    pub day: Date,
    pub morning: Option<CheckIn>,
    pub evening: Option<CheckIn>,
    pub signal: Option<Level>,
    /// None without a food entry.
    pub kcal: Option<f64>,
    pub kcal_target: Option<u32>,
    /// Whether the user said that the food log lacks something.
    pub is_log_incomplete: bool,
    pub is_fasted: bool,
    pub habits: Vec<Habit>,
    /// Habits to avoid for which the day counts, whether they happened or not.
    pub marks: Vec<Mark>,
}

#[derive(Debug, Clone, Default)]
pub struct CheckIn {
    /// 1 to 5.
    pub rating: Option<u8>,
    pub pain: Option<Pain>,
    /// Of the body.
    pub place: Option<String>,
    pub tags: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pain {
    None,
    Minor,
    Noticeable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Green,
    Amber,
    Red,
}

/// A habit on a day that counted for it.
#[derive(Debug, Clone)]
pub struct Habit {
    pub id: String,
    pub name: String,
    pub is_done: bool,
    /// How often a week, if any day will do.
    pub times_a_week: Option<u32>,
}

/// How often a habit to avoid happened on a day.
#[derive(Debug, Clone)]
pub struct Mark {
    pub id: String,
    pub name: String,
    pub times: u32,
}

/// A habit to avoid, as it stands today.
#[derive(Debug, Clone)]
pub struct ToAvoid {
    pub name: String,
    pub goal: AvoidGoal,
    pub this_week: AvoidWeek,
    /// How many weeks in a row reached the goal.
    pub streak: u32,
    /// The days since it last happened. None if it never did.
    pub days_since: Option<u32>,
}

/// Of a week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvoidGoal {
    /// At least this many days without it.
    FreeDays(u32),
    /// At most this many times.
    AtMost(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvoidWeek {
    /// The days with it, or the times, up to today and as many as the goal allows.
    Used { used: u32, limit: u32 },
    /// Days without it up to today, in a week that does not have to reach the goal.
    Free(u32),
}

/// What the watch says of a day.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Watch {
    pub sleep_minutes: Option<f64>,
    pub sleep_score: Option<f64>,
    pub hrv: Option<f64>,
    pub hrv_low: Option<f64>,
    pub hrv_high: Option<f64>,
    pub resting_heart_rate: Option<f64>,
}

/// One value of a [`Watch`].
type Field = fn(&mut Watch) -> &mut Option<f64>;

impl Watch {
    /// Of each of `days`.
    pub fn of(store: &Store, days: &[Day]) -> Result<Vec<Self>, CoachError> {
        let mut all = vec![Self::default(); days.len()];
        let (Some(first), Some(last)) = (days.first(), days.last()) else {
            return Ok(all);
        };
        let fields: [(&str, Field); 6] = [
            (metric::SLEEP_MINUTES, |w| &mut w.sleep_minutes),
            (metric::SLEEP_SCORE, |w| &mut w.sleep_score),
            (metric::HRV, |w| &mut w.hrv),
            (metric::HRV_LOW, |w| &mut w.hrv_low),
            (metric::HRV_HIGH, |w| &mut w.hrv_high),
            (metric::RESTING_HEART_RATE, |w| &mut w.resting_heart_rate),
        ];
        for (key, field) in fields {
            for (day, value) in metric::days(store.conn(), key, first.day, last.day)? {
                let index = days.iter().position(|other| other.day == day);
                if let Some(watch) = index.and_then(|index| all.get_mut(index)) {
                    *field(watch) = Some(value);
                }
            }
        }
        Ok(all)
    }
}
