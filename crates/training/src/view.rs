//! What the screens show: the card on Health, one week, and the list of all weeks.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::TrainingError;
use crate::actual::{Actual, Outcome, WorkoutActual};
use crate::hint::{Hint, hints};
use crate::load::{Growth, load};
use crate::plan::{
    DateDraft, DateKind, KeyDate, Plan, Source, WeekDraft, Workout, WorkoutDraft, monday_of,
    sunday_of,
};

#[derive(Debug, PartialEq)]
pub struct Card {
    /// The workouts of today with what became of them, or those of the next day that has any not
    /// done yet. Empty when none are left.
    pub workouts: Vec<WorkoutActual>,
    /// The next race, or the one that is on.
    pub race: Option<Race>,
    /// How many times the usual load the last week had, if that is rising too fast.
    pub too_fast: Option<f64>,
}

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
    /// From Monday to Sunday.
    pub days: Vec<Day>,
}

#[derive(Debug, PartialEq)]
pub enum WeekState {
    InPlan {
        week: WeekDraft,
        /// The name of the typical week it is filled from.
        filled_from: Option<String>,
        /// How many workouts on foot say no time and have no activity, so the hours lack them.
        untimed: u32,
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
    },
}

#[derive(Debug, PartialEq)]
pub struct Day {
    pub day: Date,
    pub workouts: Vec<Workout>,
    /// Those the day belongs to.
    pub dates: Vec<KeyDate>,
}

/// All weeks with the key dates between them, by their first day.
#[derive(Debug, PartialEq)]
pub struct Overview {
    pub items: Vec<Item>,
    /// The index of this week, else of the next one, else of the last. None without weeks.
    pub open_at: Option<usize>,
    pub usual: Option<UsualWeek>,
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
    /// On foot: the target, or what is planned without one. None if there is neither.
    pub minutes: Option<u32>,
    pub has_target: bool,
    /// Of the week with the most, planned or done, for the bar.
    pub share: f64,
    /// What was done on foot in a week that is over. None if nothing is known of it.
    pub done: Option<u32>,
    /// On the scale of `share`.
    pub done_share: Option<f64>,
    pub note: Option<String>,
    /// In the first of the weeks in a row with its phase: the last day of that.
    pub phase_until: Option<Date>,
    pub has_race: bool,
    /// Every day of it is time off.
    pub is_time_off: bool,
}

#[derive(Debug, PartialEq)]
pub struct UsualWeek {
    pub id: String,
    /// On foot.
    pub minutes: u32,
    /// How many weeks from this one on use it.
    pub weeks: u32,
}

/// None without a plan.
pub fn card(store: &Store, today: Date) -> Result<Option<Card>, TrainingError> {
    let Plan {
        weeks,
        workouts,
        dates,
        ..
    } = Plan::adapted(store.conn())?;
    if weeks.is_empty() && dates.is_empty() {
        return Ok(None);
    }
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&workouts);
    let ahead = workouts.iter().filter(|w| w.draft.day >= today);
    let ahead = ahead.map(|workout| WorkoutActual {
        outcome: actual.outcome(workout, &completing, today),
        workout: workout.clone(),
    });
    // One of a day to come that is done already is no longer ahead, and neither is a rest.
    let mut ahead = ahead
        .filter(|w| match w.outcome {
            None => false,
            Some(Outcome::Done { .. }) => w.workout.draft.day == today,
            Some(_) => true,
        })
        .peekable();
    let day = ahead.peek().map(|w| w.workout.draft.day);
    let race = dates
        .into_iter()
        .map(|date| date.draft)
        .find(|date| date.kind == DateKind::Race && date.last_day >= today);
    let load = load(store, today)?.filter(|load| load.growth == Growth::TooFast);
    Ok(Some(Card {
        too_fast: load.map(|load| load.ratio),
        workouts: ahead
            .take_while(|w| Some(w.workout.draft.day) == day)
            .collect(),
        race: race.map(|race| Race::of(&race, today)),
    }))
}

impl Race {
    pub(crate) fn of(race: &DateDraft, today: Date) -> Self {
        Self {
            days_left: u32::try_from((race.first_day - today).get_days()).unwrap_or_default(),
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

/// The week of `day`, whether the plan has it or not.
pub fn week(store: &Store, day: Date, today: Date) -> Result<WeekPage, TrainingError> {
    let plan = Plan::load(store.conn())?;
    let monday = monday_of(day);
    let shown = Plan::adapted(store.conn())?.workouts;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&shown);
    let untimed = shown.iter().filter(|w| {
        let is_untimed = w.draft.kind.is_on_foot() && w.draft.minutes.is_none();
        is_untimed && monday_of(w.draft.day) == monday && !completing.contains_key(&*w.id)
    });
    let untimed = untimed.count() as u32;
    let state = match (plan.weeks.first(), plan.weeks.last()) {
        (Some((first_monday, _)), _) if monday < *first_monday => WeekState::BeforePlan {
            first_monday: *first_monday,
        },
        (_, Some((last_monday, _))) if monday > *last_monday => WeekState::AfterPlan {
            last_sunday: sunday_of(*last_monday),
        },
        (None, _) | (_, None) => WeekState::NoPlan,
        _ => match plan.weeks.iter().find(|(m, _)| *m == monday) {
            Some((_, week)) => WeekState::InPlan {
                filled_from: plan
                    .typical_of(week)
                    .map(|typical| typical.draft.name.clone()),
                week: week.clone(),
                untimed,
            },
            None => WeekState::Gap,
        },
    };
    let day = |day: Date| Day {
        day,
        workouts: cloned(&shown, |w| w.draft.day == day),
        dates: cloned(&plan.dates, |d| d.draft.covers(day)),
    };
    Ok(WeekPage {
        monday,
        can_be_filled: sunday_of(monday) > today && matches!(state, WeekState::InPlan { .. }),
        state,
        hints: hints(&plan, monday),
        days: (0..7)
            .map(|days| day(monday.saturating_add(days.days())))
            .collect(),
    })
}

pub fn overview(store: &Store, today: Date) -> Result<Overview, TrainingError> {
    let plan = Plan::load(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let shown = Plan::adapted(store.conn())?.workouts;
    let completing = actual.completing(&shown);
    let usual = plan.typical.iter().find(|typical| typical.is_usual);
    let usual = usual.map(|usual| {
        let ahead = plan.weeks.iter().filter(|(m, _)| *m >= monday_of(today));
        let mut of_foot = Vec::from_iter(&usual.draft.workouts);
        of_foot.retain(|workout| workout.kind.is_on_foot());
        let uses = |week: &WeekDraft| week.source == Source::Usual && week.has_goal();
        UsualWeek {
            id: usual.id.clone(),
            minutes: of_foot.iter().filter_map(|workout| workout.minutes).sum(),
            weeks: ahead.filter(|(_, week)| uses(week)).count() as u32,
        }
    });
    let mut weeks: Vec<_> = plan
        .weeks
        .into_iter()
        .map(|(monday, week)| {
            let sunday = sunday_of(monday);
            let has = |kind, day| {
                let mut dates = plan.dates.iter().map(|date| &date.draft);
                dates.any(|date| date.kind == kind && date.covers(day))
            };
            let planned = plan.workouts.iter().map(|w| &w.draft);
            let planned = minutes_on_foot(planned.filter(|w| (monday..=sunday).contains(&w.day)));
            WeekRow {
                monday,
                sunday,
                phase: week.phase,
                is_key: week.is_key,
                is_lighter: week.is_lighter,
                is_this_week: monday == monday_of(today),
                has_target: week.minutes.is_some(),
                minutes: week.minutes.or((planned > 0).then_some(planned)),
                share: 0.0,
                done: actual.past_minutes(monday, &shown, &completing, today),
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
            }
        })
        .collect();
    for phase in weeks.chunk_by_mut(|week, next| week.phase == next.phase) {
        let until = phase.last().map(|week| week.sunday);
        if let Some(first) = phase.first_mut().filter(|week| week.phase.is_some()) {
            first.phase_until = until;
        }
    }
    let sizes = weeks.iter().flat_map(|w| [w.minutes, w.done]);
    let most = sizes.flatten().max().unwrap_or(0);
    let weeks = weeks.into_iter().map(|week| {
        let share = share(week.minutes.unwrap_or(0), most).unwrap_or(0.0);
        Item::Week(WeekRow {
            share,
            done_share: week.done.and_then(|done| self::share(done, most)),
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
    })
}

fn minutes_on_foot<'a>(workouts: impl Iterator<Item = &'a WorkoutDraft>) -> u32 {
    let on_foot = workouts.filter(|w| w.kind.is_on_foot());
    on_foot.filter_map(|w| w.minutes).sum()
}

/// At most 1, None of nothing.
pub(crate) fn share(part: u32, whole: u32) -> Option<f64> {
    (whole > 0).then(|| (f64::from(part) / f64::from(whole)).min(1.0))
}

fn cloned<T: Clone>(all: &[T], is_shown: impl Fn(&T) -> bool) -> Vec<T> {
    all.iter().filter(|item| is_shown(item)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{
        add_date, add_weeks, add_workout, date_of, done, edit, publish, store, workout,
    };
    use crate::{Correction, Kind, Progress, correct, save_date, save_week, week_actual};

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

        let page = super::week(&store, day(4), MONDAY).unwrap();
        let WeekState::InPlan { untimed, .. } = page.state else {
            panic!("{:?}", page.state);
        };
        let totals = week_actual(&store, day(4), MONDAY).unwrap().totals.unwrap();
        // Without a typical week it does not matter how far they are off.
        let numbers = |progress: Progress| (progress.target, progress.planned, progress.off);
        assert_eq!(numbers(totals.minutes), (Some(400), 240, None));
        assert_eq!(numbers(totals.climb), (Some(1000), 1250, None));
        // The bike and the rest do not count.
        assert_eq!(untimed, 2);
        // Once done, the hike has a time.
        publish(&store, &done(1, day(1), "hiking", 70, 5000));
        let done_hike = super::week(&store, day(4), MONDAY).unwrap().state;
        assert!(matches!(done_hike, WeekState::InPlan { untimed: 1, .. }));
        assert_eq!(page.monday, MONDAY);
        let can_be_filled = |today| super::week(&store, MONDAY, today).unwrap().can_be_filled;
        assert_eq!([5, 6].map(|today| can_be_filled(day(today))), [true, false]);
        assert_eq!(page.days[6].day, date(2027, 1, 3));
        let counts: Vec<_> = page.days.iter().map(|d| d.workouts.len()).collect();
        assert_eq!(counts, [1, 5, 1, 1, 0, 2, 1]);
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
        assert_eq!(state(day(21)), WeekState::AfterPlan { last_sunday });
        assert!(matches!(state(day(20)), WeekState::InPlan { .. }));
    }

    #[test]
    fn the_card_shows_today_or_the_next_workout() {
        let store = store();
        assert_eq!(card(&store, MONDAY).unwrap(), None);
        add_weeks(&store, &[MONDAY, day(7)]);
        add_workout(&store, workout(day(0), Kind::Run));
        add_workout(&store, workout(day(0), Kind::Strength));
        add_workout(&store, workout(day(1), Kind::Rest));
        add_workout(&store, workout(day(8), Kind::Bike));
        let shown = |offset| {
            let card = card(&store, day(offset)).unwrap().unwrap();
            let workouts = card.workouts.into_iter();
            let shown = workouts.map(|w| (w.workout.draft.day, w.workout.draft.kind));
            shown.collect::<Vec<_>>()
        };
        let both = [(day(0), Kind::Run), (day(0), Kind::Strength)];
        assert_eq!(shown(-3), both);
        assert_eq!(shown(0), both);
        assert_eq!(shown(1), [(day(8), Kind::Bike)]);
        assert_eq!(shown(9), []);
    }

    #[test]
    fn the_card_shows_what_is_done_only_today() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        add_workout(&store, workout(day(1), Kind::Run));
        let friday = add_workout(&store, workout(day(4), Kind::Run));
        add_workout(&store, workout(day(5), Kind::Bike));
        for id in [1, 2] {
            publish(&store, &done(id, day(1), "running", 60, 0));
        }
        let link = Correction::Link(2);
        correct(&store, uuid::Uuid::now_v7(), 1, &friday, link).unwrap();
        let shown = |offset| {
            let workouts = card(&store, day(offset)).unwrap().unwrap().workouts;
            let shown = workouts.iter().map(|w| {
                let is_done = matches!(w.outcome, Some(Outcome::Done { .. }));
                (w.workout.draft.day, is_done)
            });
            shown.collect::<Vec<_>>()
        };
        assert_eq!(shown(1), [(day(1), true)]);
        // Friday's run was done on Tuesday.
        assert_eq!(shown(2), [(day(5), false)]);
        assert_eq!(shown(4), [(day(4), true)]);
    }

    #[test]
    fn the_card_warns_only_of_a_load_that_rises_too_fast() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let warns = |this_week| {
            for (id, offset, load) in [(1, -30, 0.0), (2, -10, 100.0), (3, 0, this_week)] {
                let mut run = done(id, day(offset), "running", 60, 0);
                run.load = Some(load);
                publish(&store, &run);
            }
            card(&store, MONDAY).unwrap().unwrap().too_fast
        };
        // 60 against (100 + 60) / 4 is 1.5.
        assert_eq!(warns(60.0), None);
        assert_eq!(warns(100.0), Some(2.0));
    }

    #[test]
    fn the_card_counts_the_days_to_the_next_race() {
        let store = store();
        add_date(&store, "Later Trail", DateKind::Race, day(40), day(40));
        add_date(&store, "Two Day Run", DateKind::Race, day(10), day(11));
        add_date(&store, "Festival", DateKind::Note, day(2), day(3));
        let race = |offset| card(&store, day(offset)).unwrap().unwrap().race;
        let next = |offset| race(offset).map(|race| (race.name, race.days_left));
        assert_eq!(next(0), Some(("Two Day Run".to_owned(), 10)));
        assert_eq!(next(11), Some(("Two Day Run".to_owned(), 0)));
        assert_eq!(next(12), Some(("Later Trail".to_owned(), 28)));
        assert_eq!(next(41), None);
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
            Item::Week(week) => (week.monday, week.minutes, week.share),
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
