//! Habits on Today, the habits screen, a habit's own sheet and its form.

use hugin_garmin as garmin;
use hugin_habits::{self as habits, HabitError, Weekdays};
use jiff::civil::{Date, Weekday};
use uuid::Uuid;

use crate::health::Sport;
use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct HabitsCard {
    pub day: Date,
    /// Due or done today, and one whose timer runs.
    pub habits: Vec<HabitRow>,
    pub avoid: Vec<HabitToAvoid>,
    /// Whether to say that nothing is due.
    pub none_due: bool,
    pub done: u32,
    /// How many are due or done.
    pub total: u32,
    /// Whether there is any habit that is not archived.
    pub any: bool,
}

#[derive(uniffi::Record)]
pub struct HabitsDay {
    pub day: Date,
    /// False for a future day.
    pub can_tick: bool,
    /// Due or done.
    pub due: Vec<HabitRow>,
    pub not_due: Vec<HabitRow>,
    pub avoid: Vec<HabitToAvoid>,
    /// Whether to say that nothing is due.
    pub none_due: bool,
    /// Whether there is any habit, archived ones too.
    pub any: bool,
    pub archived: Vec<ListedHabit>,
    /// Whether there is more than one habit to order.
    pub can_order: bool,
}

#[derive(uniffi::Record)]
pub struct HabitRow {
    pub id: String,
    pub name: String,
    pub icon: HabitIcon,
    pub done: bool,
    pub skipped: bool,
    pub schedule: HabitSchedule,
    /// Shown in place of the schedule.
    pub amount: Option<HabitAmount>,
    pub origin: HabitOrigin,
    /// None by hand.
    pub source: Option<HabitSource>,
    /// The length of the progress bar, 0 to 1. None without a bar.
    pub share: Option<f64>,
    /// The last seven days up to today, whatever the day of the row.
    pub dots: Vec<HabitDot>,
    pub progress: HabitProgress,
    /// Whether a timer can be started: only for today.
    pub can_start_timer: bool,
    /// Whether one can be added: to a counted habit Garmin does not fill, up to today.
    pub can_add_one: bool,
}

/// A habit to avoid, on a day.
#[derive(uniffi::Record)]
pub struct HabitToAvoid {
    pub id: String,
    pub name: String,
    pub icon: HabitIcon,
    pub skipped: bool,
    pub state: AvoidState,
    /// The last seven days up to today, whatever the day of the row.
    pub dots: Vec<HabitDot>,
    /// Up to today.
    pub streak: HabitStreak,
}

#[derive(uniffi::Record)]
pub struct AvoidState {
    pub goal: HabitGoal,
    /// How often it happened on the day.
    pub times: u32,
    /// The week of the day.
    pub week: AvoidWeek,
    /// None if it never happened.
    pub days_since: Option<u32>,
}

/// What a week has to keep to.
#[derive(uniffi::Enum)]
pub enum HabitGoal {
    FreeDays { days: u32 },
    AtMost { times: u32 },
}

/// See [`habits::AvoidWeek`].
#[derive(uniffi::Enum)]
pub enum AvoidWeek {
    Free { days: u32, spare: Option<u32> },
    Short { days: u32, goal: u32, over: bool },
    Times { times: u32, limit: u32 },
}

#[derive(uniffi::Enum)]
pub enum HabitDot {
    Done,
    /// Due and not done: missed or still open.
    Ring,
    /// Not due, skipped, or free of what is to be avoided.
    Track,
    /// What is to be avoided happened.
    Happened,
}

/// What stands next to the dots.
#[derive(uniffi::Enum)]
pub enum HabitProgress {
    Streak { streak: HabitStreak },
    Percent { percent: u32 },
    Week { done: u32, times: u32 },
}

#[derive(uniffi::Enum)]
pub enum HabitStreak {
    Days { count: u32 },
    Weeks { count: u32 },
}

#[derive(uniffi::Record)]
pub struct HabitAmount {
    pub amount: u32,
    pub kind: HabitKind,
}

/// Where the amount of a day comes from.
#[derive(uniffi::Enum)]
pub enum HabitOrigin {
    /// Garmin has no part in this day.
    Hand,
    /// By hand, in place of what Garmin says.
    HandOverGarmin,
    /// `so_far` until a sync after the day has completed it.
    Garmin { so_far: bool },
}

/// A habit where only its name counts.
#[derive(uniffi::Record)]
pub struct ListedHabit {
    pub id: String,
    pub name: String,
    pub icon: HabitIcon,
}

/// A day of the week strip.
#[derive(uniffi::Record)]
pub struct HabitWeekDay {
    pub day: Date,
    pub done: u32,
    pub total: u32,
    /// The filled part of the ring, 0 to 1.
    pub share: f64,
    pub is_future: bool,
}

#[derive(uniffi::Record)]
pub struct HabitSheet {
    pub day: Date,
    pub name: String,
    pub icon: HabitIcon,
    pub kind: HabitKind,
    pub schedule: HabitSchedule,
    pub amount: u32,
    /// What the amount is stepped as, None where a day has one or none.
    pub number: Option<HabitNumber>,
    pub done: bool,
    pub skipped: bool,
    pub origin: HabitOrigin,
    /// 0 to 1.
    pub share: f64,
    /// None for a habit to do.
    pub avoid: Option<AvoidState>,
    /// False for a future day.
    pub can_tick: bool,
    /// Only for today.
    pub can_start_timer: bool,
}

#[derive(uniffi::Record)]
pub struct HabitStreaks {
    pub current: HabitStreak,
    pub best: HabitStreak,
}

/// A day of the calendar.
#[derive(uniffi::Record)]
pub struct HabitCalendarDay {
    pub day: Date,
    pub state: HabitDayState,
}

#[derive(uniffi::Enum)]
pub enum HabitDayState {
    Done,
    PartlyDone,
    /// Due and still to be done, today or on a past day.
    Open,
    Missed,
    Skipped,
    NotDue,
    Future,
    /// What is to be avoided happened.
    Happened,
    Free,
    /// Before a habit to avoid was created or while it was archived.
    NotCounted,
}

#[derive(uniffi::Record)]
pub struct HabitDraft {
    pub name: String,
    pub icon: HabitIcon,
    /// With a source only its target is used.
    pub kind: HabitKind,
    pub schedule: HabitSchedule,
    /// None by hand.
    pub source: Option<HabitSource>,
}

/// What Garmin data fills a habit.
#[derive(uniffi::Enum)]
pub enum HabitSource {
    Steps,
    Sleep,
    IntensityMinutes,
    Floors,
    Workout {
        /// The key of a [`WorkoutType`], None for any.
        workout_type: Option<String>,
        /// The least one workout has to take.
        minutes: Option<u32>,
    },
}

#[derive(uniffi::Record)]
pub struct WorkoutType {
    pub key: String,
    pub sport: Sport,
    /// As in the list of activities, such as "Trail running".
    pub name: Option<String>,
}

#[derive(uniffi::Record)]
pub struct HabitForm {
    pub draft: HabitDraft,
    pub archived: bool,
}

#[derive(uniffi::Enum)]
pub enum HabitKind {
    YesNo,
    Count {
        target: u32,
        unit: String,
    },
    Timed {
        minutes: u32,
    },
    /// It has no schedule and no source.
    Avoid {
        goal: HabitGoal,
    },
}

#[derive(uniffi::Enum)]
pub enum HabitSchedule {
    Daily,
    /// From Monday on.
    Weekdays {
        days: Vec<Weekday>,
    },
    TimesAWeek {
        times: u32,
    },
    EveryDays {
        days: u32,
    },
}

#[derive(uniffi::Enum)]
pub enum HabitIcon {
    Check,
    Book,
    Run,
    Steps,
    Dumbbell,
    Heart,
    Moon,
    Water,
    Food,
    Cookie,
    Pencil,
    Music,
}

/// The numbers a habit takes, each with its own limits.
#[derive(uniffi::Enum)]
pub enum HabitNumber {
    CountTarget,
    CountAmount,
    MinutesTarget,
    MinutesAmount,
    StepsTarget,
    StepsAmount,
    SleepTarget,
    SleepAmount,
    IntensityTarget,
    IntensityAmount,
    WorkoutMinutes,
    TimesAWeek,
    EveryDays,
    FreeDays,
    AtMost,
}

/// The next number up or down, None past the limits. Reads no data, so screens call it directly.
#[uniffi::export]
pub fn step_habit_number(number: HabitNumber, value: u32, up: bool) -> Option<u32> {
    habits::Number::from(number).step(value, up)
}

/// The highest number allowed. Reads no data either.
#[uniffi::export]
pub fn max_habit_number(number: HabitNumber) -> u32 {
    habits::Number::from(number).max()
}

#[uniffi::export]
impl Hugin {
    pub fn habits_card(&self, today: Date) -> Result<HabitsCard, BridgeError> {
        let card = habits::card(&self.store(), today)?;
        Ok(HabitsCard {
            day: today,
            habits: rows(card.habits, today, today),
            none_due: card.none_due,
            avoid: card.avoid.into_iter().map(Into::into).collect(),
            done: card.done,
            total: card.total,
            any: card.any,
        })
    }

    pub fn habits_day(&self, day: Date, today: Date) -> Result<HabitsDay, BridgeError> {
        let habits = habits::day(&self.store(), day, today)?;
        Ok(HabitsDay {
            day,
            can_tick: day <= today,
            due: rows(habits.due, day, today),
            not_due: rows(habits.not_due, day, today),
            none_due: habits.none_due,
            any: habits.any,
            avoid: habits.avoid.into_iter().map(Into::into).collect(),
            archived: habits.archived.into_iter().map(Into::into).collect(),
            can_order: habits.can_order,
        })
    }

    /// Every habit that is not archived, in the order all lists keep.
    pub fn habit_order(&self, today: Date) -> Result<Vec<ListedHabit>, BridgeError> {
        let habits = habits::order(&self.store(), today)?;
        Ok(habits.into_iter().map(Into::into).collect())
    }

    /// The week `day` is in, Monday to Sunday.
    pub fn habits_week(&self, day: Date, today: Date) -> Result<Vec<HabitWeekDay>, BridgeError> {
        let week = habits::week(&self.store(), day, today)?;
        Ok(week
            .into_iter()
            .map(|d| HabitWeekDay {
                day: d.day,
                done: d.done,
                total: d.total,
                share: d.share,
                is_future: d.day > today,
            })
            .collect())
    }

    /// None once the habit is deleted.
    pub fn habit_sheet(
        &self,
        id: String,
        day: Date,
        today: Date,
    ) -> Result<Option<HabitSheet>, BridgeError> {
        let detail = habits::detail(&self.store(), &id, day, today)?;
        Ok(detail.map(|d| HabitSheet {
            day,
            name: d.name,
            icon: d.icon.into(),
            kind: d.kind.into(),
            schedule: d.schedule.into(),
            amount: d.amount,
            number: d.number.map(Into::into),
            done: d.done,
            skipped: d.skipped,
            origin: d.origin.into(),
            share: d.share,
            avoid: d.avoided.map(Into::into),
            can_tick: day <= today,
            can_start_timer: d.can_be_timed && day == today,
        }))
    }

    /// None once the habit is deleted.
    pub fn habit_streaks(
        &self,
        id: String,
        today: Date,
    ) -> Result<Option<HabitStreaks>, BridgeError> {
        let streaks = habits::streaks(&self.store(), &id, today)?;
        Ok(streaks.map(|s| HabitStreaks {
            current: s.current.into(),
            best: s.best.into(),
        }))
    }

    /// Every day of the month `day` is in, none once the habit is deleted.
    pub fn habit_month(
        &self,
        id: String,
        day: Date,
        today: Date,
    ) -> Result<Vec<HabitCalendarDay>, BridgeError> {
        let days = habits::month(&self.store(), &id, day, today)?;
        Ok(days
            .into_iter()
            .flatten()
            .map(|d| HabitCalendarDay {
                day: d.day,
                state: d.state.into(),
            })
            .collect())
    }

    /// None once the habit is deleted.
    pub fn habit_form(&self, id: String, today: Date) -> Result<Option<HabitForm>, BridgeError> {
        let form = habits::form(&self.store(), &id, today)?;
        Ok(form.map(|f| HabitForm {
            draft: f.draft.into(),
            archived: f.archived,
        }))
    }

    /// See [`habits::workout_types`].
    pub fn workout_types(&self, chosen: Option<String>) -> Result<Vec<WorkoutType>, BridgeError> {
        let types = habits::workout_types(&self.store(), chosen)?;
        Ok(types
            .into_iter()
            .map(|key| WorkoutType {
                sport: garmin::Sport::of(&key).into(),
                name: garmin::in_words(&key),
                key,
            })
            .collect())
    }

    /// `count_earlier` lets a source also fill the days before today.
    pub fn create_habit(
        &self,
        draft: HabitDraft,
        count_earlier: bool,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::create(
            &store,
            Uuid::now_v7,
            now(),
            today,
            draft.into(),
            count_earlier,
        )?)
    }

    pub fn update_habit(
        &self,
        id: String,
        draft: HabitDraft,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.store();
        let draft = draft.into();
        Ok(habits::update(
            &store,
            Uuid::now_v7,
            now(),
            today,
            &id,
            draft,
        )?)
    }

    pub fn archive_habit(&self, id: String, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::archive(&store, Uuid::now_v7, now(), today, &id)?)
    }

    pub fn restore_habit(&self, id: String, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::restore(&store, Uuid::now_v7, now(), today, &id)?)
    }

    /// Puts a habit right behind another one, or first.
    pub fn move_habit(&self, id: String, after: Option<String>) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::move_after(&store, now(), &id, after.as_deref())?)
    }

    pub fn delete_habit(&self, id: String) -> Result<(), BridgeError> {
        Ok(habits::delete(&self.store(), now(), &id)?)
    }

    /// Gives the day the full target if `done`, else takes that back or clears it.
    pub fn tick_habit(
        &self,
        id: String,
        day: Date,
        done: bool,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.store();
        if done {
            habits::complete(&store, Uuid::now_v7, now(), today, &id, day)?;
        } else {
            habits::clear(&store, Uuid::now_v7, now(), today, &id, day)?;
        }
        Ok(())
    }

    pub fn add_one_to_habit(&self, id: String, day: Date, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::add_one(
            &store,
            Uuid::now_v7,
            now(),
            today,
            &id,
            day,
        )?)
    }

    pub fn take_one_from_habit(
        &self,
        id: String,
        day: Date,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::take_one(
            &store,
            Uuid::now_v7,
            now(),
            today,
            &id,
            day,
        )?)
    }

    /// Drops what was entered by hand on a day Garmin fills.
    pub fn use_garmin_again(&self, id: String, day: Date) -> Result<(), BridgeError> {
        Ok(habits::use_garmin(&self.store(), now(), &id, day)?)
    }

    /// Makes the day ask for nothing, or takes that back.
    pub fn skip_habit(
        &self,
        id: String,
        day: Date,
        skipped: bool,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.store();
        if skipped {
            habits::skip(&store, Uuid::now_v7, now(), today, &id, day)?;
        } else {
            habits::unskip(&store, now(), &id, day)?;
        }
        Ok(())
    }

    pub fn set_habit_amount(
        &self,
        id: String,
        day: Date,
        amount: u32,
        today: Date,
    ) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::set_amount(
            &store,
            Uuid::now_v7,
            now(),
            today,
            &id,
            day,
            amount,
        )?)
    }
}

pub(crate) fn rows(rows: Vec<habits::Row>, day: Date, today: Date) -> Vec<HabitRow> {
    rows.into_iter().map(|r| row(r, day, today)).collect()
}

fn row(row: habits::Row, day: Date, today: Date) -> HabitRow {
    HabitRow {
        id: row.id,
        name: row.name,
        icon: row.icon.into(),
        done: row.done,
        skipped: row.skipped,
        schedule: row.schedule.into(),
        amount: row.amount.map(|a| HabitAmount {
            amount: a.amount,
            kind: a.kind.into(),
        }),
        origin: row.origin.into(),
        source: row.source.map(Into::into),
        share: row.share,
        dots: row.dots.into_iter().map(Into::into).collect(),
        progress: row.progress.into(),
        can_start_timer: row.can_be_timed && day == today,
        can_add_one: row.can_add_one && day <= today,
    }
}

impl From<HabitError> for BridgeError {
    fn from(e: HabitError) -> Self {
        match e {
            HabitError::Sqlite(e) => Self::Store(e.to_string()),
            HabitError::NameMissing => Self::HabitNameMissing,
            HabitError::UnitMissing => Self::HabitUnitMissing,
            HabitError::NoWeekday => Self::HabitNoWeekday,
            HabitError::OutOfRange { low, high } => Self::HabitNumberOutOfRange { low, high },
            HabitError::ScheduleOutOfRange { low, high } => {
                Self::HabitScheduleOutOfRange { low, high }
            }
            HabitError::FutureDay => Self::FutureDay,
            // The form offers no other type.
            HabitError::TypeFixed => Self::Store(e.to_string()),
        }
    }
}

impl From<habits::Progress> for HabitProgress {
    fn from(progress: habits::Progress) -> Self {
        match progress {
            habits::Progress::Streak(streak) => Self::Streak {
                streak: streak.into(),
            },
            habits::Progress::Percent(percent) => Self::Percent { percent },
            habits::Progress::Week { done, times } => Self::Week { done, times },
        }
    }
}

impl From<habits::Streak> for HabitStreak {
    fn from(streak: habits::Streak) -> Self {
        match streak {
            habits::Streak::Days(count) => Self::Days { count },
            habits::Streak::Weeks(count) => Self::Weeks { count },
        }
    }
}

impl From<habits::AvoidRow> for HabitToAvoid {
    fn from(row: habits::AvoidRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            icon: row.icon.into(),
            skipped: row.skipped,
            state: row.avoided.into(),
            dots: row.dots.into_iter().map(Into::into).collect(),
            streak: row.streak.into(),
        }
    }
}

impl From<habits::Avoided> for AvoidState {
    fn from(avoided: habits::Avoided) -> Self {
        Self {
            goal: avoided.goal.into(),
            times: avoided.times,
            week: match avoided.week {
                habits::AvoidWeek::Free { days, spare } => AvoidWeek::Free { days, spare },
                habits::AvoidWeek::Short { days, goal, over } => {
                    AvoidWeek::Short { days, goal, over }
                }
                habits::AvoidWeek::Times { times, limit } => AvoidWeek::Times { times, limit },
            },
            days_since: avoided.days_since,
        }
    }
}

impl From<habits::Goal> for HabitGoal {
    fn from(goal: habits::Goal) -> Self {
        match goal {
            habits::Goal::FreeDays(days) => Self::FreeDays { days },
            habits::Goal::AtMost(times) => Self::AtMost { times },
        }
    }
}

impl From<HabitGoal> for habits::Goal {
    fn from(goal: HabitGoal) -> Self {
        match goal {
            HabitGoal::FreeDays { days } => Self::FreeDays(days),
            HabitGoal::AtMost { times } => Self::AtMost(times),
        }
    }
}

impl From<habits::Listed> for ListedHabit {
    fn from(habit: habits::Listed) -> Self {
        Self {
            id: habit.id,
            name: habit.name,
            icon: habit.icon.into(),
        }
    }
}

impl From<habits::Draft> for HabitDraft {
    fn from(draft: habits::Draft) -> Self {
        Self {
            name: draft.name,
            icon: draft.icon.into(),
            kind: draft.kind.into(),
            schedule: draft.schedule.into(),
            source: draft.source.map(Into::into),
        }
    }
}

impl From<HabitDraft> for habits::Draft {
    fn from(draft: HabitDraft) -> Self {
        Self {
            name: draft.name,
            icon: draft.icon.into(),
            kind: draft.kind.into(),
            schedule: draft.schedule.into(),
            source: draft.source.map(Into::into),
        }
    }
}

impl From<habits::Source> for HabitSource {
    fn from(source: habits::Source) -> Self {
        match source {
            habits::Source::Steps => Self::Steps,
            habits::Source::Sleep => Self::Sleep,
            habits::Source::IntensityMinutes => Self::IntensityMinutes,
            habits::Source::Floors => Self::Floors,
            habits::Source::Workout { kind, minutes } => Self::Workout {
                workout_type: kind,
                minutes,
            },
        }
    }
}

impl From<HabitSource> for habits::Source {
    fn from(source: HabitSource) -> Self {
        match source {
            HabitSource::Steps => Self::Steps,
            HabitSource::Sleep => Self::Sleep,
            HabitSource::IntensityMinutes => Self::IntensityMinutes,
            HabitSource::Floors => Self::Floors,
            HabitSource::Workout {
                workout_type,
                minutes,
            } => Self::Workout {
                kind: workout_type,
                minutes,
            },
        }
    }
}

impl From<habits::Origin> for HabitOrigin {
    fn from(origin: habits::Origin) -> Self {
        match origin {
            habits::Origin::Hand => Self::Hand,
            habits::Origin::HandOverGarmin => Self::HandOverGarmin,
            habits::Origin::Garmin { so_far } => Self::Garmin { so_far },
        }
    }
}

impl From<habits::Kind> for HabitKind {
    fn from(kind: habits::Kind) -> Self {
        match kind {
            habits::Kind::YesNo => Self::YesNo,
            habits::Kind::Count { target, unit } => Self::Count { target, unit },
            habits::Kind::Timed { minutes } => Self::Timed { minutes },
            habits::Kind::Avoid(goal) => Self::Avoid { goal: goal.into() },
        }
    }
}

impl From<HabitKind> for habits::Kind {
    fn from(kind: HabitKind) -> Self {
        match kind {
            HabitKind::YesNo => Self::YesNo,
            HabitKind::Count { target, unit } => Self::Count { target, unit },
            HabitKind::Timed { minutes } => Self::Timed { minutes },
            HabitKind::Avoid { goal } => Self::Avoid(goal.into()),
        }
    }
}

impl From<habits::Schedule> for HabitSchedule {
    fn from(schedule: habits::Schedule) -> Self {
        match schedule {
            habits::Schedule::Daily => Self::Daily,
            habits::Schedule::Weekdays(days) => Self::Weekdays { days: days.days() },
            habits::Schedule::TimesAWeek(times) => Self::TimesAWeek { times },
            habits::Schedule::EveryDays(days) => Self::EveryDays { days },
        }
    }
}

impl From<HabitSchedule> for habits::Schedule {
    fn from(schedule: HabitSchedule) -> Self {
        match schedule {
            HabitSchedule::Daily => Self::Daily,
            HabitSchedule::Weekdays { days } => Self::Weekdays(Weekdays::of(&days)),
            HabitSchedule::TimesAWeek { times } => Self::TimesAWeek(times),
            HabitSchedule::EveryDays { days } => Self::EveryDays(days),
        }
    }
}

same_variants!(habits::Icon => HabitIcon:
    Check Book Run Steps Dumbbell Heart Moon Water Food Cookie Pencil Music);
same_variants!(HabitIcon => habits::Icon:
    Check Book Run Steps Dumbbell Heart Moon Water Food Cookie Pencil Music);
same_variants!(HabitNumber => habits::Number:
    CountTarget CountAmount MinutesTarget MinutesAmount StepsTarget StepsAmount SleepTarget
    SleepAmount IntensityTarget IntensityAmount WorkoutMinutes TimesAWeek EveryDays FreeDays
    AtMost);
same_variants!(habits::Number => HabitNumber:
    CountTarget CountAmount MinutesTarget MinutesAmount StepsTarget StepsAmount SleepTarget
    SleepAmount IntensityTarget IntensityAmount WorkoutMinutes TimesAWeek EveryDays FreeDays
    AtMost);
same_variants!(habits::Dot => HabitDot: Done Ring Track Happened);
same_variants!(habits::DayState => HabitDayState:
    Done PartlyDone Open Missed Skipped NotDue Future Happened Free NotCounted);
