//! What a habit asks for: its type and its schedule.

use std::ops::RangeInclusive;

use jiff::civil::Weekday;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};

use crate::HabitError;
use crate::source::Source;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    YesNo,
    Count { target: u32, unit: String },
    Timed { minutes: u32 },
}

impl Kind {
    /// The amount that completes a day.
    pub fn target(&self) -> u32 {
        match self {
            Self::YesNo => 1,
            Self::Count { target, .. } => *target,
            Self::Timed { minutes } => *minutes,
        }
    }

    /// The amounts a day can hold.
    pub(crate) fn amounts(&self) -> RangeInclusive<u32> {
        match self {
            Self::YesNo => 0..=1,
            Self::Count { .. } => Number::CountAmount.limits(),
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
    /// A source sets the type; only the target of `kind` is then used.
    pub fn new(kind: Kind, schedule: Schedule, source: Option<Source>) -> Result<Self, HabitError> {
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
        let (kind, unit) = match &rule.kind {
            Kind::YesNo => ("yes_no", ""),
            Kind::Count { unit, .. } => ("count", unit.as_str()),
            Kind::Timed { .. } => ("timed", ""),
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
            target: rule.kind.target(),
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
#[derive(Debug, Clone, Copy)]
pub enum Number {
    CountTarget,
    CountAmount,
    MinutesTarget,
    MinutesAmount,
    TimesAWeek,
    EveryDays,
}

impl Number {
    fn limits(self) -> RangeInclusive<u32> {
        match self {
            Self::CountTarget => 1..=999_999,
            Self::CountAmount => 0..=999_999,
            Self::MinutesTarget => 1..=1440,
            Self::MinutesAmount => 0..=1440,
            Self::TimesAWeek => 1..=7,
            Self::EveryDays => 2..=365,
        }
    }

    pub(crate) fn check(self, value: u32) -> Result<u32, HabitError> {
        in_range(value, self.limits())
    }

    /// The highest one allowed.
    pub fn max(self) -> u32 {
        *self.limits().end()
    }

    /// The next number up or down, None past the limits.
    pub fn step(self, value: u32, up: bool) -> Option<u32> {
        let limits = self.limits();
        let next = if up {
            value.saturating_add(1)
        } else {
            value.saturating_sub(1)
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
