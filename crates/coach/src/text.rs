//! The facts in words for Claude, with every sum and average it could need.

use hugin_store::day;
use jiff::civil::{Date, DateTime};

use crate::facts::{
    Activity, Adapting, Aim, Amount, AvoidGoal, AvoidWeek, CheckIn, Day, Done, Facts, Growth, Hint,
    HoldBack, KeyDate, Kind, Level, Load, Outcome, Pain, Past, Progress, Sizes, ToAvoid, Totals,
    TypicalWeek, TypicalWorkout, Watch, WeekFacts, WeightTrend, Workout,
};

/// One part of what goes with a question. It is sent again only when it changed.
#[derive(Debug, PartialEq)]
pub(crate) struct Section {
    pub heading: &'static str,
    body: String,
}

impl Section {
    pub fn new(heading: &'static str, lines: Vec<String>) -> Self {
        Self {
            heading,
            body: lines.join("\n"),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.body.is_empty()
    }

    pub fn text(&self) -> String {
        format!("# {}\n{}", self.heading, self.body)
    }
}

/// The time, and after midnight the day that still goes on.
pub(crate) fn time(at: DateTime) -> String {
    let time = at.strftime("%A %-d %B %Y, %H:%M");
    let today = day::of(at);
    if today == at.date() {
        return time.to_string();
    }
    let today = today.strftime("%A %-d %B %Y");
    format!("{time}. The day before goes on until 4:00, so today is still {today}.")
}

pub(crate) fn sections(facts: &Facts, about: &str, watch: &[Watch]) -> Vec<Section> {
    let today = day::of(facts.now);
    let weeks = &facts.past.weeks;
    let ahead = weeks.partition_point(|week| week.monday <= today);
    let (until_now, ahead) = weeks.split_at(ahead);
    let has_plan = weeks.iter().any(|week| week.totals.is_some());

    let mut training = weeks_text(until_now, today);
    training.push(load_text(facts.load));
    let plan = if !has_plan {
        vec!["There is no plan with weeks.".to_owned()]
    } else if ahead.is_empty() {
        vec!["The plan has no week after this one.".to_owned()]
    } else {
        let weeks = ahead.iter().flat_map(|week| week_text(week, today));
        weeks.collect()
    };
    vec![
        Section::new(
            "Page about the person",
            vec![or(about.trim().to_owned(), "It is empty.")],
        ),
        Section::new("Key dates", dates_text(&facts.dates, today)),
        Section::new("Typical weeks", typical_text(&facts.typical_weeks)),
        Section::new("Weeks until now", training),
        Section::new(
            "How this week adapts",
            adapting_text(facts.adapting.as_ref()),
        ),
        Section::new("Weeks ahead", plan),
        Section::new("Days", days_text(&facts.past.days, watch, today)),
        Section::new(
            "Averages of the days",
            averages_text(&facts.past, watch, today),
        ),
        Section::new("Weight and calorie goal", weight_text(facts)),
        Section::new("Habits to avoid", to_avoid_text(&facts.to_avoid)),
    ]
}

/// What Claude gets for a period it asked for.
pub(crate) fn past(past: &Past, watch: &[Watch], today: Date) -> String {
    let (Some(first), Some(last)) = (past.days.first(), past.days.last()) else {
        return "The period has no days.".to_owned();
    };
    let title = format!("{} to {}", full_day(first.day), full_day(last.day));
    let sections = [
        Section::new("Whole weeks of the period", weeks_text(&past.weeks, today)),
        Section::new("Days", days_text(&past.days, watch, today)),
        Section::new("Averages of the days", averages_text(past, watch, today)),
    ];
    let sections = sections.map(|section| section.text());
    format!("{title}\n\n{}", sections.join("\n\n"))
}

fn or(text: String, other: &str) -> String {
    if text.is_empty() {
        other.to_owned()
    } else {
        text
    }
}

/// What `text` makes of the value, if there is one.
fn with<T>(value: Option<T>, text: impl FnOnce(T) -> String) -> Vec<String> {
    value.map(text).into_iter().collect()
}

fn day_name(day: Date) -> String {
    day.strftime("%a %-d %b").to_string()
}

fn full_day(day: Date) -> String {
    day.strftime("%a %-d %b %Y").to_string()
}

fn hours(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes:02}"),
    }
}

fn km(metres: u32) -> String {
    format!("{} km", (f64::from(metres) / 100.0).round() / 10.0)
}

fn metres(climb: u32) -> String {
    format!("{climb} m")
}

/// What the user wrote, on one line.
fn quoted(note: &str) -> String {
    let words: Vec<_> = note.split_whitespace().collect();
    format!("\"{}\"", words.join(" ").replace('"', "'"))
}

fn sizes(sizes: Sizes) -> Vec<String> {
    let mut parts = with(sizes.minutes, hours);
    parts.extend(sizes.distance.map(km));
    let climb = sizes.climb.filter(|climb| *climb > 0);
    parts.extend(climb.map(|climb| format!("{climb} m of climbing")));
    parts
}

// Weeks

fn weeks_text(weeks: &[WeekFacts], today: Date) -> Vec<String> {
    let mut lines: Vec<_> = weeks
        .iter()
        .flat_map(|week| week_text(week, today))
        .collect();
    let is_over = |week: &&WeekFacts| (today - week.monday).get_days() >= 7;
    let over = weeks.iter().filter(is_over);
    let over: Vec<_> = over.collect();
    // Of the weeks in which it is known, for the others would make the average too low.
    let together = |name: &str,
                    unit: fn(u32) -> String,
                    of: fn(&Done) -> Option<u32>,
                    in_plan: fn(&Totals) -> Progress| {
        let is_whole = |w: &&&WeekFacts| w.totals.is_none_or(|t| !in_plan(&t).lacks_done);
        let known = over.iter().filter(is_whole);
        let known: Vec<_> = known.filter_map(|w| of(w.done.as_ref()?)).collect();
        let count = known.len() as u32;
        let sum: u32 = known.iter().sum();
        (count > 1).then(|| {
            let mean = unit(sum / count);
            format!(
                "{name} {}, on average {mean} a week ({count} weeks)",
                unit(sum)
            )
        })
    };
    let together = [
        together("on foot", hours, |done| done.minutes, |t| t.minutes),
        together("distance on foot", km, |done| done.distance, |t| t.distance),
        together("climbing", metres, |done| done.climb, |t| t.climb),
    ];
    let together: Vec<_> = together.into_iter().flatten().collect();
    if !together.is_empty() {
        lines.push(format!(
            "The {} past weeks together, each value of the weeks in which it is known: {}.",
            over.len(),
            together.join("; ")
        ));
    }
    or_nothing(lines, "No weeks.")
}

fn or_nothing(lines: Vec<String>, nothing: &str) -> Vec<String> {
    if lines.is_empty() {
        vec![nothing.to_owned()]
    } else {
        lines
    }
}

fn week_text(week: &WeekFacts, today: Date) -> Vec<String> {
    let days_ago = (today - week.monday).get_days();
    let mut title = vec![format!("Week from {}", full_day(week.monday))];
    if (0..7).contains(&days_ago) {
        title.push("this week, not over yet".to_owned());
    }
    title.extend(
        week.phase
            .as_ref()
            .map(|phase| format!("phase {}", quoted(phase))),
    );
    if week.is_key {
        title.push("key week".to_owned());
    }
    if week.is_lighter {
        title.push("lighter week".to_owned());
    }
    if week.totals.is_none() {
        title.push("not in the plan".to_owned());
    }
    title.extend(
        week.typical_week
            .as_ref()
            .map(|name| format!("filled from the typical week {}", quoted(name))),
    );
    let mut lines = vec![format!("## {}", title.join(", "))];

    if days_ago >= 0 && week.done.is_none() {
        lines.push("Nothing is recorded of what was done.".to_owned());
    }
    let totals = week.totals.as_ref();
    let has_distance = totals.is_some_and(|t| t.minutes.lacks_some() && t.distance.planned > 0);
    if let Some(totals) = totals {
        let knows = totals.is_known;
        let ahead = if knows { " still planned" } else { " planned" };
        let longest_ahead = if knows {
            " still planned on one day, with what is done on it"
        } else {
            ahead
        };
        let line = |name: &str, value, unit, ahead| {
            format!("{name}: {}", progress(value, knows, unit, ahead))
        };
        // What has no time is not 0, so nothing says that the hours are too few.
        let off = totals.minutes.off;
        let minutes = Progress {
            off: off.filter(|off| *off > 0 || !totals.minutes.lacks_some()),
            ..totals.minutes
        };
        let on_foot = line("On foot", minutes, hours, ahead);
        lines.push(on_foot + &lacking(minutes, "time", ahead));
        if has_distance {
            let distance = line("Distance on foot", totals.distance, km, ahead);
            lines.push(distance + &lacking(totals.distance, "distance", ahead));
        }
        lines.push(line("Climbing", totals.climb, metres, ahead));
        lines.push(line("Longest day", totals.longest, km, longest_ahead));
    } else if let Some(done) = &week.done {
        let of = |value: Option<u32>, unit: fn(u32) -> String| {
            value.map_or_else(|| "not known".to_owned(), unit)
        };
        lines.push(format!(
            "Done on foot: {}; climbing: {}",
            of(done.minutes, hours),
            of(done.climb, metres)
        ));
    }
    if let Some(done) = week.done {
        let mut parts = Vec::new();
        let distance = done.distance.filter(|metres| *metres > 0 && !has_distance);
        let is_least = totals.is_some_and(|totals| totals.distance.lacks_done);
        let least = if is_least { "at least " } else { "" };
        parts.extend(distance.map(|m| format!("distance done on foot {least}{}", km(m))));
        let load = done.load.filter(|load| *load > 0.0);
        parts.extend(load.map(|load| format!("Garmin training load {load:.0}")));
        parts.extend(week.easy_share.map(|share| {
            format!(
                "heart rate on foot {:.0} % easy, {:.0} % medium, {:.0} % hard (80 % easy is the \
                 goal)",
                share.easy, share.medium, share.hard
            )
        }));
        if !parts.is_empty() {
            lines.push(format!("Also: {}", parts.join("; ")));
        }
    }
    lines.extend(week.hints.iter().map(|hint| match hint {
        Hint::MoreMinutes { percent } => {
            format!("Warning: {percent} % more hours than the last week that was not lighter")
        }
        Hint::MoreClimb { percent } => {
            format!("Warning: {percent} % more climbing than the last week that was not lighter")
        }
        Hint::NoLighterWeek { weeks } => {
            format!("Warning: week {weeks} in a row without a lighter one")
        }
    }));
    lines.extend(
        week.note
            .as_ref()
            .map(|note| format!("Note: {}", quoted(note))),
    );

    let mut days: Vec<_> = week
        .workouts
        .iter()
        .map(|workout| {
            let is_filled = week.typical_week.is_some();
            (workout.day, workout_text(workout, is_filled, today))
        })
        .chain(week.extra.iter().map(|activity| {
            let text = format!(
                "- {} not planned: {}",
                day_name(activity.day),
                activity_text(activity, true)
            );
            (activity.day, text)
        }))
        .collect();
    days.sort_by_key(|(day, _)| *day);
    lines.extend(days.into_iter().map(|(_, text)| text));
    lines
}

/// Which runs and hikes have no `value`, after what the others have.
fn lacking(progress: Progress, value: &str, ahead: &str) -> String {
    let mut text = String::new();
    if progress.lacks_planned {
        let some = if progress.planned > 0 { "some of " } else { "" };
        text += &format!(", {some}the runs and hikes{ahead} have no {value}");
    }
    if progress.lacks_done && progress.done.is_some() {
        text += &format!(", some of what was done has no {value}");
    }
    text
}

/// `ahead` says what the planned value is.
fn progress(progress: Progress, is_known: bool, unit: fn(u32) -> String, ahead: &str) -> String {
    let mut parts = Vec::new();
    if is_known {
        parts.push(match progress.done {
            Some(done) if progress.lacks_done => format!("at least {} done", unit(done)),
            Some(done) => format!("{} done", unit(done)),
            None => "done is not known".to_owned(),
        });
    }
    if progress.planned > 0 {
        parts.push(format!("{}{ahead}", unit(progress.planned)));
    }
    parts.push(match progress.target {
        Some(target) => {
            let done = progress
                .done
                .filter(|_| is_known && target > 0 && !progress.lacks_done);
            let share = done.map(|done| f64::from(done) / f64::from(target) * 100.0);
            let share = share.map_or_else(String::new, |share| format!(" ({share:.0} % done)"));
            format!("target {}{share}", unit(target))
        }
        None => "no target".to_owned(),
    });
    parts.extend(progress.off.map(|off| {
        let up_to = match progress.lacks_some() {
            true if off < 0 => "up to ",
            true => "at least ",
            false => "",
        };
        let than = if off < 0 { "less" } else { "more" };
        format!(
            "in all {up_to}{} {than} than the target",
            unit(off.unsigned_abs())
        )
    }));
    parts.join(", ")
}

fn adapting_text(adapting: Option<&Adapting>) -> Vec<String> {
    let Some(adapting) = adapting else {
        return vec!["This week is not in the plan.".to_owned()];
    };
    let amount = |amount: Amount| {
        let climb = Some(amount.climb).filter(|climb| *climb > 0);
        let minutes = Some(amount.minutes).filter(|minutes| *minutes > 0);
        let parts = sizes(Sizes {
            minutes,
            distance: None,
            climb,
        });
        (!parts.is_empty()).then(|| parts.join(", "))
    };
    let missed = adapting.missed.iter().filter_map(|(day, missing)| {
        amount(*missing).map(|missing| format!("{missing} on {}", day_name(*day)))
    });
    let missed: Vec<_> = missed.collect();
    let mut lines = Vec::new();
    if missed.is_empty() {
        lines.push("No easy workout of this week was missed that can be made up for.".to_owned());
    } else {
        lines.push(format!("Missing of easy workouts: {}.", missed.join("; ")));
        lines.push(
            "Hugin spreads that over the easy ones still to come, by itself. Hard and long ones \
             and races are never made up for."
                .to_owned(),
        );
    }
    lines.extend(amount(adapting.added).map(|added| format!("Added to others: {added}.")));
    lines.extend(
        amount(adapting.left_out)
            .map(|left| format!("Does not fit in the week and is left out: {left}.")),
    );
    let reasons = adapting.held_back.iter().map(|reason| match reason {
        HoldBack::Signal => "the last morning signal",
        HoldBack::Pain => "noticeable pain in the last morning check-in",
        HoldBack::LoadTooFast => "a load that rises too fast",
    });
    let reasons: Vec<_> = reasons.collect();
    if !reasons.is_empty() {
        let reasons = reasons.join(" and ");
        lines.push(format!(
            "Nothing more is added for now, because of {reasons}."
        ));
    }
    if adapting.is_put_back {
        lines.push("Nothing missed is caught up in this week any more: the person made it smaller or took that back.".to_owned());
    }
    if adapting.is_off {
        lines.push("Today is on time off: nothing is caught up until that is over.".to_owned());
    }
    lines.extend(adapting.signal.map(|(level, day)| {
        format!(
            "Last morning signal: {}, of {}.",
            level_name(level),
            day_name(day)
        )
    }));
    lines
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Green => "green",
        Level::Amber => "amber",
        Level::Red => "red",
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Run => "run",
        Kind::Hike => "hike",
        Kind::Touring => "ski touring",
        Kind::Bike => "bike",
        Kind::Strength => "strength",
        Kind::Race => "race",
        Kind::Rest => "rest",
        Kind::Other => "other sport",
    }
}

fn effort_name(kind: Kind, is_hard: bool) -> String {
    let name = kind_name(kind);
    match kind {
        Kind::Run | Kind::Hike | Kind::Touring | Kind::Bike if is_hard => {
            format!("hard {name}")
        }
        Kind::Run | Kind::Hike | Kind::Touring | Kind::Bike => format!("easy {name}"),
        _ => name.to_owned(),
    }
}

/// `is_filled` is whether its week is filled from a typical one.
fn workout_text(workout: &Workout, is_filled: bool, today: Date) -> String {
    let mut planned = vec![effort_name(workout.kind, workout.is_hard)];
    planned.extend(sizes(workout.sizes));
    planned.extend(workout.note.as_ref().map(|note| quoted(note)));
    if let Some((was_hard, was)) = workout.planned {
        let mut before = sizes(was);
        if was_hard && !workout.is_hard {
            before.insert(0, "hard".to_owned());
        }
        planned.push(format!("changed, first planned: {}", before.join(", ")));
    }
    if is_filled && workout.is_by_hand && workout.day >= today {
        planned.push("set by hand".to_owned());
    }
    let mut text = format!("- {} {}", day_name(workout.day), planned.join(", "));
    let outcome = workout.outcome.as_ref().and_then(|outcome| match outcome {
        Outcome::Ahead if workout.day <= today => Some("not done yet".to_owned()),
        Outcome::Ahead => None,
        Outcome::Waiting => Some("the watch has not uploaded this day yet".to_owned()),
        Outcome::Unknown => Some("not known whether it was done".to_owned()),
        Outcome::NotDone => Some("NOT DONE".to_owned()),
        Outcome::Skipped => Some("skipped on purpose, to rest after a bad morning".to_owned()),
        Outcome::Done {
            activity,
            is_shorter,
            is_faster,
        } => {
            let mut done = match activity {
                Some(activity) => format!("done, {}", activity_text(activity, false)),
                None => "marked as done by hand".to_owned(),
            };
            if *is_shorter {
                done.push_str(", less than half of what was planned");
            }
            if *is_faster {
                done.push_str(", faster than easy");
            }
            Some(done)
        }
    });
    if let Some(outcome) = outcome {
        text.push_str(": ");
        text.push_str(&outcome);
    }
    text
}

fn typical_text(weeks: &[TypicalWeek]) -> Vec<String> {
    let mut lines = Vec::new();
    for week in weeks {
        let usual = if week.is_usual {
            ", the usual week"
        } else {
            ""
        };
        lines.push(format!("## {}{usual}", quoted(&week.name)));
        let workouts = week.workouts.iter().map(typical_workout_text);
        lines.extend(or_nothing(workouts.collect(), "It has no workouts."));
    }
    or_nothing(lines, "None.")
}

fn typical_workout_text(workout: &TypicalWorkout) -> String {
    let mut parts = vec![effort_name(workout.kind, workout.is_hard)];
    if workout.is_long {
        parts.push("the long one".to_owned());
    }
    parts.extend(sizes(workout.sizes));
    parts.extend(workout.note.as_ref().map(|note| quoted(note)));
    format!("- {:?}: {}", workout.weekday, parts.join(", "))
}

fn activity_text(activity: &Activity, names_sport: bool) -> String {
    let sport = activity.sport.as_deref().unwrap_or("activity");
    let sport = names_sport.then(|| sport.replace('_', " "));
    let mut parts: Vec<_> = sport.into_iter().collect();
    // With a lift, as in resort skiing, it is no climbing at all.
    let climb = activity
        .sizes
        .climb
        .filter(|_| activity.kind != Kind::Other);
    parts.extend(sizes(Sizes {
        climb,
        ..activity.sizes
    }));
    if climb.is_some_and(|climb| climb > 0) && activity.kind == Kind::Bike {
        parts.push("which does not count as climbing done".to_owned());
    }
    let load = activity.load.filter(|load| *load > 0.0);
    parts.extend(load.map(|load| format!("training load {load:.0}")));
    or(parts.join(", "), "nothing measured")
}

fn load_text(load: Option<Load>) -> String {
    let Some(load) = load else {
        return "Growth of the load: not known, for it needs four weeks of activities.".to_owned();
    };
    let growth = match load.growth {
        Growth::Steady => "steady",
        Growth::Rising => "rising",
        Growth::TooFast => "rising too fast",
    };
    format!(
        "Garmin load of the last 7 days against the weekly average of the last 28: {} times, \
         {growth} (steady up to 1.3, too fast above 1.5).",
        load.ratio
    )
}

fn dates_text(dates: &[KeyDate], today: Date) -> Vec<String> {
    let lines = dates.iter().map(|date| {
        let kind = match date.kind {
            Aim::Race => "race",
            Aim::NoRunning => "time off, no training",
            Aim::Note => "note",
        };
        let days = if date.first_day == date.last_day {
            full_day(date.first_day)
        } else {
            format!(
                "{} to {}",
                full_day(date.first_day),
                full_day(date.last_day)
            )
        };
        let away = match (date.first_day - today).get_days() {
            0 => "today".to_owned(),
            1 => "tomorrow".to_owned(),
            days if days > 0 => format!("in {days} days, {} weeks", days / 7),
            _ if date.last_day >= today => "now".to_owned(),
            days => format!("{} days ago", -days),
        };
        let mut parts = vec![kind.to_owned(), quoted(&date.name)];
        parts.extend(date.sport.map(|sport| kind_name(sport).to_owned()));
        parts.extend(sizes(date.sizes));
        parts.extend(date.note.as_ref().map(|note| quoted(note)));
        format!("- {days} ({away}): {}", parts.join(", "))
    });
    or_nothing(lines.collect(), "None.")
}

// Days

fn days_text(days: &[Day], watch: &[Watch], today: Date) -> Vec<String> {
    let lines = days.iter().zip(watch).filter_map(|(day, watch)| {
        let mut parts = watch_text(watch);
        if day.day == today && watch.sleep_minutes.is_none() && watch.hrv.is_none() {
            parts.push("last night is not here yet".to_owned());
        }
        parts.extend(
            day.morning
                .as_ref()
                .map(|c| check_in_text(c, "morning feeling")),
        );
        let signal = day.signal.map(level_name);
        parts.extend(signal.map(|level| format!("morning signal {level}")));
        parts.extend(
            day.evening
                .as_ref()
                .map(|c| check_in_text(c, "day in the evening")),
        );
        parts.extend(food_text(day, today));
        let marks = day.marks.iter().filter(|mark| mark.times > 0);
        let marks = marks.map(|mark| match mark.times {
            1 => quoted(&mark.name),
            times => format!("{} {times} times", quoted(&mark.name)),
        });
        let marks: Vec<_> = marks.collect();
        if !marks.is_empty() {
            parts.push(format!(
                "habits to avoid that happened: {}",
                marks.join(", ")
            ));
        }
        (!parts.is_empty()).then(|| format!("- {}: {}", day_name(day.day), parts.join("; ")))
    });
    let mut lines: Vec<_> = lines.collect();
    let has = |has: fn(&Watch) -> bool| watch.iter().any(has);
    if !has(|w| w.sleep_minutes.is_some() || w.hrv.is_some() || w.resting_heart_rate.is_some()) {
        lines.push("There is no sleep, HRV or heart rate for any of these days.".to_owned());
    }
    if days
        .iter()
        .all(|day| day.morning.is_none() && day.evening.is_none())
    {
        lines.push("There is no check-in for any of these days.".to_owned());
    }
    if days.iter().all(|day| day.kcal.is_none()) {
        lines.push("Nothing was logged as eaten on any of these days.".to_owned());
    }
    lines
}

fn watch_text(watch: &Watch) -> Vec<String> {
    let mut parts = with(watch.sleep_minutes, |sleep| {
        let score = watch.sleep_score;
        let score = score.map_or_else(String::new, |score| format!(" (score {score:.0})"));
        format!("slept {}{score}", hours(sleep.round() as u32))
    });
    parts.extend(watch.hrv.map(|hrv| {
        let normal = match (watch.hrv_low, watch.hrv_high) {
            (Some(low), Some(high)) => format!(" (normal {low:.0} to {high:.0})"),
            (Some(low), None) => format!(" (normal from {low:.0})"),
            _ => String::new(),
        };
        format!("HRV {hrv:.0} ms{normal}")
    }));
    let beats = watch.resting_heart_rate;
    parts.extend(beats.map(|beats| format!("resting heart rate {beats:.0}")));
    parts
}

fn check_in_text(check_in: &CheckIn, name: &str) -> String {
    let rating = check_in.rating;
    let rating = rating.map_or_else(|| "not told".to_owned(), |rating| format!("{rating} of 5"));
    let mut text = format!("{name} {rating}");
    if let Some(pain) = check_in.pain {
        let place = check_in.place.as_deref().filter(|_| pain != Pain::None);
        text.push_str(match pain {
            Pain::None => ", no pain reported",
            Pain::Minor => ", minor pain",
            Pain::Noticeable => ", noticeable pain",
        });
        text.push_str(&place.map_or_else(String::new, |place| format!(" ({})", quoted(place))));
    }
    if !check_in.tags.is_empty() {
        let tags: Vec<_> = check_in.tags.iter().map(|tag| quoted(tag)).collect();
        text.push_str(&format!(", tags {}", tags.join(", ")));
    }
    if let Some(note) = &check_in.note {
        text.push_str(&format!(", note {}", quoted(note)));
    }
    text
}

fn food_text(day: &Day, today: Date) -> Option<String> {
    let target = day.kcal_target;
    let target = target.map_or_else(String::new, |target| format!(", target {target}"));
    if day.is_fasted {
        return Some("fasted".to_owned());
    }
    let kcal = day.kcal?;
    let state = if day.is_log_incomplete {
        ", log incomplete"
    } else if day.day == today {
        " so far"
    } else {
        ""
    };
    Some(format!("ate {kcal:.0} kcal{state}{target}"))
}

// Averages

fn averages_text(past: &Past, watch: &[Watch], today: Date) -> Vec<String> {
    let days: Vec<_> = past.days.iter().zip(watch).collect();
    let mut lines = Vec::new();
    for week in days.chunk_by(|(a, _), (b, _)| monday(a.day) == monday(b.day)) {
        let Some((first, _)) = week.first() else {
            continue;
        };
        let text = average(week, past.weight.as_ref(), today);
        lines.push(format!(
            "- Week from {}: {text}",
            day_name(monday(first.day))
        ));
    }
    if lines.len() > 1 {
        let text = average(&days, None, today);
        lines.push(format!("- All of these days: {text}"));
    }
    or_nothing(lines, "No days.")
}

fn monday(day: Date) -> Date {
    let days = i32::from(day.weekday().to_monday_zero_offset());
    day.saturating_sub(jiff::Span::new().days(days))
}

fn average(days: &[(&Day, &Watch)], weight: Option<&WeightTrend>, today: Date) -> String {
    let of_watch = |value: fn(&Watch) -> Option<f64>| mean(days.iter().map(|(_, w)| value(w)));
    let of_days = |value: &dyn Fn(&Day) -> Option<f64>| mean(days.iter().map(|(d, _)| value(d)));
    let mut parts = with(of_watch(|w| w.sleep_minutes), |(sleep, count)| {
        format!("slept {} ({count} nights)", hours(sleep.round() as u32))
    });
    let mut add = |mean: Option<(f64, usize)>, name: &str, unit: &str, digits: usize| {
        parts.extend(
            mean.map(|(value, count)| format!("{name} {value:.digits$}{unit} ({count} days)")),
        );
    };
    add(of_watch(|w| w.sleep_score), "sleep score", "", 0);
    add(of_watch(|w| w.hrv), "HRV", " ms", 0);
    let beats = of_watch(|w| w.resting_heart_rate);
    add(beats, "resting heart rate", "", 0);
    let rating = |check_in: &Option<CheckIn>| check_in.as_ref()?.rating.map(f64::from);
    let morning = of_days(&|d| rating(&d.morning));
    add(morning, "morning feeling", " of 5", 1);
    let evening = of_days(&|d| rating(&d.evening));
    add(evening, "day in the evening", " of 5", 1);
    // A log that is not whole would make the average too low.
    let kcal = of_days(&|d| {
        let is_whole = d.day < today && !d.is_log_incomplete;
        let fasted = d.is_fasted.then_some(0.0);
        d.kcal.or(fasted).filter(|_| is_whole)
    });
    add(kcal, "ate", " kcal", 0);
    let kg = days.iter().rev();
    let kg = kg
        .filter_map(|(day, _)| weight.and_then(|w| w.on(day.day)))
        .next();
    parts.extend(kg.map(|kg| format!("trend weight {kg:.1} kg at the end")));
    let habits = habits(days);
    if !habits.is_empty() {
        parts.push(format!("habits done: {}", habits.join(", ")));
    }
    let marks = marks(days);
    if !marks.is_empty() {
        parts.push(format!("habits to avoid happened: {}", marks.join(", ")));
    }
    or(parts.join("; "), "nothing recorded")
}

fn mean(values: impl Iterator<Item = Option<f64>>) -> Option<(f64, usize)> {
    let values: Vec<_> = values.flatten().collect();
    let sum: f64 = values.iter().sum();
    (!values.is_empty()).then(|| (sum / values.len() as f64, values.len()))
}

/// Each one once, in order.
fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<&'a str> {
    let mut distinct: Vec<&str> = Vec::new();
    for id in ids {
        if !distinct.contains(&&**id) {
            distinct.push(id);
        }
    }
    distinct
}

fn marks(days: &[(&Day, &Watch)]) -> Vec<String> {
    let all = || days.iter().flat_map(|(day, _)| &day.marks);
    let of = |id: &&str| {
        let same: Vec<_> = all().filter(|mark| mark.id == *id).collect();
        let name = quoted(&same.last()?.name);
        let on = same.iter().filter(|mark| mark.times > 0).count();
        let times: u32 = same.iter().map(|mark| mark.times).sum();
        let text = format!("{name} on {on} of {} days", same.len());
        Some(if times as usize > on {
            format!("{text}, {times} times in all")
        } else {
            text
        })
    };
    distinct(all().map(|mark| &mark.id))
        .iter()
        .filter_map(of)
        .collect()
}

fn habits(days: &[(&Day, &Watch)]) -> Vec<String> {
    let all = || days.iter().flat_map(|(day, _)| &day.habits);
    let of = |id: &&str| {
        let same: Vec<_> = all().filter(|habit| habit.id == *id).collect();
        let last = same.last()?;
        let done = same.iter().filter(|habit| habit.is_done).count();
        let of = format!("{} {done} of {} days", quoted(&last.name), same.len());
        Some(match last.times_a_week {
            Some(times) => format!("{of} (any {times} a week wanted)"),
            None => of,
        })
    };
    distinct(all().map(|habit| &habit.id))
        .iter()
        .filter_map(of)
        .collect()
}

fn to_avoid_text(habits: &[ToAvoid]) -> Vec<String> {
    let lines = habits.iter().map(|habit| {
        let goal = match habit.goal {
            AvoidGoal::FreeDays(days) => format!("at least {days} days a week without it"),
            AvoidGoal::AtMost(times) => format!("at most {times} times a week"),
        };
        let week = match habit.this_week {
            AvoidWeek::Used { used, limit } => {
                let unit = match habit.goal {
                    AvoidGoal::FreeDays(_) => "days with it",
                    AvoidGoal::AtMost(_) => "times",
                };
                format!("{used} {unit} up to today, the goal allows {limit}")
            }
            AvoidWeek::Free(days) => format!("{days} days without it up to today, no goal"),
        };
        let last = match habit.days_since {
            None => "has not happened since it was added".to_owned(),
            Some(0) => "last happened today".to_owned(),
            Some(days) => format!("last happened {days} days ago"),
        };
        format!(
            "- {}: goal {goal}; this week {week}; weeks in a row that reached the goal: {}; {last}",
            quoted(&habit.name),
            habit.streak
        )
    });
    or_nothing(lines.collect(), "None.")
}

fn weight_text(facts: &Facts) -> Vec<String> {
    let weight = facts.past.weight.as_ref().and_then(|weight| {
        let kg = weight.on(weight.last_entry)?;
        let change = weight.weekly_change;
        let change = change.map_or_else(String::new, |kg| format!(", {kg:+.2} kg a week lately"));
        let last = full_day(weight.last_entry);
        Some(format!(
            "Trend weight {kg:.1} kg{change}, last weighed on {last}."
        ))
    });
    let goal = facts.goal.map(|goal| {
        let aim = if goal.weekly_percent == 0.0 {
            "hold the weight".to_owned()
        } else {
            let verb = if goal.weekly_percent < 0.0 {
                "lose"
            } else {
                "gain"
            };
            format!("{verb} {} % of it a week", goal.weekly_percent.abs())
        };
        format!(
            "Goal: {aim}, on average {} kcal a day; burnt are about {:.0} kcal a day.",
            goal.kcal, goal.expenditure
        )
    });
    let mut lines = vec![
        weight.unwrap_or_else(|| "No weight was ever entered.".to_owned()),
        goal.unwrap_or_else(|| "There is no goal for weight or calories.".to_owned()),
    ];
    lines.extend(facts.training_calories.as_ref().map(|calories| {
        let days = calories.days.iter();
        let days = days.map(|(day, kcal)| format!("{} {kcal:+} kcal", day_name(*day)));
        let days = days.collect::<Vec<_>>().join(", ");
        if calories.follows {
            format!("On top of it for training this week, as the person wants: {days}.")
        } else {
            format!("For training Hugin would change this week, but the person has not said yet whether calories \
                 should follow training: {days}.")
        }
    }));
    lines
}
