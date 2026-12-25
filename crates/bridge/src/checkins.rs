//! The check-ins of the morning and the evening: their card on Today, the sheet that asks one
//! question at a time, the month of past ones, the tags and the reminders.

use hugin_checkins::{self as checkins, CheckInError, Due, Next, Part, Step, Todo};
use hugin_habits as habits;
use hugin_nutrition::{days, log, plate, weight};
use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use uuid::Uuid;

use crate::food::Meal;
use crate::habits::{HabitRow, HabitToAvoid, rows};
use crate::weight::WeightForm;
use crate::{BridgeError, Hugin, now};

#[derive(Clone, Copy, uniffi::Enum)]
pub enum CheckInPart {
    Morning,
    Evening,
}

#[derive(uniffi::Record)]
pub struct CheckInCard {
    pub day: Date,
    pub part: CheckInPart,
    pub state: CheckInCardState,
    /// Whether the first question has no answer yet, which the card can take.
    pub is_rating_open: bool,
    pub hurts: bool,
}

#[derive(uniffi::Enum)]
pub enum CheckInCardState {
    NotBegun,
    Begun,
    /// Finished, but last night is not here yet.
    AwaitsNight,
    /// Last night came after it was finished.
    Signal {
        signal: MorningSignal,
    },
}

#[derive(uniffi::Record)]
pub struct MorningSignal {
    pub level: SignalLevel,
    /// One of each measure.
    pub readings: Vec<SignalReading>,
}

#[derive(uniffi::Enum)]
pub enum SignalLevel {
    Green,
    Amber,
    Red,
}

#[derive(uniffi::Record)]
pub struct SignalReading {
    pub measure: SignalMeasure,
    /// None when it is missing.
    pub value: Option<u32>,
    /// The normal range, both ends included. None while it is not known.
    pub normal: Option<NormalRange>,
    pub flagged: bool,
    /// Whether a flagged value is above its normal range, not below it.
    pub is_high: bool,
}

#[derive(uniffi::Record)]
pub struct NormalRange {
    pub low: Option<u32>,
    pub high: Option<u32>,
}

#[derive(uniffi::Enum)]
pub enum SignalMeasure {
    SleepMinutes,
    SleepScore,
    /// In milliseconds.
    Hrv,
    RestingHeartRate,
    /// The highest of the day.
    BodyBattery,
}

#[derive(Clone, Copy, PartialEq, uniffi::Enum)]
pub enum CheckInStep {
    Rating,
    /// Only for who says that something hurts.
    Pain,
    Place,
    Weight,
    /// Which of the habits to avoid happened.
    Avoid,
    /// The tags and the note.
    Notes,
    /// The habits, the plate and the meals still open.
    Open,
    /// What a morning ends with. Not a question.
    Result,
}

#[derive(uniffi::Enum)]
pub enum CheckInPain {
    None,
    Minor,
    Noticeable,
}

#[derive(uniffi::Enum)]
pub enum CheckInAnswer {
    /// 1 to 5.
    Rating {
        rating: u8,
    },
    Pain {
        pain: CheckInPain,
    },
    Place {
        place: String,
    },
    Weight {
        kg: f64,
    },
    Note {
        note: String,
    },
}

/// All a check-in asks and what is answered.
#[derive(uniffi::Record)]
pub struct CheckInSheet {
    /// The questions that apply, in order. One that is done stays on screen all the same.
    pub steps: Vec<CheckInStep>,
    pub check_in: Option<CheckIn>,
    /// To choose from.
    pub places: Vec<String>,
    pub weight: WeightForm,
    pub tags: Vec<CheckInTag>,
    /// Due or done on the day.
    pub habits: Vec<HabitRow>,
    pub avoid: Vec<HabitToAvoid>,
    /// The main meals without an entry.
    pub open_meals: Vec<Meal>,
    /// How many foods wait on the plate. 0 for a day it is no longer logged to.
    pub on_plate: u32,
    /// Whether the day is marked as not all logged. None without a goal and on a
    /// fasted day.
    pub is_food_incomplete: Option<bool>,
    /// None before the morning is finished and without its night.
    pub signal: Option<MorningSignal>,
}

#[derive(uniffi::Record)]
pub struct CheckIn {
    /// 1 to 5. None while only the pain was told.
    pub rating: Option<u8>,
    /// None only on a morning from before it was told with the first answer.
    pub pain: Option<CheckInPain>,
    pub place: Option<String>,
    /// The names of its tags, hidden ones too.
    pub tags: Vec<String>,
    pub note: Option<String>,
    pub is_finished: bool,
}

/// A tag, and whether the day has it.
#[derive(uniffi::Record)]
pub struct CheckInTag {
    pub id: String,
    pub name: String,
    pub chosen: bool,
}

/// A tag in the settings.
#[derive(uniffi::Record)]
pub struct CheckInTagSetting {
    pub id: String,
    pub name: String,
    pub hidden: bool,
    /// Whether it can be renamed and deleted.
    pub is_own: bool,
}

#[derive(uniffi::Record)]
pub struct CheckInMonthDay {
    pub day: Date,
    /// How the day was, 1 to 5.
    pub rating: Option<u8>,
    /// Also true with only a morning.
    pub has_check_in: bool,
    pub is_future: bool,
}

#[derive(uniffi::Record)]
pub struct CheckInDay {
    pub morning: Option<CheckIn>,
    pub evening: Option<CheckIn>,
    /// None before the morning is finished and without its night.
    pub signal: Option<MorningSignal>,
}

#[derive(uniffi::Enum)]
pub enum MoodSpan {
    FourWeeks,
    ThreeMonths,
    Year,
}

/// Averages from 1 to 5, None without a rating.
#[derive(uniffi::Record)]
pub struct Mood {
    pub points: Vec<MoodPoint>,
    /// Of the whole span.
    pub morning: Option<f64>,
    pub evening: Option<f64>,
}

/// A day, or a week with its first and last day.
#[derive(uniffi::Record)]
pub struct MoodPoint {
    pub first: Date,
    pub last: Date,
    pub morning: Option<f64>,
    pub evening: Option<f64>,
}

/// What goes with the mood: its average with the topic and without it.
#[derive(uniffi::Record)]
pub struct MoodComparison {
    pub topic: MoodTopic,
    pub with_topic: MoodAverage,
    pub without: MoodAverage,
}

#[derive(uniffi::Record)]
pub struct MoodAverage {
    pub average: f64,
    pub days: u32,
}

/// See [`checkins::Topic`].
#[derive(uniffi::Enum)]
pub enum MoodTopic {
    Sleep,
    Signal,
    Workout,
    Habit { name: String },
    Avoided { name: String },
    Tag { name: String },
}

/// An instant with what the phone's clock shows at it.
#[derive(uniffi::Record)]
pub struct PhoneTime {
    /// UTC milliseconds.
    pub at: i64,
    pub local: DateTime,
}

/// What is known of the phone's alarm clock. The app keeps it between two calls.
#[derive(uniffi::Record)]
pub struct PhoneAlarms {
    pub rang: Option<DateTime>,
    pub dropped: Option<DateTime>,
    pub next: Option<PhoneTime>,
}

#[derive(uniffi::Record)]
pub struct Reminders {
    /// To keep for the next call.
    pub alarms: PhoneAlarms,
    pub next: Vec<Reminder>,
}

#[derive(uniffi::Record)]
pub struct Reminder {
    pub part: CheckInPart,
    /// The day its check-in counts for.
    pub day: Date,
    pub at: DateTime,
}

#[uniffi::export]
impl Hugin {
    /// None while none is due.
    pub fn check_in_card(
        &self,
        at: DateTime,
        has_garmin_key: bool,
    ) -> Result<Option<CheckInCard>, BridgeError> {
        let card = checkins::card(&self.store(), at, has_garmin_key)?;
        Ok(card.map(|card| CheckInCard {
            day: card.due.day,
            part: card.due.part.into(),
            is_rating_open: card.is_rating_open,
            hurts: card.hurts,
            state: card.state.into(),
        }))
    }

    /// Takes the card away for its day and silences the reminder.
    pub fn dismiss_check_in(&self, day: Date, part: CheckInPart) -> Result<(), BridgeError> {
        Ok(checkins::dismiss(&self.store(), day, part.into())?)
    }

    /// Takes back `dismiss_check_in`.
    pub fn bring_back_check_in(&self, day: Date, part: CheckInPart) -> Result<(), BridgeError> {
        Ok(checkins::bring_back(&self.store(), day, part.into())?)
    }

    /// `visited` are the steps the sheet has shown, the present one last. `at` is the local time,
    /// here and below.
    pub fn check_in_sheet(
        &self,
        day: Date,
        part: CheckInPart,
        visited: Vec<CheckInStep>,
        at: DateTime,
    ) -> Result<CheckInSheet, BridgeError> {
        let store = self.store();
        let part = part.into();
        let today = at.date();
        let check_in = checkins::check_in(&store, day, part)?;
        let weight = weight::form(&store, day)?;
        let habits = habits_of(&store, day, part, at)?;
        let open_meals = days::open_meals(&store, day)?;
        let on_plate = on_plate(&store, day, at)?;
        let visited: Vec<_> = visited.iter().filter_map(|step| step.question()).collect();
        let todo = todo_of(&weight, &habits, &open_meals, on_plate);
        let steps = checkins::steps(part, check_in.as_ref(), todo, &visited);
        Ok(CheckInSheet {
            steps: steps.into_iter().map(Into::into).collect(),
            check_in: check_in.map(Into::into),
            places: checkins::places(&store)?,
            weight: weight.into(),
            tags: checkins::choices(&store, day)?
                .into_iter()
                .map(|choice| CheckInTag {
                    id: choice.tag.id,
                    name: choice.tag.name,
                    chosen: choice.chosen,
                })
                .collect(),
            habits: rows(habits.due, day, today),
            avoid: habits.avoid.into_iter().map(Into::into).collect(),
            open_meals: open_meals.into_iter().map(Into::into).collect(),
            on_plate,
            is_food_incomplete: days::incomplete(&store, today, day)?,
            signal: checkins::day(&store, day)?.signal.map(Into::into),
        })
    }

    /// The step a check-in goes on at when it is opened. Finishes one that has nothing left to
    /// ask; None when its sheet can close.
    pub fn continue_check_in(
        &self,
        day: Date,
        part: CheckInPart,
        at: DateTime,
    ) -> Result<Option<CheckInStep>, BridgeError> {
        let store = self.store();
        let check_in = checkins::check_in(&store, day, part.into())?;
        let todo = todo(&store, day, part.into(), at)?;
        let steps = checkins::steps(part.into(), check_in.as_ref(), todo, &[]);
        let next = checkins::open_at(part.into(), &steps, check_in.as_ref());
        go_on(&store, day, part, next)
    }

    /// Saves an answer and returns the next step. Finishes the check-in after its last one; None
    /// when its sheet can close.
    pub fn answer_check_in(
        &self,
        day: Date,
        part: CheckInPart,
        answer: CheckInAnswer,
        at: DateTime,
    ) -> Result<Option<CheckInStep>, BridgeError> {
        let store = self.store();
        let today = at.date();
        let step = match answer {
            CheckInAnswer::Rating { rating } => {
                let id = Uuid::now_v7();
                checkins::set_rating(&store, id, now(), today, day, part.into(), rating)?;
                Step::Rating
            }
            CheckInAnswer::Pain { pain } => {
                let id = Uuid::now_v7();
                checkins::set_pain(&store, id, now(), today, day, pain.into())?;
                Step::Pain
            }
            CheckInAnswer::Place { place } => {
                checkins::set_place(&store, now(), day, &place)?;
                Step::Place
            }
            CheckInAnswer::Weight { kg } => {
                weight::save(&store, Uuid::now_v7(), now(), today, day, kg)?;
                checkins::pass(&store, now(), day, part.into(), Step::Weight)?;
                Step::Weight
            }
            CheckInAnswer::Note { note } => {
                checkins::set_note(&store, now(), day, &note)?;
                checkins::pass(&store, now(), day, part.into(), Step::Notes)?;
                Step::Notes
            }
        };
        after(&store, day, part, step, at)
    }

    /// Leaves a step with Next or Skip and returns the next one, like `answer_check_in`.
    pub fn pass_check_in_step(
        &self,
        day: Date,
        part: CheckInPart,
        step: CheckInStep,
        at: DateTime,
    ) -> Result<Option<CheckInStep>, BridgeError> {
        let Some(step) = step.question() else {
            return Ok(None);
        };
        let store = self.store();
        checkins::pass(&store, now(), day, part.into(), step)?;
        after(&store, day, part, step, at)
    }

    pub fn set_check_in_tag(
        &self,
        day: Date,
        tag_id: String,
        chosen: bool,
    ) -> Result<(), BridgeError> {
        let id = Uuid::now_v7();
        Ok(checkins::set_tag(
            &self.store(),
            id,
            now(),
            day,
            &tag_id,
            chosen,
        )?)
    }

    /// Adds a tag of the user's own and chooses it for the day.
    pub fn add_check_in_tag(&self, day: Date, name: String) -> Result<(), BridgeError> {
        let store = self.store();
        let id = checkins::add_tag(&store, Uuid::now_v7(), now(), &name)?;
        Ok(checkins::set_tag(
            &store,
            Uuid::now_v7(),
            now(),
            day,
            &id,
            true,
        )?)
    }

    /// Keeps a note whose step is left without Next.
    pub fn save_check_in_note(&self, day: Date, note: String) -> Result<(), BridgeError> {
        Ok(checkins::set_note(&self.store(), now(), day, &note)?)
    }

    pub fn delete_check_in(&self, day: Date, part: CheckInPart) -> Result<(), BridgeError> {
        Ok(checkins::delete(&self.store(), now(), day, &[part.into()])?)
    }

    /// Every day of the month `day` is in.
    pub fn check_in_month(
        &self,
        day: Date,
        today: Date,
    ) -> Result<Vec<CheckInMonthDay>, BridgeError> {
        let days = checkins::month(&self.store(), day)?;
        Ok(days
            .into_iter()
            .map(|d| CheckInMonthDay {
                day: d.day,
                rating: d.rating,
                has_check_in: d.has_check_in,
                is_future: d.day > today,
            })
            .collect())
    }

    pub fn check_in_day(&self, day: Date) -> Result<CheckInDay, BridgeError> {
        let found = checkins::day(&self.store(), day)?;
        Ok(CheckInDay {
            morning: found.morning.map(Into::into),
            evening: found.evening.map(Into::into),
            signal: found.signal.map(Into::into),
        })
    }

    pub fn mood(&self, span: MoodSpan, today: Date) -> Result<Mood, BridgeError> {
        let mood = checkins::mood(&self.store(), span.into(), today)?;
        let points = mood.points.into_iter().map(|point| MoodPoint {
            first: point.first,
            last: point.last,
            morning: point.morning,
            evening: point.evening,
        });
        Ok(Mood {
            points: points.collect(),
            morning: mood.morning,
            evening: mood.evening,
        })
    }

    /// The largest difference first.
    pub fn mood_comparisons(&self, today: Date) -> Result<Vec<MoodComparison>, BridgeError> {
        let store = self.store();
        let days = checkins::compared_days(today);
        let habits = habits::followed(&store, days, today)?.into_iter();
        let habits = habits.map(|habit| checkins::Group {
            topic: match habit.is_avoided {
                true => checkins::Topic::Avoided(habit.name),
                false => checkins::Topic::Habit(habit.name),
            },
            days: habit.days,
        });
        let found = checkins::comparisons(&store, today, habits.collect())?;
        let found = found.into_iter().map(|comparison| MoodComparison {
            topic: comparison.topic.into(),
            with_topic: comparison.with.into(),
            without: comparison.without.into(),
        });
        Ok(found.collect())
    }

    pub fn check_in_tags(&self) -> Result<Vec<CheckInTagSetting>, BridgeError> {
        let tags = checkins::tags(&self.store())?;
        Ok(tags
            .into_iter()
            .map(|tag| CheckInTagSetting {
                is_own: tag.is_own(),
                id: tag.id,
                name: tag.name,
                hidden: tag.hidden,
            })
            .collect())
    }

    /// Stops offering a tag, or offers it again. Days that have it keep it.
    pub fn hide_check_in_tag(&self, id: String, hidden: bool) -> Result<(), BridgeError> {
        Ok(checkins::hide_tag(&self.store(), now(), &id, hidden)?)
    }

    /// Renames one of the user's own, also on the days that have it.
    pub fn rename_check_in_tag(&self, id: String, name: String) -> Result<(), BridgeError> {
        Ok(checkins::rename_tag(&self.store(), now(), &id, &name)?)
    }

    /// Deletes one of the user's own. Days that have it keep it.
    pub fn delete_check_in_tag(&self, id: String) -> Result<(), BridgeError> {
        Ok(checkins::delete_tag(&self.store(), now(), &id)?)
    }

    /// When to remind next. To be called whenever the phone's alarm or clock, a check-in or the
    /// settings change, with the `alarms` the last call returned.
    pub fn next_reminders(
        &self,
        alarms: PhoneAlarms,
        now: PhoneTime,
        next_alarm: Option<PhoneTime>,
    ) -> Result<Reminders, BridgeError> {
        let store = self.store();
        let settings = checkins::reminder_settings(&store)?;
        let now = checkins::Moment::from(now);
        let alarms = checkins::Alarms::from(alarms).update(now, next_alarm.map(Into::into));
        // Before 4:00 the evening is that of the day before.
        let from = now.local.date().saturating_sub(1.day());
        let morning = if settings.morning {
            let settled = checkins::settled(&store, Part::Morning, from)?;
            let (minutes, fixed) = (settings.minutes, settings.morning_at);
            checkins::next_morning(now.local, alarms, minutes, fixed, &settled)
        } else {
            None
        };
        let evening = if settings.evening {
            let settled = checkins::settled(&store, Part::Evening, from)?;
            checkins::next_evening(now.local, settings.evening_at, &settled)
        } else {
            None
        };
        let reminder = |part, at: Option<DateTime>| {
            at.map(|at| Reminder {
                part: CheckInPart::from(part),
                day: checkins::day_of(part, at),
                at,
            })
        };
        let next = [
            reminder(Part::Morning, morning),
            reminder(Part::Evening, evening),
        ];
        Ok(Reminders {
            alarms: alarms.into(),
            next: next.into_iter().flatten().collect(),
        })
    }

    /// See [`checkins::needs_reminder`].
    pub fn needs_reminder(
        &self,
        day: Date,
        part: CheckInPart,
        now: DateTime,
        is_late: bool,
    ) -> Result<bool, BridgeError> {
        let due = Due {
            day,
            part: part.into(),
        };
        Ok(checkins::needs_reminder(&self.store(), due, now, is_late)?)
    }
}

fn habits_of(
    store: &Store,
    day: Date,
    part: Part,
    at: DateTime,
) -> Result<habits::Day, BridgeError> {
    let as_of = checkins::due_as_of(Due { day, part }, at);
    Ok(habits::day(store, day, as_of)?)
}

fn todo(store: &Store, day: Date, part: Part, at: DateTime) -> Result<Todo, BridgeError> {
    Ok(todo_of(
        &weight::form(store, day)?,
        &habits_of(store, day, part, at)?,
        &days::open_meals(store, day)?,
        on_plate(store, day, at)?,
    ))
}

/// The plate has no day of its own. It belongs to a check-in on one of the days it is offered for.
fn on_plate(store: &Store, day: Date, at: DateTime) -> Result<u32, BridgeError> {
    let is_offered = log::places(at).iter().any(|place| place.day == day);
    Ok(if is_offered { plate::count(store)? } else { 0 })
}

fn todo_of(
    weight: &weight::Form,
    habits: &habits::Day,
    open_meals: &[log::Meal],
    on_plate: u32,
) -> Todo {
    Todo {
        weight_missing: !weight.logged,
        anything_open: habits.due.iter().any(|habit| !habit.done)
            || !open_meals.is_empty()
            || on_plate > 0,
        anything_to_avoid: !habits.avoid.is_empty(),
    }
}

/// What follows `step`, for the sheet.
fn after(
    store: &Store,
    day: Date,
    part: CheckInPart,
    step: Step,
    at: DateTime,
) -> Result<Option<CheckInStep>, BridgeError> {
    let check_in = checkins::check_in(store, day, part.into())?;
    let todo = todo(store, day, part.into(), at)?;
    let steps = checkins::steps(part.into(), check_in.as_ref(), todo, &[]);
    let next = checkins::after(&steps, check_in.as_ref(), step);
    go_on(store, day, part, next)
}

fn go_on(
    store: &Store,
    day: Date,
    part: CheckInPart,
    next: Next,
) -> Result<Option<CheckInStep>, BridgeError> {
    match next {
        Next::Ask(step) => return Ok(Some(step.into())),
        Next::Finish => checkins::finish(store, now(), day, part.into())?,
        Next::Result => {}
    }
    Ok(match part {
        CheckInPart::Morning => Some(CheckInStep::Result),
        CheckInPart::Evening => None,
    })
}

impl CheckInStep {
    /// None for what is none.
    fn question(self) -> Option<Step> {
        Some(match self {
            Self::Rating => Step::Rating,
            Self::Pain => Step::Pain,
            Self::Place => Step::Place,
            Self::Weight => Step::Weight,
            Self::Avoid => Step::Avoid,
            Self::Notes => Step::Notes,
            Self::Open => Step::Open,
            Self::Result => return None,
        })
    }
}

impl From<CheckInError> for BridgeError {
    fn from(e: CheckInError) -> Self {
        match e {
            CheckInError::FutureDay => Self::FutureDay,
            CheckInError::TagNameTaken => Self::TagNameTaken,
            // The screens offer nothing that leads to the others.
            CheckInError::Sqlite(_)
            | CheckInError::RatingOutOfRange
            | CheckInError::NotBegun
            | CheckInError::TagNameMissing => Self::Store(e.to_string()),
        }
    }
}

impl From<checkins::CheckIn> for CheckIn {
    fn from(check_in: checkins::CheckIn) -> Self {
        Self {
            rating: check_in.rating,
            pain: check_in.pain.map(Into::into),
            place: check_in.place,
            tags: check_in.tags.into_iter().map(|tag| tag.name).collect(),
            note: check_in.note,
            is_finished: check_in.finished,
        }
    }
}

impl From<checkins::CardState> for CheckInCardState {
    fn from(state: checkins::CardState) -> Self {
        match state {
            checkins::CardState::NotBegun => Self::NotBegun,
            checkins::CardState::Begun => Self::Begun,
            checkins::CardState::AwaitsNight => Self::AwaitsNight,
            checkins::CardState::Signal(signal) => Self::Signal {
                signal: signal.into(),
            },
        }
    }
}

impl From<checkins::Signal> for MorningSignal {
    fn from(signal: checkins::Signal) -> Self {
        Self {
            level: signal.level.into(),
            readings: signal
                .readings
                .into_iter()
                .map(|reading| SignalReading {
                    measure: reading.measure.into(),
                    value: reading.value,
                    normal: reading.normal.map(|normal| NormalRange {
                        low: normal.low,
                        high: normal.high,
                    }),
                    flagged: reading.flagged,
                    is_high: reading.is_high(),
                })
                .collect(),
        }
    }
}

impl From<checkins::Side> for MoodAverage {
    fn from(side: checkins::Side) -> Self {
        Self {
            average: side.average,
            days: side.days,
        }
    }
}

impl From<checkins::Topic> for MoodTopic {
    fn from(topic: checkins::Topic) -> Self {
        match topic {
            checkins::Topic::Sleep => Self::Sleep,
            checkins::Topic::Signal => Self::Signal,
            checkins::Topic::Workout => Self::Workout,
            checkins::Topic::Habit(name) => Self::Habit { name },
            checkins::Topic::Avoided(name) => Self::Avoided { name },
            checkins::Topic::Tag(name) => Self::Tag { name },
        }
    }
}

impl From<checkins::Moment> for PhoneTime {
    fn from(moment: checkins::Moment) -> Self {
        Self {
            at: moment.at,
            local: moment.local,
        }
    }
}

impl From<PhoneTime> for checkins::Moment {
    fn from(time: PhoneTime) -> Self {
        Self {
            at: time.at,
            local: time.local,
        }
    }
}

impl From<checkins::Alarms> for PhoneAlarms {
    fn from(alarms: checkins::Alarms) -> Self {
        Self {
            rang: alarms.rang,
            dropped: alarms.dropped,
            next: alarms.next.map(Into::into),
        }
    }
}

impl From<PhoneAlarms> for checkins::Alarms {
    fn from(alarms: PhoneAlarms) -> Self {
        Self {
            rang: alarms.rang,
            dropped: alarms.dropped,
            next: alarms.next.map(Into::into),
        }
    }
}

same_variants!(Part => CheckInPart: Morning Evening);
same_variants!(CheckInPart => Part: Morning Evening);
same_variants!(Step => CheckInStep: Rating Pain Place Weight Avoid Notes Open);
same_variants!(checkins::Pain => CheckInPain: None Minor Noticeable);
same_variants!(CheckInPain => checkins::Pain: None Minor Noticeable);
same_variants!(MoodSpan => checkins::Span: FourWeeks ThreeMonths Year);
same_variants!(checkins::Level => SignalLevel: Green Amber Red);
same_variants!(checkins::Measure => SignalMeasure:
    SleepMinutes SleepScore Hrv RestingHeartRate BodyBattery);
