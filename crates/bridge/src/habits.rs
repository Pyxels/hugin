//! Habits on Today, the habits screen, a habit's own sheet and its form.

use hugin_habits::{self as habits, HabitError, Weekdays};
use jiff::civil::{Date, Weekday};
use uuid::Uuid;

use crate::{BridgeError, Hugin, now};

#[derive(uniffi::Record)]
pub struct HabitsCard {
    pub day: Date,
    /// Due or done today, and one whose timer runs.
    pub habits: Vec<HabitRow>,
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
    pub archived: Vec<ArchivedHabit>,
}

#[derive(uniffi::Record)]
pub struct HabitRow {
    pub id: String,
    pub name: String,
    pub icon: HabitIcon,
    pub done: bool,
    pub schedule: HabitSchedule,
    /// Shown in place of the schedule.
    pub amount: Option<HabitAmount>,
    /// The length of the progress bar, 0 to 1. None without a bar.
    pub share: Option<f64>,
    /// The last seven days up to today, whatever the day of the row.
    pub dots: Vec<HabitDot>,
    pub progress: HabitProgress,
    /// Whether a timer can be started: only for today.
    pub can_start_timer: bool,
}

#[derive(uniffi::Enum)]
pub enum HabitDot {
    Done,
    /// Due and not done: missed or still open.
    Ring,
    /// Not due or skipped.
    Track,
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

#[derive(uniffi::Record)]
pub struct ArchivedHabit {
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
    pub done: bool,
    pub skipped: bool,
    /// 0 to 1.
    pub share: f64,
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
}

#[derive(uniffi::Record)]
pub struct HabitDraft {
    pub name: String,
    pub icon: HabitIcon,
    pub kind: HabitKind,
    pub schedule: HabitSchedule,
}

#[derive(uniffi::Record)]
pub struct HabitForm {
    pub draft: HabitDraft,
    pub archived: bool,
}

#[derive(uniffi::Enum)]
pub enum HabitKind {
    YesNo,
    Count { target: u32, unit: String },
    Timed { minutes: u32 },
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
    TimesAWeek,
    EveryDays,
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
            habits: rows(card.habits, true),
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
            due: rows(habits.due, day == today),
            not_due: rows(habits.not_due, day == today),
            archived: habits.archived.into_iter().map(Into::into).collect(),
        })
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
        let detail = habits::detail(&self.store(), &id, day)?;
        Ok(detail.map(|d| HabitSheet {
            day,
            name: d.name,
            icon: d.icon.into(),
            kind: d.kind.into(),
            schedule: d.schedule.into(),
            amount: d.amount,
            done: d.done,
            skipped: d.skipped,
            share: d.share,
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

    pub fn create_habit(&self, draft: HabitDraft, today: Date) -> Result<(), BridgeError> {
        let store = self.store();
        Ok(habits::create(
            &store,
            Uuid::now_v7,
            now(),
            today,
            draft.into(),
            false,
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

    pub fn delete_habit(&self, id: String) -> Result<(), BridgeError> {
        Ok(habits::delete(&self.store(), now(), &id)?)
    }

    /// Gives the day the full target if `done`, else clears it.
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
            habits::clear(&store, Uuid::now_v7, now(), today, &id, day)?;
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

fn rows(rows: Vec<habits::Row>, are_today: bool) -> Vec<HabitRow> {
    rows.into_iter().map(|r| row(r, are_today)).collect()
}

fn row(row: habits::Row, is_today: bool) -> HabitRow {
    HabitRow {
        id: row.id,
        name: row.name,
        icon: row.icon.into(),
        done: row.done,
        schedule: row.schedule.into(),
        amount: row.amount.map(|a| HabitAmount {
            amount: a.amount,
            kind: a.kind.into(),
        }),
        share: row.share,
        dots: row.dots.into_iter().map(Into::into).collect(),
        progress: row.progress.into(),
        can_start_timer: row.can_be_timed && is_today,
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
            HabitError::FutureDay => Self::FutureDay,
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

impl From<habits::Archived> for ArchivedHabit {
    fn from(habit: habits::Archived) -> Self {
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
        }
    }
}

impl From<HabitDraft> for habits::Draft {
    fn from(draft: HabitDraft) -> Self {
        Self {
            source: None,
            name: draft.name,
            icon: draft.icon.into(),
            kind: draft.kind.into(),
            schedule: draft.schedule.into(),
        }
    }
}

impl From<habits::Kind> for HabitKind {
    fn from(kind: habits::Kind) -> Self {
        match kind {
            habits::Kind::YesNo => Self::YesNo,
            habits::Kind::Count { target, unit } => Self::Count { target, unit },
            habits::Kind::Timed { minutes } => Self::Timed { minutes },
        }
    }
}

impl From<HabitKind> for habits::Kind {
    fn from(kind: HabitKind) -> Self {
        match kind {
            HabitKind::YesNo => Self::YesNo,
            HabitKind::Count { target, unit } => Self::Count { target, unit },
            HabitKind::Timed { minutes } => Self::Timed { minutes },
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

/// Maps an enum to one with the same plain variants.
macro_rules! same_variants {
    ($from:ty => $to:ty: $($variant:ident)*) => {
        impl From<$from> for $to {
            fn from(value: $from) -> Self {
                match value {
                    $(<$from>::$variant => Self::$variant,)*
                }
            }
        }
    };
}

same_variants!(habits::Icon => HabitIcon:
    Check Book Run Steps Dumbbell Heart Moon Water Food Cookie Pencil Music);
same_variants!(HabitIcon => habits::Icon:
    Check Book Run Steps Dumbbell Heart Moon Water Food Cookie Pencil Music);
same_variants!(HabitNumber => habits::Number:
    CountTarget CountAmount MinutesTarget MinutesAmount TimesAWeek EveryDays);
same_variants!(habits::Dot => HabitDot: Done Ring Track);
same_variants!(habits::DayState => HabitDayState:
    Done PartlyDone Open Missed Skipped NotDue Future);
