//! Reading a plan from a JSON file, described in `docs/plan-format.md`.

use std::collections::HashSet;

use jiff::civil::{Date, Weekday};

use crate::Number;
use crate::json::Json;
use crate::plan::{DateDraft, DateKind, Kind, Source, WeekDraft, WorkoutDraft, filled, monday_of};

/// A plan without any fault, to replace the one in the store.
#[derive(Debug, PartialEq)]
pub struct PlanFile {
    /// With their Mondays.
    pub weeks: Vec<(Date, WeekDraft)>,
    /// But the races.
    pub workouts: Vec<WorkoutDraft>,
    /// Those of the type `race`, which are not joined with their dates yet.
    pub races: Vec<WorkoutDraft>,
    pub dates: Vec<DateDraft>,
}

/// The first fault of a file.
#[derive(Debug, PartialEq, thiserror::Error)]
#[error("{place}: {problem:?}")]
pub struct FileError {
    /// Such as "line 12" or "workouts 4, day", counted from 1.
    pub place: String,
    pub problem: Problem,
}

#[derive(Debug, PartialEq)]
pub enum Problem {
    NotJson,
    Missing,
    /// Of another type, no date, or a word that is not among those allowed.
    NotUnderstood,
    NotMonday,
    /// Not between 0 and `high`.
    OutOfRange {
        high: u32,
    },
    /// No such list or field.
    Unknown,
    /// A list or field, or the week with this Monday.
    Repeated,
    /// A rest has only a note.
    OnRest,
    /// No week of the file has the day.
    OutsideWeeks,
    EndsBeforeStart,
}

const WEEK: [&str; 8] = [
    "monday",
    "hours",
    "climb_m",
    "longest_km",
    "phase",
    "note",
    "key",
    "lighter",
];
const WORKOUT: [&str; 7] = ["day", "type", "effort", "minutes", "km", "climb_m", "note"];
const DATE: [&str; 5] = ["name", "kind", "first_day", "last_day", "note"];

pub fn read(file: &[u8]) -> Result<PlanFile, FileError> {
    let file = file.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(file);
    let plan: Json = serde_json::from_slice(file).map_err(|e| FileError {
        place: format!("line {}", e.line()),
        problem: Problem::NotJson,
    })?;
    let plan = Entry::of(String::new(), &plan, &["weeks", "workouts", "dates"])?;
    let weeks = plan.entries("weeks", &WEEK)?;
    if weeks.is_empty() {
        return Err(FileError {
            place: "weeks".to_owned(),
            problem: Problem::Missing,
        });
    }
    let weeks = weeks.iter().map(week).collect::<Result<Vec<_>, _>>()?;
    let mut mondays = HashSet::new();
    for (index, (monday, _)) in weeks.iter().enumerate() {
        if !mondays.insert(*monday) {
            return Err(FileError {
                place: format!("weeks {}, monday", index + 1),
                problem: Problem::Repeated,
            });
        }
    }
    let workouts = plan.entries("workouts", &WORKOUT)?;
    let workouts = workouts.iter().map(|entry| workout(entry, &mondays));
    let workouts = workouts.collect::<Result<Vec<_>, _>>()?;
    let (races, workouts): (Vec<_>, Vec<_>) =
        workouts.into_iter().partition(|(is_race, _)| *is_race);
    let drafts = |all: Vec<(bool, WorkoutDraft)>| all.into_iter().map(|(_, draft)| draft).collect();
    let dates = plan.entries("dates", &DATE)?;
    Ok(PlanFile {
        weeks,
        workouts: drafts(workouts),
        races: drafts(races),
        dates: dates.iter().map(date).collect::<Result<_, _>>()?,
    })
}

fn week(entry: &Entry<'_>) -> Result<(Date, WeekDraft), FileError> {
    let monday = entry.required("monday", entry.date("monday")?)?;
    if monday.weekday() != Weekday::Monday {
        return Err(entry.fault("monday", Problem::NotMonday));
    }
    let week = WeekDraft {
        minutes: entry.number("hours", Number::WeekMinutes)?,
        climb: entry.number("climb_m", Number::WeekClimb)?,
        longest: entry.number("longest_km", Number::WeekLongest)?,
        phase: entry.text("phase")?,
        note: entry.text("note")?,
        is_key: entry.flag("key")?,
        is_lighter: entry.flag("lighter")?,
        source: Source::Usual,
    };
    Ok((monday, week))
}

/// Whether it is a race, and the workout.
fn workout(entry: &Entry<'_>, mondays: &HashSet<Date>) -> Result<(bool, WorkoutDraft), FileError> {
    let day = entry.required("day", entry.date("day")?)?;
    if !mondays.contains(&monday_of(day)) {
        return Err(entry.fault("day", Problem::OutsideWeeks));
    }
    let kind = entry.word("type", |name| match name {
        "race" => Some((true, Kind::Run)),
        name => Kind::named(name).map(|kind| (false, kind)),
    })?;
    let (is_race, kind) = entry.required("type", kind)?;
    if kind == Kind::Rest {
        let mut others = ["effort", "minutes", "km", "climb_m"].into_iter();
        if let Some(field) = others.find(|field| entry.get(field).is_some()) {
            return Err(entry.fault(field, Problem::OnRest));
        }
    }
    let draft = WorkoutDraft {
        day,
        kind,
        is_hard: entry
            .word("effort", |effort| match effort {
                "easy" => Some(false),
                "hard" => Some(true),
                _ => None,
            })?
            .unwrap_or(false),
        minutes: entry.number("minutes", Number::WorkoutMinutes)?,
        distance: entry.number("km", Number::WorkoutDistance)?,
        climb: entry.number("climb_m", Number::WorkoutClimb)?,
        note: entry.text("note")?,
    };
    Ok((is_race, draft))
}

fn date(entry: &Entry<'_>) -> Result<DateDraft, FileError> {
    let first_day = entry.required("first_day", entry.date("first_day")?)?;
    let last_day = entry.date("last_day")?.unwrap_or(first_day);
    if last_day < first_day {
        return Err(entry.fault("last_day", Problem::EndsBeforeStart));
    }
    Ok(DateDraft {
        name: entry.required("name", entry.text("name")?)?,
        first_day,
        last_day,
        kind: entry.required("kind", entry.word("kind", DateKind::named)?)?,
        note: entry.text("note")?,
        sport: None,
        minutes: None,
        distance: None,
        climb: None,
    })
}

/// The file, or an entry of one of its lists, to read its fields from. A field that is null counts
/// as missing.
struct Entry<'a> {
    /// Empty for the file.
    place: String,
    fields: &'a [(String, Json)],
}

impl<'a> Entry<'a> {
    /// Refuses a field that is not `known` or there twice, for it would get lost.
    fn of(place: String, value: &'a Json, known: &[&str]) -> Result<Self, FileError> {
        let Json::Object(fields) = value else {
            return Err(FileError {
                place: if place.is_empty() {
                    "line 1".to_owned()
                } else {
                    place
                },
                problem: Problem::NotUnderstood,
            });
        };
        let entry = Self { place, fields };
        let mut seen = HashSet::new();
        for (field, _) in fields {
            if !known.contains(&field.as_str()) {
                return Err(entry.fault(field, Problem::Unknown));
            }
            if !seen.insert(field) {
                return Err(entry.fault(field, Problem::Repeated));
            }
        }
        Ok(entry)
    }

    fn get(&self, field: &str) -> Option<&'a Json> {
        let mut fields = self.fields.iter();
        let (_, value) = fields.find(|(name, value)| name == field && *value != Json::Null)?;
        Some(value)
    }

    /// The entries of a list, none if the file does not have it.
    fn entries(&self, list: &str, known: &[&str]) -> Result<Vec<Self>, FileError> {
        let items = match self.get(list) {
            None => return Ok(Vec::new()),
            Some(Json::List(items)) => items,
            Some(_) => return Err(self.fault(list, Problem::NotUnderstood)),
        };
        let entry = |(index, item)| Self::of(format!("{list} {}", index + 1), item, known);
        items.iter().enumerate().map(entry).collect()
    }

    fn fault(&self, field: &str, problem: Problem) -> FileError {
        let place = if self.place.is_empty() {
            field.to_owned()
        } else {
            format!("{}, {field}", self.place)
        };
        FileError { place, problem }
    }

    fn required<T>(&self, field: &str, value: Option<T>) -> Result<T, FileError> {
        value.ok_or_else(|| self.fault(field, Problem::Missing))
    }

    /// The field as `understand` reads it.
    fn read<T>(
        &self,
        field: &str,
        understand: impl FnOnce(&Json) -> Option<T>,
    ) -> Result<Option<T>, FileError> {
        let Some(value) = self.get(field) else {
            return Ok(None);
        };
        match understand(value) {
            Some(value) => Ok(Some(value)),
            None => Err(self.fault(field, Problem::NotUnderstood)),
        }
    }

    fn word<T>(
        &self,
        field: &str,
        named: impl FnOnce(&str) -> Option<T>,
    ) -> Result<Option<T>, FileError> {
        self.read(field, |value| match value {
            Json::Text(text) => named(text),
            _ => None,
        })
    }

    fn date(&self, field: &str) -> Result<Option<Date>, FileError> {
        self.word(field, |text| text.parse().ok())
    }

    fn text(&self, field: &str) -> Result<Option<String>, FileError> {
        Ok(filled(self.word(field, |text| Some(text.to_owned()))?))
    }

    fn flag(&self, field: &str) -> Result<bool, FileError> {
        let flag = self.read(field, |value| match value {
            Json::Flag(flag) => Some(*flag),
            _ => None,
        })?;
        Ok(flag.unwrap_or(false))
    }

    /// Written in the unit of `number`.
    fn number(&self, field: &str, number: Number) -> Result<Option<u32>, FileError> {
        let value = self.read(field, |value| match value {
            Json::Number(number) => Some(*number),
            _ => None,
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        let high = number.high();
        if !(0.0..=f64::from(high)).contains(&value) {
            return Err(self.fault(field, Problem::OutOfRange { high }));
        }
        Ok(Some(number.of(value)))
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_file_is_read_with_its_units() {
        let file = r#"{
            "weeks": [
                {"monday": "2026-12-28", "hours": 6.75, "climb_m": 450, "longest_km": 21.1,
                 "phase": " Base ", "note": "", "key": true},
                {"monday": "2027-01-04", "hours": null, "lighter": true}
            ],
            "workouts": [
                {"day": "2027-01-03", "type": "run", "effort": "hard", "minutes": 50, "km": 8.4,
                 "climb_m": 120, "note": "6 x 4 min"},
                {"day": "2027-01-04", "type": "rest"}
            ],
            "dates": [
                {"name": "Lake Trail", "first_day": "2027-05-08", "kind": "race"},
                {"name": "Away", "first_day": "2026-12-30", "last_day": "2027-01-02",
                 "kind": "no_running", "note": "No shoes"}
            ]
        }"#;
        let plan = read(file.as_bytes()).unwrap();
        let first = WeekDraft {
            minutes: Some(405),
            climb: Some(450),
            longest: Some(21_100),
            phase: Some("Base".to_owned()),
            note: None,
            is_key: true,
            is_lighter: false,
            source: Source::Usual,
        };
        let second = WeekDraft {
            is_lighter: true,
            ..WeekDraft::default()
        };
        let weeks = [(date(2026, 12, 28), first), (date(2027, 1, 4), second)];
        assert_eq!(plan.weeks, weeks);
        let run = WorkoutDraft {
            day: date(2027, 1, 3),
            kind: Kind::Run,
            is_hard: true,
            minutes: Some(50),
            distance: Some(8400),
            climb: Some(120),
            note: Some("6 x 4 min".to_owned()),
        };
        assert_eq!(plan.workouts[0], run);
        assert!(!plan.workouts[1].is_hard);
        assert_eq!(plan.dates[0].last_day, date(2027, 5, 8));
        assert_eq!(plan.dates[1].kind, DateKind::TimeOff);
    }

    #[test]
    fn a_fault_is_named_with_its_place() {
        let fault = |file: &str| {
            let FileError { place, problem } = read(file.as_bytes()).unwrap_err();
            (place, problem)
        };
        let at = |place: &str, problem| (place.to_owned(), problem);
        assert_eq!(fault("{\n\"weeks\": [}"), at("line 2", Problem::NotJson));
        assert_eq!(fault("{}"), at("weeks", Problem::Missing));
        assert_eq!(
            fault(r#"{"weeks": 3}"#),
            at("weeks", Problem::NotUnderstood)
        );
        assert_eq!(
            fault(r#"{"weeks": [3]}"#),
            at("weeks 1", Problem::NotUnderstood)
        );

        let week = |fields: &str| fault(&format!(r#"{{"weeks": [{{{fields}}}]}}"#));
        let monday = |problem| at("weeks 1, monday", problem);
        assert_eq!(week(""), monday(Problem::Missing));
        assert_eq!(
            week(r#""monday": "2026-02-30""#),
            monday(Problem::NotUnderstood)
        );
        assert_eq!(
            week(r#""monday": "2026-12-29""#),
            monday(Problem::NotMonday)
        );
        let hours = |value: &str| week(&format!(r#""monday": "2026-12-28", "hours": {value}"#));
        assert_eq!(hours("\"6\""), at("weeks 1, hours", Problem::NotUnderstood));
        for value in ["-1", "100.5"] {
            let problem = Problem::OutOfRange { high: 100 };
            assert_eq!(hours(value), at("weeks 1, hours", problem));
        }

        // Nothing gets lost in silence.
        assert_eq!(fault("[]"), at("line 1", Problem::NotUnderstood));
        assert_eq!(fault(r#"{"week": []}"#), at("week", Problem::Unknown));
        let twice = r#"{"weeks": [], "weeks": []}"#;
        assert_eq!(fault(twice), at("weeks", Problem::Repeated));
        assert_eq!(
            week(r#""climb": 3"#),
            at("weeks 1, climb", Problem::Unknown)
        );
        let twice = r#""note": "a", "note": "b""#;
        assert_eq!(week(twice), at("weeks 1, note", Problem::Repeated));

        let with = |list: &str| {
            let week = r#"{"monday": "2026-12-28"}"#;
            fault(&format!(r#"{{"weeks": [{week}], {list}}}"#))
        };
        assert_eq!(
            fault(r#"{"weeks": [{"monday": "2026-12-28"}, {"monday": "2026-12-28"}]}"#),
            at("weeks 2, monday", Problem::Repeated)
        );
        assert_eq!(
            with(
                r#""workouts": [{"day": "2027-01-03", "type": "run"},
                {"day": "2027-01-04", "type": "run"}]"#
            ),
            at("workouts 2, day", Problem::OutsideWeeks)
        );
        assert_eq!(
            with(r#""workouts": [{"day": "2027-01-03", "type": "swim"}]"#),
            at("workouts 1, type", Problem::NotUnderstood)
        );
        for (field, value) in [("effort", r#""hard""#), ("minutes", "30"), ("climb_m", "5")] {
            let rest = format!(r#"{{"day": "2027-01-03", "type": "rest", "{field}": {value}}}"#);
            assert_eq!(
                with(&format!(r#""workouts": [{rest}]"#)),
                at(&format!("workouts 1, {field}"), Problem::OnRest)
            );
        }
        assert_eq!(
            with(r#""dates": [{"name": " ", "first_day": "2027-01-04", "kind": "note"}]"#),
            at("dates 1, name", Problem::Missing)
        );
        assert_eq!(
            with(
                r#""dates": [{"name": "Away", "first_day": "2027-01-04",
                "last_day": "2027-01-03", "kind": "note"}]"#
            ),
            at("dates 1, last_day", Problem::EndsBeforeStart)
        );
    }
}
