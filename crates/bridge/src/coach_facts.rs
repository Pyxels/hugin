//! What the other modules return, in the shape the coach takes it. Each call locks the store for
//! itself, so that the app does not wait for all of them. What changes in between is in the facts
//! or not, as if it had changed a moment later.

use hugin_checkins as checkins;
use hugin_coach as coach;
use hugin_habits as habits;
use hugin_nutrition::target::Goal;
use hugin_nutrition::{balance, days, log, plan as nutrition, training as calories, weight};
use hugin_store::{Store, day};
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::plan_adapting::{follow, of_body};
use crate::{BridgeError, Hugin};

/// What goes with a question.
pub(crate) fn facts(hugin: &Hugin, now: DateTime) -> Result<coach::Facts, BridgeError> {
    let today = day::of(now);
    let from = coach::first_day(today);
    let adapting = adapting(&hugin.store(), today)?;
    let typical = training::typical_weeks(&hugin.store())?;
    let plan = training::overview(&hugin.store(), today)?.items;
    let last_week = plan.iter().rev().find_map(|item| match item {
        training::Item::Week(week) => Some(week.monday),
        training::Item::Date(_) => None,
    });
    let dates = plan.into_iter().filter_map(|item| match item {
        training::Item::Date(date) if date.draft.last_day >= from => Some(key_date(date.draft)),
        _ => None,
    });
    let past = past(hugin, from, today, last_week, today)?;
    let load = training::load(&hugin.store(), today)?;
    let goal = nutrition::screen(&hugin.store(), today)?;
    let to_avoid = to_avoid(&hugin.store(), today)?;
    Ok(coach::Facts {
        now,
        past,
        dates: dates.collect(),
        typical_weeks: typical.into_iter().map(typical_week).collect(),
        adapting,
        load: load.map(self::load),
        goal: goal.map(|screen| coach::Goal {
            weekly_percent: match screen.choice.goal {
                Goal::Lose(percent) => -percent,
                Goal::Hold => 0.0,
                Goal::Gain(percent) => percent,
            },
            kcal: screen.outlook.mean.kcal,
            expenditure: screen.expenditure.kcal,
        }),
        training_calories: training_calories(&hugin.store(), today)?,
        to_avoid,
    })
}

/// The days from `from` to `to`, and their weeks and those until `last_week`.
pub(crate) fn past(
    hugin: &Hugin,
    from: Date,
    to: Date,
    last_week: Option<Date>,
    today: Date,
) -> Result<coach::Past, BridgeError> {
    // Once is enough for all that follows.
    drop(hugin.adapted(today)?);
    let weeks_to = last_week.map_or(to, |last| last.max(to));
    let monday = i32::from(from.weekday().to_monday_zero_offset());
    let by_hand = training::set_by_hand(&hugin.store())?;
    let mondays = from.saturating_sub(monday.days()).series(7.days());
    let weeks = mondays
        .take_while(|monday| *monday <= weeks_to)
        .map(|monday| week(&hugin.store(), monday, today, &by_hand));
    let weeks = weeks.collect::<Result<_, _>>()?;
    let habits = habits::records(&hugin.store(), from..=to, today)?;
    let marks = habits::marks(&hugin.store(), from..=to, today)?;
    let days = habits
        .into_iter()
        .zip(marks)
        .map(|((day, habits), (_, marks))| self::day(&hugin.store(), day, habits, marks));
    let days = days.collect::<Result<_, _>>()?;
    let weight = weight::history(&hugin.store(), weight::Range::All, today)?;
    Ok(coach::Past {
        weeks,
        days,
        weight: weight.and_then(|weight| {
            Some(coach::WeightTrend {
                start: weight.chart.start,
                values: weight.chart.trend.values,
                last_entry: weight.entries.first()?.day,
                weekly_change: weight.pace.kg(),
            })
        }),
    })
}

fn training_calories(
    store: &Store,
    today: Date,
) -> Result<Option<coach::TrainingCalories>, BridgeError> {
    let follows = calories::follows(store)? == Some(true);
    let days = if follows {
        calories::week(store, today)?
    } else {
        calories::suggestion(store, today)?
    };
    Ok((!days.is_empty()).then_some(coach::TrainingCalories { follows, days }))
}

fn adapting(store: &Store, today: Date) -> Result<Option<coach::Adapting>, BridgeError> {
    let last = checkins::last_condition(store, today)?;
    let adapting = training::adapt(store, today, of_body(last))?;
    follow(store, today)?;
    let amount = |amount: training::Amount| coach::Amount {
        minutes: amount.minutes,
        climb: amount.climb,
    };
    Ok(adapting.map(|adapting| {
        let missed = adapting.missed.into_iter();
        coach::Adapting {
            missed: missed
                .map(|missed| (missed.workout.draft.day, amount(missed.amount)))
                .collect(),
            added: amount(adapting.added),
            left_out: amount(adapting.left_out),
            held_back: adapting.held_back.into_iter().map(hold_back).collect(),
            is_put_back: adapting.is_put_back,
            is_off: adapting.is_off,
            signal: last.level.map(level).zip(last.level_on),
        }
    }))
}

fn hold_back(reason: training::HoldBack) -> coach::HoldBack {
    match reason {
        training::HoldBack::Amber | training::HoldBack::Red => coach::HoldBack::Signal,
        training::HoldBack::Pain => coach::HoldBack::Pain,
        training::HoldBack::TooFast(_) => coach::HoldBack::LoadTooFast,
    }
}

fn week(
    store: &Store,
    monday: Date,
    today: Date,
    by_hand: &[String],
) -> Result<coach::WeekFacts, BridgeError> {
    let page = training::week(store, monday, today)?;
    let actual = training::week_actual(store, monday, today)?;
    let (draft, typical_week) = match page.state {
        training::WeekState::InPlan {
            week, filled_from, ..
        } => (week, filled_from),
        _ => Default::default(),
    };
    let (workouts, extra): (Vec<_>, Vec<_>) = actual
        .days
        .into_iter()
        .map(|day| (day.workouts, day.extra))
        .unzip();
    Ok(coach::WeekFacts {
        monday,
        phase: draft.phase,
        note: draft.note,
        is_key: draft.is_key,
        is_lighter: draft.is_lighter,
        typical_week,
        totals: actual.totals.map(|totals| coach::Totals {
            is_known: totals.is_known,
            minutes: progress(totals.minutes),
            climb: progress(totals.climb),
            longest: progress(totals.longest),
            distance: progress(totals.distance),
        }),
        done: actual.done.map(|done| coach::Done {
            minutes: done.minutes,
            distance: done.distance,
            climb: done.climb,
            load: done.load,
        }),
        easy_share: actual.easy_share.map(|share| coach::EasyShare {
            easy: share.easy.share * 100.0,
            medium: share.medium.share * 100.0,
            hard: share.hard.share * 100.0,
        }),
        hints: page.hints.into_iter().map(hint).collect(),
        workouts: workouts
            .into_iter()
            .flatten()
            .map(|actual| workout(actual, by_hand))
            .collect(),
        extra: extra.into_iter().flatten().map(activity).collect(),
    })
}

fn to_avoid(store: &Store, today: Date) -> Result<Vec<coach::ToAvoid>, BridgeError> {
    let rows = habits::day(store, today, today)?.avoid.into_iter();
    let rows = rows.map(|row| coach::ToAvoid {
        name: row.name,
        goal: match row.avoided.goal {
            habits::Goal::FreeDays(days) => coach::AvoidGoal::FreeDays(days),
            habits::Goal::AtMost(times) => coach::AvoidGoal::AtMost(times),
        },
        this_week: match row.avoided.week {
            habits::AvoidWeek::Used { used, limit } => coach::AvoidWeek::Used { used, limit },
            habits::AvoidWeek::Free(days) => coach::AvoidWeek::Free(days),
        },
        streak: match row.streak {
            habits::Streak::Days(count) | habits::Streak::Weeks(count) => count,
        },
        days_since: row.avoided.days_since,
    });
    Ok(rows.collect())
}

fn day(
    store: &Store,
    day: Date,
    habits: Vec<habits::Record>,
    marks: Vec<habits::Mark>,
) -> Result<coach::Day, BridgeError> {
    let check_ins = checkins::day(store, day)?;
    let mark = days::marked(store, day)?;
    let habits = habits.into_iter().map(|record| coach::Habit {
        id: record.id,
        name: record.name,
        is_done: record.done,
        times_a_week: record.times_a_week,
    });
    let marks = marks.into_iter().map(|mark| coach::Mark {
        id: mark.id,
        name: mark.name,
        times: mark.times,
    });
    Ok(coach::Day {
        day,
        morning: check_ins.morning.map(check_in),
        evening: check_ins.evening.map(check_in),
        signal: check_ins.signal.map(|signal| level(signal.level)),
        kcal: log::summary(store, day)?.map(|totals| totals.kcal),
        kcal_target: balance::target(store, day)?.map(|target| target.kcal),
        is_log_incomplete: mark == Some(days::Mark::Incomplete),
        is_fasted: mark == Some(days::Mark::Fasted),
        habits: habits.collect(),
        marks: marks.collect(),
    })
}

/// What the ready questions depend on.
pub(crate) fn moment(store: &Store, now: DateTime) -> Result<coach::Moment, BridgeError> {
    let today = day::of(now);
    let tomorrow = today.saturating_add(1.day());
    let days = training::week_actual(store, tomorrow, today)?.days;
    let workouts = days.into_iter().filter(|day| day.day == tomorrow);
    let workouts = workouts.flat_map(|day| day.workouts);
    let is_ahead =
        |w: &training::WorkoutActual| matches!(w.outcome, Some(training::Outcome::Ahead));
    let (flag, pain) = morning(store, today)?;
    Ok(coach::Moment {
        now,
        has_plan: training::has_plan(store)?,
        has_activities: hugin_garmin::has_data(store)?,
        flag,
        pain,
        growth: training::load(store, today)?.map(|load| growth(load.growth)),
        tomorrow: workouts
            .filter(is_ahead)
            .map(|w| (workout_kind(&w.workout), w.workout.draft.is_hard))
            .collect(),
        race: training::next_race(store, today)?.map(|race| race.first_day),
    })
}

/// The first value out of its normal range in the signal of `day`, and the pain.
pub(crate) fn morning(
    store: &Store,
    day: Date,
) -> Result<(Option<coach::Flag>, Option<coach::Pain>), BridgeError> {
    let found = checkins::day(store, day)?;
    let readings = found.signal.into_iter().flat_map(|signal| signal.readings);
    let flagged = readings.into_iter().find(|reading| reading.flagged);
    let flag = flagged.map(|reading| match reading.measure {
        checkins::Measure::SleepMinutes | checkins::Measure::SleepScore => coach::Flag::Night,
        checkins::Measure::Hrv => coach::Flag::Hrv,
        checkins::Measure::RestingHeartRate => coach::Flag::HeartRate,
        checkins::Measure::BodyBattery => coach::Flag::BodyBattery,
    });
    let pain = found.morning.and_then(|morning| morning.pain);
    Ok((flag, pain.map(self::pain)))
}

/// A function that maps an enum to one with the same plain variants. Neither is of this crate, so
/// it cannot be a `From`.
macro_rules! mapping {
    ($name:ident, $from:ty => $to:ty: $($variant:ident)*) => {
        fn $name(value: $from) -> $to {
            match value {
                $(<$from>::$variant => <$to>::$variant,)*
            }
        }
    };
}

mapping!(kind, training::Kind => coach::Kind: Run Hike Touring Bike Strength Rest Other);
mapping!(growth, training::Growth => coach::Growth: Steady Rising TooFast);
mapping!(pain, checkins::Pain => coach::Pain: None Minor Noticeable);
mapping!(level, checkins::Level => coach::Level: Green Amber Red);

fn workout_kind(workout: &training::Workout) -> coach::Kind {
    match workout.race {
        Some(_) => coach::Kind::Race,
        None => kind(workout.draft.kind),
    }
}

fn load(load: training::Load) -> coach::Load {
    coach::Load {
        ratio: load.ratio,
        growth: growth(load.growth),
    }
}

fn key_date(date: training::DateDraft) -> coach::KeyDate {
    coach::KeyDate {
        name: date.name,
        first_day: date.first_day,
        last_day: date.last_day,
        kind: match date.kind {
            training::DateKind::Race => coach::Aim::Race,
            training::DateKind::TimeOff => coach::Aim::NoRunning,
            training::DateKind::Note => coach::Aim::Note,
        },
        sport: date.sport.map(kind),
        sizes: coach::Sizes {
            minutes: date.minutes,
            distance: date.distance,
            climb: date.climb,
        },
        note: date.note,
    }
}

fn typical_week(week: training::TypicalWeek) -> coach::TypicalWeek {
    let workouts = week.draft.workouts.into_iter();
    coach::TypicalWeek {
        name: week.draft.name,
        is_usual: week.is_usual,
        workouts: workouts
            .map(|workout| coach::TypicalWorkout {
                weekday: workout.weekday,
                kind: kind(workout.kind),
                is_hard: workout.is_hard,
                is_long: workout.is_long,
                sizes: coach::Sizes {
                    minutes: workout.minutes,
                    distance: workout.distance,
                    climb: workout.climb,
                },
                note: workout.note,
            })
            .collect(),
    }
}

fn progress(progress: training::Progress) -> coach::Progress {
    coach::Progress {
        target: progress.target,
        done: progress.done,
        planned: progress.planned,
        off: progress.off,
        lacks_planned: progress.lacks_planned,
        lacks_done: progress.lacks_done,
    }
}

fn hint(hint: training::Hint) -> coach::Hint {
    match hint {
        training::Hint::MoreMinutes { percent } => coach::Hint::MoreMinutes { percent },
        training::Hint::MoreClimb { percent } => coach::Hint::MoreClimb { percent },
        training::Hint::NoLighterWeek { weeks } => coach::Hint::NoLighterWeek { weeks },
    }
}

fn workout(actual: training::WorkoutActual, by_hand: &[String]) -> coach::Workout {
    let kind = workout_kind(&actual.workout);
    let training::Workout {
        id, draft, planned, ..
    } = actual.workout;
    coach::Workout {
        day: draft.day,
        kind,
        is_hard: draft.is_hard,
        sizes: sizes(&draft),
        planned: planned.map(|planned| (planned.is_hard, sizes(&planned))),
        is_by_hand: by_hand.contains(&id),
        note: draft.note,
        outcome: actual.outcome.map(outcome),
    }
}

fn sizes(draft: &training::WorkoutDraft) -> coach::Sizes {
    coach::Sizes {
        minutes: draft.minutes,
        distance: draft.distance,
        climb: draft.climb,
    }
}

fn outcome(outcome: training::Outcome) -> coach::Outcome {
    match outcome {
        training::Outcome::Ahead => coach::Outcome::Ahead,
        training::Outcome::Waiting => coach::Outcome::Waiting,
        training::Outcome::Unknown => coach::Outcome::Unknown,
        training::Outcome::Skipped => coach::Outcome::Skipped,
        training::Outcome::NotDone => coach::Outcome::NotDone,
        training::Outcome::Done {
            activity,
            is_shorter,
            is_faster,
        } => coach::Outcome::Done {
            activity: activity.map(self::activity),
            is_shorter,
            is_faster,
        },
    }
}

fn activity(activity: training::Activity) -> coach::Activity {
    coach::Activity {
        day: activity.day,
        kind: kind(activity.kind),
        load: activity.load,
        sizes: coach::Sizes {
            minutes: activity.minutes(),
            distance: activity.distance(),
            climb: activity.climb(),
        },
        sport: activity.sport,
    }
}

fn check_in(check_in: checkins::CheckIn) -> coach::CheckIn {
    coach::CheckIn {
        rating: check_in.rating,
        pain: check_in.pain.map(pain),
        place: check_in.place,
        tags: check_in.tags.into_iter().map(|tag| tag.name).collect(),
        note: check_in.note,
    }
}
