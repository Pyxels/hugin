//! A change in the words of someone who proposes it. Nothing in it is trusted.

use jiff::civil::{Date, Weekday};

use crate::number::Number;
use crate::plan::{DateDraft, DateKind, Kind, Source, WeekDraft, WorkoutDraft};
use crate::propose::Refusal;
use crate::typical::{TypicalWeek, TypicalWeekDraft, TypicalWorkout};

/// One change, with the fields it sets. What is not among them stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wish {
    /// `week`, `workout`, `typical_workout` or `key_date`.
    pub item: String,
    /// `add`, `change` or `delete`.
    pub action: String,
    /// The Monday of a week, the day of a workout or the first day of a key date, such as
    /// 2026-05-31. The English weekday of a typical workout.
    pub day: String,
    /// Of the typical week or the key date.
    pub name: String,
    /// Which of several workouts of a day, from 1 on.
    pub number: u32,
    /// Each field once, with its value as text. An empty one takes the old away.
    pub values: Vec<(String, String)>,
}

/// What becomes of a workout of a typical week.
pub(crate) struct TypicalChange {
    /// Where it is in the week as it was. None for a new one.
    pub index: Option<usize>,
    /// None deletes it.
    pub new: Option<TypicalWorkout>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Item {
    Week,
    Workout,
    TypicalWorkout,
    KeyDate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Action {
    Add,
    Change,
    Delete,
}

fn wrong<T>(problem: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::Wrong(problem.into()))
}

pub(crate) fn list(all: impl Iterator<Item = String>) -> String {
    let all: Vec<_> = all.collect();
    if all.is_empty() {
        "none".to_owned()
    } else {
        all.join("; ")
    }
}

pub(crate) fn weekday_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    }
}

fn weekday(text: &str) -> Result<Weekday, Refusal> {
    let mut week = Weekday::Monday.cycle_forward().take(7);
    let day = week.find(|day| weekday_name(*day).eq_ignore_ascii_case(text.trim()));
    day.map_or_else(|| wrong(format!("\"{text}\" is no weekday")), Ok)
}

fn date(text: &str) -> Result<Date, Refusal> {
    let day = text.trim().parse();
    day.or_else(|_| wrong(format!("\"{text}\" is no day such as 2026-05-31")))
}

impl WorkoutDraft {
    pub(crate) fn words(&self) -> String {
        let mut words = vec![self.kind.name().to_owned()];
        words.extend(self.minutes.map(|minutes| format!("{minutes} min")));
        let km = self.distance.map(|metres| f64::from(metres) / 1000.0);
        words.extend(km.map(|km| format!("{km} km")));
        words.join(" ")
    }
}

impl Wish {
    pub(crate) fn item(&self) -> Result<Item, Refusal> {
        match &*self.item {
            "week" => Ok(Item::Week),
            "workout" => Ok(Item::Workout),
            "typical_workout" => Ok(Item::TypicalWorkout),
            "key_date" => Ok(Item::KeyDate),
            other => wrong(format!("nothing is called \"{other}\"")),
        }
    }

    pub(crate) fn action(&self) -> Result<Action, Refusal> {
        match &*self.action {
            "add" => Ok(Action::Add),
            "change" => Ok(Action::Change),
            "delete" => Ok(Action::Delete),
            other => wrong(format!("\"{other}\" is not add, change or delete")),
        }
    }

    /// Whether every field is one of its item and there only once.
    pub(crate) fn check_fields(&self) -> Result<(), Refusal> {
        let (item, known): (_, &[&str]) = match self.item()? {
            Item::Week => (
                "a week",
                &[
                    "minutes",
                    "climb",
                    "longest_km",
                    "phase",
                    "note",
                    "key",
                    "lighter",
                    "typical_week",
                ],
            ),
            Item::Workout => (
                "a workout",
                &["day", "kind", "hard", "minutes", "km", "climb", "note"],
            ),
            Item::TypicalWorkout => (
                "a typical workout",
                &[
                    "weekday", "kind", "hard", "long", "minutes", "km", "climb", "note",
                ],
            ),
            Item::KeyDate => (
                "a key date",
                &[
                    "name", "day", "last_day", "kind", "note", "sport", "minutes", "km", "climb",
                ],
            ),
        };
        for (index, (field, _)) in self.values.iter().enumerate() {
            if !known.contains(&&**field) {
                return wrong(format!("{item} has no field {field}"));
            }
            if self.values[..index].iter().any(|(other, _)| other == field) {
                return wrong(format!("{field} is there twice"));
            }
        }
        if self.values.is_empty() && self.action()? != Action::Delete {
            return wrong(format!("{item} without any field changes nothing"));
        }
        Ok(())
    }

    pub(crate) fn date(&self) -> Result<Date, Refusal> {
        date(&self.day)
    }

    pub(crate) fn name(&self) -> &str {
        self.name.trim()
    }

    pub(crate) fn names(&self, name: &str) -> bool {
        self.name().to_lowercase() == name.trim().to_lowercase()
    }

    fn value(&self, field: &str) -> Option<&str> {
        let mut values = self.values.iter();
        let (_, value) = values.find(|(name, _)| name == field)?;
        Some(value.trim())
    }

    fn text(&self, field: &str, before: Option<String>) -> Option<String> {
        self.value(field).map(str::to_owned).or(before)
    }

    fn flag(&self, field: &str, before: bool) -> Result<bool, Refusal> {
        match self.value(field) {
            None => Ok(before),
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            Some(_) => wrong(format!("{field} is true or false")),
        }
    }

    fn number(
        &self,
        field: &str,
        number: Number,
        before: Option<u32>,
    ) -> Result<Option<u32>, Refusal> {
        let Some(value) = self.value(field) else {
            return Ok(before);
        };
        if value.is_empty() {
            return Ok(None);
        }
        let per_one = if field.ends_with("km") { 1000.0 } else { 1.0 };
        let value = value.parse().ok().filter(|value: &f64| *value >= 0.0);
        let Some(value) = value.map(|value| (value * per_one).round()) else {
            return wrong(format!("{field} is no number"));
        };
        // More than fits is more than allowed.
        let value = Some(value as u32);
        number.check(value)?;
        Ok(value)
    }

    fn kind(&self, before: Option<Kind>) -> Result<Kind, Refusal> {
        match self.value("kind") {
            Some(name) => {
                Kind::named(name).map_or_else(|| wrong(format!("no workout is a \"{name}\"")), Ok)
            }
            None => before.map_or_else(|| wrong("a new workout needs a kind"), Ok),
        }
    }

    pub(crate) fn week(
        &self,
        before: WeekDraft,
        typical: &[TypicalWeek],
    ) -> Result<WeekDraft, Refusal> {
        let mut week = WeekDraft {
            minutes: self.number("minutes", Number::WeekMinutes, before.minutes)?,
            climb: self.number("climb", Number::WeekClimb, before.climb)?,
            longest: self.number("longest_km", Number::WeekLongest, before.longest)?,
            phase: self.text("phase", before.phase),
            note: self.text("note", before.note),
            is_key: self.flag("key", before.is_key)?,
            is_lighter: self.flag("lighter", before.is_lighter)?,
            source: before.source,
        };
        match self.value("typical_week") {
            None => {}
            Some("") => week.source = Source::None,
            Some(name) => {
                let mut weeks = typical.iter();
                let same = |week: &&TypicalWeek| {
                    week.draft.name.trim().to_lowercase() == name.to_lowercase()
                };
                let Some(typical) = weeks.find(same) else {
                    let all = list(typical.iter().map(|week| week.draft.name.clone()));
                    return wrong(format!("there is no typical week \"{name}\", only: {all}"));
                };
                week.source = typical.as_source(week.has_goal());
            }
        }
        Ok(week)
    }

    pub(crate) fn workout(
        &self,
        before: Option<&WorkoutDraft>,
        day: Date,
    ) -> Result<WorkoutDraft, Refusal> {
        let kind = self.kind(before.map(|w| w.kind))?;
        let old = |of: fn(&WorkoutDraft) -> Option<u32>| before.and_then(of);
        // One of the two alone would leave a pace that nobody meant.
        for (changed, other, value) in [
            ("minutes", "km", old(|w| w.distance)),
            ("km", "minutes", old(|w| w.minutes)),
        ] {
            let is_left = self.value(changed).is_some() && self.value(other).is_none();
            if is_left && value.is_some() && kind != Kind::Rest {
                return wrong(format!(
                    "the workout has {other} too, which must be given with {changed}"
                ));
            }
        }
        Ok(WorkoutDraft {
            day: self.value("day").map_or(Ok(day), date)?,
            kind,
            is_hard: self.flag("hard", before.is_some_and(|w| w.is_hard))?,
            minutes: self.number("minutes", Number::WorkoutMinutes, old(|w| w.minutes))?,
            distance: self.number("km", Number::WorkoutDistance, old(|w| w.distance))?,
            climb: self.number("climb", Number::WorkoutClimb, old(|w| w.climb))?,
            note: self.text("note", before.and_then(|w| w.note.clone())),
        })
    }

    pub(crate) fn key_date(
        &self,
        before: Option<&DateDraft>,
        day: Date,
    ) -> Result<DateDraft, Refusal> {
        let first_day = self.value("day").map_or(Ok(day), date)?;
        let last_day = before.map_or(first_day, |date| date.last_day_from(first_day));
        let kind = match (self.value("kind"), before) {
            (Some(name), _) => DateKind::named(name)
                .map_or_else(|| wrong(format!("no key date is a \"{name}\"")), Ok)?,
            (None, Some(date)) => date.kind,
            (None, None) => return wrong("a new key date needs a kind"),
        };
        let sport = match self.value("sport") {
            Some(name) => Some(
                Kind::named(name)
                    .map_or_else(|| wrong(format!("no sport is called \"{name}\"")), Ok)?,
            ),
            None => before.and_then(|date| date.sport),
        };
        let old = |of: fn(&DateDraft) -> Option<u32>| before.and_then(of);
        let name = self.value("name").unwrap_or(self.name());
        Ok(DateDraft {
            name: name.to_owned(),
            first_day,
            last_day: self.value("last_day").map_or(Ok(last_day), date)?,
            kind,
            note: self.text("note", before.and_then(|date| date.note.clone())),
            sport,
            minutes: self.number("minutes", Number::WorkoutMinutes, old(|date| date.minutes))?,
            distance: self.number("km", Number::WorkoutDistance, old(|date| date.distance))?,
            climb: self.number("climb", Number::WorkoutClimb, old(|date| date.climb))?,
        })
    }

    /// Adds, changes or deletes one workout of a typical week.
    pub(crate) fn typical(&self, week: &TypicalWeekDraft) -> Result<TypicalChange, Refusal> {
        let day = weekday(&self.day)?;
        let action = self.action()?;
        let on_day = week.workouts.iter().enumerate();
        let on_day: Vec<_> = on_day.filter(|(_, w)| w.weekday == day).collect();
        let index = match (action, on_day.as_slice()) {
            (Action::Add, _) => None,
            (_, []) => {
                return wrong(format!(
                    "\"{}\" has nothing on {}",
                    self.name(),
                    weekday_name(day)
                ));
            }
            (_, [(index, _)]) => Some(*index),
            (_, several) => {
                let place = usize::try_from(self.number).unwrap_or_default();
                let named = place.checked_sub(1).and_then(|place| several.get(place));
                let Some((index, _)) = named else {
                    let all = several.iter().map(|(_, w)| w.on(Date::ZERO).words());
                    return wrong(format!(
                        "on {} are, from number 1 on: {}",
                        weekday_name(day),
                        list(all)
                    ));
                };
                Some(*index)
            }
        };
        if action == Action::Delete {
            return Ok(TypicalChange { index, new: None });
        }
        let before = index.map(|index| &week.workouts[index]);
        let draft = self.workout(before.map(|w| w.on(Date::ZERO)).as_ref(), Date::ZERO)?;
        let workout = TypicalWorkout {
            id: before.and_then(|w| w.id.clone()),
            weekday: self.value("weekday").map_or(Ok(day), weekday)?,
            is_long: self.flag("long", before.is_some_and(|w| w.is_long))?,
            kind: draft.kind,
            is_hard: draft.is_hard,
            minutes: draft.minutes,
            distance: draft.distance,
            climb: draft.climb,
            note: draft.note,
        }
        .checked()?;
        Ok(TypicalChange {
            index,
            new: Some(workout),
        })
    }
}
