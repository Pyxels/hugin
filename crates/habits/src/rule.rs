//! What a habit asks for: its type and its schedule.

use std::ops::RangeInclusive;

use jiff::civil::Weekday;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};

use crate::HabitError;
use crate::avoid::Goal;
use crate::source::Source;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    YesNo,
    Count {
        target: u32,
        unit: String,
    },
    Timed {
        minutes: u32,
    },
    /// Marked when it happened. It has no schedule and no source.
    Avoid(Goal),
}

impl Kind {
    /// The amount that completes a day, or marks it.
    pub fn target(&self) -> u32 {
        match self {
            Self::YesNo | Self::Avoid(_) => 1,
            Self::Count { target, .. } => *target,
            Self::Timed { minutes } => *minutes,
        }
    }

    /// The amounts a day can hold.
    pub(crate) fn amounts(&self) -> RangeInclusive<u32> {
        match self {
            Self::YesNo | Self::Avoid(Goal::FreeDays(_)) => 0..=1,
            Self::Count { .. } | Self::Avoid(Goal::AtMost(_)) => Number::CountAmount.limits(),
            Self::Timed { .. } => Number::MinutesAmount.limits(),
        }
    }

    fn checked(self) -> Result<Self, HabitError> {
        Ok(match self {
            Self::YesNo => Self::YesNo,
            Self::Count { target, unit } => Self::Count {
                target: Number::CountTarget.check(target)?,
                unit: Some(unit.trim().to_owned())
                    .filter(|unit| !unit.is_empty())
                    .ok_or(HabitError::UnitMissing)?,
            },
            Self::Timed { minutes } => Self::Timed {
                minutes: Number::MinutesTarget.check(minutes)?,
            },
            Self::Avoid(goal) => Self::Avoid(goal.checked()?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Schedule {
    Daily,
    Weekdays(Weekdays),
    /// Any `n` days of a week, Monday to Sunday.
    TimesAWeek(u32),
    /// `n` days after it was last done.
    EveryDays(u32),
}

impl Schedule {
    /// Whether it asks for a number of days a week, not for days.
    pub(crate) fn is_weekly(self) -> bool {
        matches!(self, Self::TimesAWeek(_))
    }

    fn checked(self) -> Result<Self, HabitError> {
        Ok(match self {
            Self::Weekdays(Weekdays::NONE) => return Err(HabitError::NoWeekday),
            Self::Daily | Self::Weekdays(Weekdays::ALL) => Self::Daily,
            Self::Weekdays(days) => Self::Weekdays(days),
            Self::TimesAWeek(n) => Self::TimesAWeek(Number::TimesAWeek.check(n)?),
            Self::EveryDays(n) => Self::EveryDays(Number::EveryDays.check(n)?),
        })
    }
}

/// A set of weekdays, Monday in the lowest bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weekdays(u8);

impl Weekdays {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self(0b111_1111);

    pub fn of(days: &[Weekday]) -> Self {
        Self(days.iter().fold(0, |set, day| set | bit(*day)))
    }

    /// From Monday on.
    pub fn days(self) -> Vec<Weekday> {
        let week = Weekday::Monday.cycle_forward().take(7);
        week.filter(|day| self.contains(*day)).collect()
    }

    pub(crate) fn contains(self, day: Weekday) -> bool {
        self.0 & bit(day) != 0
    }
}

fn bit(day: Weekday) -> u8 {
    1 << day.to_monday_zero_offset()
}

/// What holds for a habit from a day on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rule {
    pub kind: Kind,
    pub schedule: Schedule,
    /// None by hand.
    pub source: Option<Source>,
    pub archived: bool,
}

impl Rule {
    /// A source sets the type; only the target of `kind` is then used. A habit to avoid has neither
    /// a source nor a schedule.
    pub fn new(kind: Kind, schedule: Schedule, source: Option<Source>) -> Result<Self, HabitError> {
        let (schedule, source) = match kind {
            Kind::Avoid(_) => (Schedule::Daily, None),
            _ => (schedule, source),
        };
        let kind = match &source {
            Some(source) => source.kind(kind.target()),
            None => kind,
        };
        source.as_ref().map_or(Ok(()), Source::check)?;
        Ok(Self {
            kind: kind.checked()?,
            schedule: schedule.checked()?,
            source,
            archived: false,
        })
    }

    /// Whether a timer can fill it.
    pub fn can_be_timed(&self) -> bool {
        !self.archived && self.source.is_none() && matches!(self.kind, Kind::Timed { .. })
    }

    /// What the amount of a day is stepped as. None where a day has one or none.
    pub fn amount_number(&self) -> Option<Number> {
        Some(match (&self.source, &self.kind) {
            (_, Kind::YesNo | Kind::Avoid(Goal::FreeDays(_))) => return None,
            (Some(Source::Steps), _) => Number::StepsAmount,
            (Some(Source::Sleep), _) => Number::SleepAmount,
            (Some(Source::IntensityMinutes), _) => Number::IntensityAmount,
            (_, Kind::Count { .. } | Kind::Avoid(Goal::AtMost(_))) => Number::CountAmount,
            (_, Kind::Timed { .. }) => Number::MinutesAmount,
        })
    }
}

/// How a rule is stored: `kind`, `target` and `unit`, `schedule` and `schedule_value`, `source`,
/// which is null by hand, with the type and minutes a workout has to have.
pub(crate) struct RuleColumns {
    pub kind: String,
    pub target: u32,
    pub unit: String,
    pub schedule: String,
    pub schedule_value: u32,
    pub source: Option<String>,
    pub workout: Option<String>,
    pub workout_minutes: Option<u32>,
}

impl From<&Rule> for RuleColumns {
    fn from(rule: &Rule) -> Self {
        let (kind, target, unit) = match &rule.kind {
            Kind::YesNo => ("yes_no", 1, ""),
            Kind::Count { target, unit } => ("count", *target, unit.as_str()),
            Kind::Timed { minutes } => ("timed", *minutes, ""),
            Kind::Avoid(Goal::FreeDays(days)) => ("avoid_free_days", *days, ""),
            Kind::Avoid(Goal::AtMost(times)) => ("avoid_at_most", *times, ""),
        };
        let (schedule, schedule_value) = match rule.schedule {
            Schedule::Daily => ("daily", 0),
            Schedule::Weekdays(days) => ("weekdays", days.0.into()),
            Schedule::TimesAWeek(n) => ("times_a_week", n),
            Schedule::EveryDays(n) => ("every_days", n),
        };
        let source = rule.source.as_ref().map(|source| match source {
            Source::Steps => "steps",
            Source::Sleep => "sleep",
            Source::IntensityMinutes => "intensity_minutes",
            Source::Floors => "floors",
            Source::Workout { .. } => "workout",
        });
        let (workout, workout_minutes) = match &rule.source {
            Some(Source::Workout { kind, minutes }) => (kind.clone(), *minutes),
            _ => (None, None),
        };
        Self {
            source: source.map(str::to_owned),
            workout,
            workout_minutes,
            kind: kind.to_owned(),
            target,
            unit: unit.to_owned(),
            schedule: schedule.to_owned(),
            schedule_value,
        }
    }
}

impl RuleColumns {
    pub fn rule(self, archived: bool) -> Result<Rule, FromSqlError> {
        let kind = match self.kind.as_str() {
            "yes_no" => Kind::YesNo,
            "count" => Kind::Count {
                target: self.target,
                unit: self.unit,
            },
            "timed" => Kind::Timed {
                minutes: self.target,
            },
            "avoid_free_days" => Kind::Avoid(Goal::FreeDays(self.target)),
            "avoid_at_most" => Kind::Avoid(Goal::AtMost(self.target)),
            _ => return Err(FromSqlError::InvalidType),
        };
        let schedule = match self.schedule.as_str() {
            "daily" => Schedule::Daily,
            "weekdays" => Schedule::Weekdays(Weekdays(self.schedule_value as u8)),
            "times_a_week" => Schedule::TimesAWeek(self.schedule_value),
            "every_days" => Schedule::EveryDays(self.schedule_value),
            _ => return Err(FromSqlError::InvalidType),
        };
        let source = match self.source.as_deref() {
            None => None,
            Some("steps") => Some(Source::Steps),
            Some("sleep") => Some(Source::Sleep),
            Some("intensity_minutes") => Some(Source::IntensityMinutes),
            Some("floors") => Some(Source::Floors),
            Some("workout") => Some(Source::Workout {
                kind: self.workout,
                minutes: self.workout_minutes,
            }),
            Some(_) => return Err(FromSqlError::InvalidType),
        };
        Ok(Rule {
            kind,
            schedule,
            source,
            archived,
        })
    }
}

/// The numbers a habit takes, each with its limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Number {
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
    /// The goals of a habit to avoid.
    FreeDays,
    AtMost,
}

impl Number {
    fn limits(self) -> RangeInclusive<u32> {
        match self {
            Self::CountTarget | Self::StepsTarget | Self::IntensityTarget => 1..=999_999,
            Self::CountAmount | Self::StepsAmount | Self::IntensityAmount => 0..=999_999,
            Self::MinutesTarget | Self::SleepTarget | Self::WorkoutMinutes => 1..=1440,
            Self::MinutesAmount | Self::SleepAmount => 0..=1440,
            Self::TimesAWeek | Self::FreeDays => 1..=7,
            Self::AtMost => 0..=999,
            Self::EveryDays => 2..=365,
        }
    }

    pub(crate) fn check(self, value: u32) -> Result<u32, HabitError> {
        let limits = self.limits();
        match self {
            Self::TimesAWeek | Self::EveryDays if !limits.contains(&value) => {
                Err(HabitError::ScheduleOutOfRange {
                    low: *limits.start(),
                    high: *limits.end(),
                })
            }
            _ => in_range(value, limits),
        }
    }

    /// The highest one allowed.
    pub fn max(self) -> u32 {
        *self.limits().end()
    }

    /// How far one tap goes.
    fn step_size(self) -> u32 {
        match self {
            Self::StepsTarget | Self::StepsAmount => 1000,
            Self::SleepTarget | Self::SleepAmount => 30,
            Self::IntensityTarget | Self::IntensityAmount | Self::WorkoutMinutes => 10,
            _ => 1,
        }
    }

    /// The next number up or down, None past the limits. A large step up from the lowest number
    /// counts from 0: from 1 to 1,000, not 1,001.
    pub fn step(self, value: u32, up: bool) -> Option<u32> {
        let limits = self.limits();
        let size = self.step_size();
        let next = if !up {
            value.saturating_sub(size)
        } else if size > 1 && value <= *limits.start() {
            size
        } else {
            value.saturating_add(size)
        }
        .clamp(*limits.start(), *limits.end());
        let moved = if up { next > value } else { next < value };
        moved.then_some(next)
    }
}

pub(crate) fn in_range(value: u32, limits: RangeInclusive<u32>) -> Result<u32, HabitError> {
    if limits.contains(&value) {
        Ok(value)
    } else {
        Err(HabitError::OutOfRange {
            low: *limits.start(),
            high: *limits.end(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Icon {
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

/// The icons and the names they are stored under.
const ICONS: [(Icon, &str); 12] = [
    (Icon::Check, "check"),
    (Icon::Book, "book"),
    (Icon::Run, "run"),
    (Icon::Steps, "steps"),
    (Icon::Dumbbell, "dumbbell"),
    (Icon::Heart, "heart"),
    (Icon::Moon, "moon"),
    (Icon::Water, "water"),
    (Icon::Food, "food"),
    (Icon::Cookie, "cookie"),
    (Icon::Pencil, "pencil"),
    (Icon::Music, "music"),
];

impl Icon {
    pub(crate) fn name(self) -> &'static str {
        let entry = ICONS.iter().find(|(icon, _)| *icon == self);
        entry.map_or("check", |(_, name)| name)
    }
}

impl FromSql for Icon {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let stored = value.as_str()?;
        let icon = ICONS.iter().find(|(_, name)| *name == stored);
        icon.map(|(icon, _)| *icon).ok_or(FromSqlError::InvalidType)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_as_long_as_the_number_needs() {
        let up = |number: Number, value| number.step(value, true);
        let down = |number: Number, value| number.step(value, false);
        assert_eq!(up(Number::StepsTarget, 8000), Some(9000));
        assert_eq!(up(Number::StepsTarget, 8500), Some(9500));
        assert_eq!(up(Number::SleepTarget, 450), Some(480));
        assert_eq!(down(Number::IntensityTarget, 30), Some(20));
        assert_eq!(down(Number::WorkoutMinutes, 30), Some(20));
        assert_eq!(up(Number::CountTarget, 10), Some(11));
        assert_eq!(down(Number::MinutesTarget, 20), Some(19));

        // To the limits and back.
        assert_eq!(down(Number::StepsTarget, 500), Some(1));
        assert_eq!(down(Number::StepsTarget, 1), None);
        assert_eq!(up(Number::StepsTarget, 1), Some(1000));
        assert_eq!(down(Number::StepsAmount, 500), Some(0));
        assert_eq!(up(Number::StepsAmount, 0), Some(1000));
        assert_eq!(up(Number::SleepAmount, 1430), Some(1440));
        assert_eq!(up(Number::SleepAmount, 1440), None);
        assert_eq!(up(Number::CountTarget, 1), Some(2));
        assert_eq!(up(Number::EveryDays, 2), Some(3));
    }
}
