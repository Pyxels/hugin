//! The list of all weeks, and what single questions about the plan need.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::actual::Actual;
use crate::hint::{Hint, hints};
use crate::plan::{DateDraft, DateKind, KeyDate, Plan, WeekDraft, Workout, monday_of, sunday_of};
use crate::size;
use crate::{Number, TrainingError};

#[derive(Debug, PartialEq)]
pub struct Race {
    pub name: String,
    pub first_day: Date,
    /// 0 once it has begun.
    pub days_left: u32,
}

#[derive(Debug, PartialEq)]
pub struct WeekPage {
    pub monday: Date,
    pub state: WeekState,
    /// Whether it is in the plan and has days after today, the only ones that are filled.
    pub can_be_filled: bool,
    /// Empty outside the plan.
    pub hints: Vec<Hint>,
}

#[derive(Debug, PartialEq)]
pub enum WeekState {
    InPlan {
        week: WeekDraft,
        /// The name of the typical week it is filled from.
        filled_from: Option<String>,
    },
    /// The plan has no weeks.
    NoPlan,
    BeforePlan {
        first_monday: Date,
    },
    /// It was removed from the middle of the plan.
    Gap,
    AfterPlan {
        last_sunday: Date,
        /// As [`Overview::race_ahead`].
        race: Option<KeyDate>,
    },
}

/// All weeks with the key dates between them, by their first day.
#[derive(Debug, PartialEq)]
pub struct Overview {
    pub items: Vec<Item>,
    /// The index of this week, else of the next one, else of the last. None without weeks.
    pub open_at: Option<usize>,
    pub usual: Option<UsualWeek>,
    /// The next race after the last week, up to which the usual week can fill the plan.
    pub race_ahead: Option<KeyDate>,
}

#[derive(Debug, PartialEq)]
pub enum Item {
    Week(WeekRow),
    Date(KeyDate),
}

#[derive(Debug, PartialEq)]
pub struct WeekRow {
    pub monday: Date,
    pub sunday: Date,
    pub phase: Option<String>,
    pub is_key: bool,
    pub is_lighter: bool,
    pub is_this_week: bool,
    /// What `planned` and `done` are in, hours or km. The same in every week with a bar.
    pub number: Number,
    /// On foot: the target, or what is planned without one. None if there is neither.
    pub planned: Option<u32>,
    /// Whether some of it has no value, so that it is at least this.
    pub planned_is_least: bool,
    pub has_target: bool,
    /// Of the week with the most, planned or done, for the bar. 0 if it is in the other number.
    pub share: f64,
    /// What was done on foot, None in weeks to come and if nothing is known of it.
    pub done: Option<u32>,
    pub done_is_least: bool,
    /// On the scale of `share`. None if it is in the other number.
    pub done_share: Option<f64>,
    pub note: Option<String>,
    /// In the first of the weeks in a row with its phase: the last day of that.
    pub phase_until: Option<Date>,
    pub has_race: bool,
    /// Every day of it is time off.
    pub is_time_off: bool,
    /// The one that has all of its days.
    pub time_off: Option<KeyDate>,
}

#[derive(Debug, PartialEq)]
pub struct UsualWeek {
    pub id: String,
    /// What `planned` is in, hours or km.
    pub number: Number,
    /// On foot. None if some lack it.
    pub planned: Option<u32>,
    /// How many weeks from this one on use it.
    pub weeks: u32,
}

pub fn has_plan(store: &Store) -> Result<bool, TrainingError> {
    let plan = Plan::load(store.conn())?;
    Ok(!plan.weeks.is_empty() || !plan.dates.is_empty())
}

pub(crate) fn has_weeks(store: &Store) -> Result<bool, TrainingError> {
    Ok(!Plan::load(store.conn())?.weeks.is_empty())
}

/// The next race, or the one that is on.
pub fn next_race(store: &Store, today: Date) -> Result<Option<Race>, TrainingError> {
    let mut dates = Plan::load(store.conn())?.dates.into_iter();
    let race = dates.find(|d| d.draft.kind == DateKind::Race && d.draft.last_day >= today);
    Ok(race.map(|race| Race::of(&race.draft, today)))
}

/// How many days `day` is away, less than 0 once it is over.
pub fn days_ahead(day: Date, today: Date) -> i32 {
    (day - today).get_days()
}

impl Race {
    pub(crate) fn of(race: &DateDraft, today: Date) -> Self {
        Self {
            days_left: u32::try_from(days_ahead(race.first_day, today)).unwrap_or_default(),
            first_day: race.first_day,
            name: race.name.clone(),
        }
    }
}

/// The workout `id`. None once it is deleted, as below.
pub fn workout(store: &Store, id: &str) -> Result<Option<Workout>, TrainingError> {
    let mut workouts = Plan::adapted(store.conn())?.workouts.into_iter();
    Ok(workouts.find(|workout| workout.id == id))
}

pub fn key_date(store: &Store, id: &str) -> Result<Option<KeyDate>, TrainingError> {
    let mut dates = Plan::load(store.conn())?.dates.into_iter();
    Ok(dates.find(|date| date.id == id))
}

fn race_ahead(plan: &Plan, today: Date) -> Option<KeyDate> {
    let (last_monday, _) = plan.weeks.last()?;
    let last = sunday_of(*last_monday).max(today.yesterday().ok()?);
    let is_ahead =
        |date: &&KeyDate| date.draft.kind == DateKind::Race && date.draft.last_day > last;
    let race = plan.dates.iter().find(is_ahead)?;
    let has_usual = plan.typical.iter().any(|typical| typical.is_usual);
    has_usual.then(|| race.clone())
}

/// The week of `day`, whether the plan has it or not.
pub fn week(store: &Store, day: Date, today: Date) -> Result<WeekPage, TrainingError> {
    let plan = Plan::load(store.conn())?;
    let monday = monday_of(day);
    let state = match (plan.weeks.first(), plan.weeks.last()) {
        (Some((first_monday, _)), _) if monday < *first_monday => WeekState::BeforePlan {
            first_monday: *first_monday,
        },
        (_, Some((last_monday, _))) if monday > *last_monday => WeekState::AfterPlan {
            last_sunday: sunday_of(*last_monday),
            race: race_ahead(&plan, today),
        },
        (None, _) | (_, None) => WeekState::NoPlan,
        _ => match plan.weeks.iter().find(|(m, _)| *m == monday) {
            Some((_, week)) => WeekState::InPlan {
                filled_from: plan
                    .typical_of(week)
                    .map(|typical| typical.draft.name.clone()),
                week: week.clone(),
            },
            None => WeekState::Gap,
        },
    };
    Ok(WeekPage {
        monday,
        can_be_filled: sunday_of(monday) > today && matches!(state, WeekState::InPlan { .. }),
        state,
        hints: hints(&plan, monday),
    })
}

pub fn overview(store: &Store, today: Date) -> Result<Overview, TrainingError> {
    let plan = Plan::load(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let shown = Plan::adapted(store.conn())?.workouts;
    let completing = actual.completing(&shown);
    let race_ahead = race_ahead(&plan, today);
    let usual = plan.typical.iter().find(|typical| typical.is_usual);
    let sizes = |(monday, week): &(Date, WeekDraft)| plan.sizes(*monday).or_goal(week.minutes);
    let lead = |from: Date| {
        let weeks = plan.weeks.iter().filter(|(monday, _)| *monday >= from);
        size::lead(weeks.map(sizes))
    };
    let lead = lead(monday_of(today)).or_else(|| lead(Date::MIN));
    let lead = lead.unwrap_or(Number::WeekMinutes);
    let usual = usual.map(|usual| {
        let ahead = plan.weeks.iter().filter(|(m, _)| *m >= monday_of(today));
        let uses = |week: &WeekDraft| plan.typical_of(week).is_some_and(|t| t.is_usual);
        let sizes = usual.draft.sizes();
        let number = sizes.number(lead);
        UsualWeek {
            id: usual.id.clone(),
            number,
            planned: sizes.whole(number),
            weeks: ahead.filter(|(_, week)| uses(week)).count() as u32,
        }
    });
    let mut weeks: Vec<_> = plan
        .weeks
        .iter()
        .cloned()
        .map(|(monday, week)| {
            let sunday = sunday_of(monday);
            let has = |kind, day| {
                let mut dates = plan.dates.iter().map(|date| &date.draft);
                dates.any(|date| date.kind == kind && date.covers(day))
            };
            let sizes = plan.sizes(monday).or_goal(week.minutes);
            let done = |number| actual.done_on_foot(monday, number, &shown, &completing, today);
            // Of a week that is over the watch says both.
            let is_over = sunday < today && done(lead).is_some();
            let number = if is_over { lead } else { sizes.number(lead) };
            let [planned, done] = [sizes.on_foot(number), done(number)];
            WeekRow {
                monday,
                sunday,
                phase: week.phase,
                is_key: week.is_key,
                is_lighter: week.is_lighter,
                is_this_week: monday == monday_of(today),
                number,
                has_target: number == Number::WeekMinutes && week.minutes > Some(0),
                planned: planned.map(|planned| planned.amount),
                planned_is_least: planned.is_some_and(|planned| planned.is_least),
                share: 0.0,
                done: done.map(|done| done.amount),
                done_is_least: done.is_some_and(|done| done.is_least),
                done_share: None,
                note: week.note,
                phase_until: None,
                has_race: monday
                    .series(1.day())
                    .take(7)
                    .any(|day| has(DateKind::Race, day)),
                is_time_off: monday
                    .series(1.day())
                    .take(7)
                    .all(|day| has(DateKind::TimeOff, day)),
                time_off: plan
                    .dates
                    .iter()
                    .find(|date| {
                        let is_off = date.draft.kind == DateKind::TimeOff;
                        is_off && date.draft.covers(monday) && date.draft.covers(sunday)
                    })
                    .cloned(),
            }
        })
        .collect();
    for phase in weeks.chunk_by_mut(|week, next| week.phase == next.phase) {
        let until = phase.last().map(|week| week.sunday);
        if let Some(first) = phase.first_mut().filter(|week| week.phase.is_some()) {
            first.phase_until = until;
        }
    }
    let has_bar = |week: &WeekRow| week.number == lead;
    let bars = weeks.iter().filter(|week| has_bar(week));
    let bars = bars.flat_map(|w| [w.planned, w.done]);
    let most = bars.flatten().max().unwrap_or(0);
    let weeks = weeks.into_iter().map(|week| {
        if !has_bar(&week) {
            return Item::Week(week);
        }
        Item::Week(WeekRow {
            share: share(week.planned.unwrap_or(0), most).unwrap_or(0.0),
            done_share: week.done.and_then(|done| share(done, most)),
            ..week
        })
    });
    let mut items: Vec<_> = weeks
        .chain(plan.dates.into_iter().map(Item::Date))
        .collect();
    // Stable: a week comes before a date that starts on its Monday.
    items.sort_by_key(|item| match item {
        Item::Week(week) => week.monday,
        Item::Date(date) => date.draft.first_day,
    });
    let is_ahead = |item: &Item| matches!(item, Item::Week(week) if week.sunday >= today);
    let open_at = items
        .iter()
        .position(is_ahead)
        .or_else(|| items.iter().rposition(|i| matches!(i, Item::Week(_))));
    Ok(Overview {
        items,
        open_at,
        usual,
        race_ahead,
    })
}

/// At most 1, None of nothing.
pub(crate) fn share(part: u32, whole: u32) -> Option<f64> {
    (whole > 0).then(|| (f64::from(part) / f64::from(whole)).min(1.0))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{
        add_date, add_weeks, add_workout, date_of, done, edit, publish, store, workout,
    };
    use crate::{Kind, Progress, WorkoutDraft, save_date, save_week, week_actual};

    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(offset.days())
    }

    #[test]
    fn a_week_adds_up_what_counts_for_each_target() {
        let store = store();
        let week = WeekDraft {
            minutes: Some(400),
            climb: Some(1000),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(MONDAY), MONDAY, week).unwrap();
        add_weeks(&store, &[day(7)]);
        let add = |offset, kind, minutes, km: u32, climb| {
            let draft = WorkoutDraft {
                minutes: Some(minutes),
                distance: Some(km * 1000),
                climb: Some(climb),
                ..workout(day(offset), kind)
            };
            add_workout(&store, draft);
        };
        add(0, Kind::Run, 40, 7, 50);
        add(1, Kind::Bike, 90, 40, 300);
        add(2, Kind::Touring, 180, 15, 900);
        add(3, Kind::Strength, 30, 0, 0);
        // One day has two, after New Year.
        let race = DateDraft {
            minutes: Some(60),
            distance: Some(10_000),
            climb: Some(200),
            ..date_of(DateKind::Race, day(5))
        };
        save_date(&store, &edit(MONDAY), "race", race).unwrap();
        add(5, Kind::Hike, 60, 5, 100);
        add(6, Kind::Run, 80, 14, 0);
        add(7, Kind::Run, 500, 80, 5000);
        for kind in [Kind::Hike, Kind::Run, Kind::Bike, Kind::Rest] {
            add_workout(&store, workout(day(1), kind));
        }

        let totals = week_actual(&store, day(4), MONDAY).unwrap().totals.unwrap();
        // Without a typical week it does not matter how far they are off.
        let numbers = |progress: Progress| (progress.target, progress.planned, progress.off);
        assert_eq!(numbers(totals.minutes), (Some(400), 240, None));
        assert_eq!(numbers(totals.climb), (Some(1000), 1250, None));
        let can_be_filled = |today| super::week(&store, MONDAY, today).unwrap().can_be_filled;
        assert_eq!([5, 6].map(|today| can_be_filled(day(today))), [true, false]);
    }

    #[test]
    fn a_week_outside_the_plan_says_where_it_lies() {
        let store = store();
        let state = |day| super::week(&store, day, MONDAY).unwrap().state;
        assert_eq!(state(MONDAY), WeekState::NoPlan);
        add_weeks(&store, &[MONDAY, day(14)]);
        let first_monday = MONDAY;
        assert_eq!(state(day(-1)), WeekState::BeforePlan { first_monday });
        assert_eq!(state(day(13)), WeekState::Gap);
        let last_sunday = day(20);
        let race = None;
        assert_eq!(state(day(21)), WeekState::AfterPlan { last_sunday, race });
        assert!(matches!(state(day(20)), WeekState::InPlan { .. }));
    }

    #[test]
    fn the_days_to_the_next_race_are_counted() {
        let store = store();
        add_date(&store, "Later Trail", DateKind::Race, day(40), day(40));
        add_date(&store, "Two Day Run", DateKind::Race, day(10), day(11));
        add_date(&store, "Festival", DateKind::Note, day(2), day(3));
        let race = |offset| next_race(&store, day(offset)).unwrap();
        let next = |offset| race(offset).map(|race| (race.name, race.days_left));
        assert_eq!(next(0), Some(("Two Day Run".to_owned(), 10)));
        assert_eq!(next(11), Some(("Two Day Run".to_owned(), 0)));
        assert_eq!(next(12), Some(("Later Trail".to_owned(), 28)));
        assert_eq!(next(41), None);
    }

    #[test]
    fn the_bars_of_the_season_are_all_in_hours_or_all_in_km() {
        let hours = |offset, minutes| WorkoutDraft {
            minutes: Some(minutes),
            ..workout(day(offset), Kind::Run)
        };
        let km = |offset, km: u32| WorkoutDraft {
            distance: Some(km * 1000),
            ..workout(day(offset), Kind::Run)
        };
        // The number, planned, done and both bars of last week, this one and those to come.
        let shown = |planned: Vec<WorkoutDraft>| {
            let store = store();
            add_weeks(&store, &[day(-7), MONDAY, day(7), day(14)]);
            for draft in planned {
                add_workout(&store, draft);
            }
            publish(&store, &done(1, day(-6), "running", 100, 20_040));
            publish(&store, &done(2, day(0), "running", 50, 10_000));
            let items = overview(&store, day(1)).unwrap().items.into_iter();
            let weeks = items.map(|item| match item {
                Item::Week(w) => (w.number, w.planned, w.done, w.share, w.done_share),
                Item::Date(date) => panic!("{date:?}"),
            });
            weeks.collect::<Vec<_>>()
        };
        let [by_hours, by_km] = [Number::WeekMinutes, Number::WeekDistance];
        assert_eq!(
            shown(vec![km(-5, 16), hours(3, 100), km(8, 30), hours(15, 200)]),
            [
                (by_hours, None, Some(100), 0.0, Some(0.5)),
                (by_hours, Some(100), Some(50), 0.5, Some(0.25)),
                (by_km, Some(30_000), None, 0.0, None),
                (by_hours, Some(200), None, 1.0, None),
            ]
        );
        assert_eq!(
            shown(vec![km(-5, 16), hours(3, 100), km(8, 30), km(15, 40)]),
            [
                (by_km, Some(16_000), Some(20_000), 0.4, Some(0.5)),
                (by_hours, Some(100), Some(50), 0.0, None),
                (by_km, Some(30_000), None, 0.75, None),
                (by_km, Some(40_000), None, 1.0, None),
            ]
        );
    }

    #[test]
    fn a_week_of_the_season_that_lacks_a_run_is_at_least_that() {
        let store = store();
        add_weeks(&store, &[MONDAY, day(7), day(14)]);
        let run = |offset, minutes, distance| WorkoutDraft {
            minutes,
            distance,
            ..workout(day(offset), Kind::Run)
        };
        let marked = add_workout(&store, run(0, None, Some(8000)));
        let mark = crate::Correction::Mark;
        crate::correct(&store, uuid::Uuid::now_v7(), 1, &marked, mark).unwrap();
        publish(&store, &done(1, day(1), "running", 30, 5000));
        add_workout(&store, run(8, Some(50), None));
        add_workout(&store, run(9, None, Some(20_000)));
        // For hours to lead.
        add_workout(&store, run(14, Some(60), None));
        let no_goal = WeekDraft {
            minutes: Some(0),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(MONDAY), day(7), no_goal).unwrap();
        let shown = |today| {
            let items = overview(&store, today).unwrap().items.into_iter();
            let weeks = items.map(|item| match item {
                Item::Week(week) => week,
                Item::Date(date) => panic!("{date:?}"),
            });
            weeks.collect::<Vec<_>>()
        };
        let next = &shown(MONDAY)[1];
        assert_eq!((next.planned, next.planned_is_least), (Some(50), true));
        assert!(!next.has_target);
        let done = &shown(day(14))[0];
        assert_eq!((done.done, done.done_is_least), (Some(30), true));
    }

    #[test]
    fn all_weeks_have_the_key_dates_between_them() {
        let store = store();
        let open_at = |offset| overview(&store, day(offset)).unwrap().open_at;
        add_date(&store, "Holiday", DateKind::TimeOff, MONDAY, day(9));
        assert_eq!(open_at(0), None);
        add_weeks(&store, &[MONDAY, day(14)]);
        let half = WeekDraft {
            minutes: Some(200),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(MONDAY), day(7), half).unwrap();
        let long = WorkoutDraft {
            minutes: Some(400),
            ..workout(day(16), Kind::Hike)
        };
        add_workout(&store, long);
        add_date(&store, "Town Run", DateKind::Race, day(13), day(13));

        let shown: Vec<_> = overview(&store, day(8)).unwrap().items;
        let shown = shown.into_iter().map(|item| match item {
            Item::Week(week) => (week.monday, week.planned, week.share),
            Item::Date(date) => (date.draft.first_day, None, -1.0),
        });
        let expected = [
            (day(0), None, 0.0),
            (day(0), None, -1.0),
            (day(7), Some(200), 0.5),
            (day(13), None, -1.0),
            (day(14), Some(400), 1.0),
        ];
        assert_eq!(shown.collect::<Vec<_>>(), expected);
        let opened = [-9, 0, 13, 14, 60].map(open_at);
        assert_eq!(opened, [0, 0, 2, 4, 4].map(Some));
    }
}
