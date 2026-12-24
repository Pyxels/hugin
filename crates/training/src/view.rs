//! What the screens show: the card on Health, one week, and the list of all weeks.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::TrainingError;
use crate::actual::Actual;
use crate::fill::{CLIMB_STEP, MINUTES_STEP};
use crate::hint::{Hint, hints};
use crate::load::{Growth, load};
use crate::plan::{
    DateKind, KeyDate, Kind, Plan, WeekDraft, Workout, WorkoutDraft, monday_of, sunday_of,
};
use crate::typical::typical_weeks;

#[derive(Debug, PartialEq)]
pub struct Card {
    /// The workouts of today, or of the next day that has any. Empty when none are left.
    pub workouts: Vec<Workout>,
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
        targets: Box<Targets>,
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
    },
}

/// The targets of a week with what its workouts add up to.
#[derive(Debug, PartialEq)]
pub struct Targets {
    /// On foot.
    pub minutes: Goal,
    /// On foot and touring.
    pub climb: Goal,
    /// The distance on foot of the longest day.
    pub longest: Goal,
    /// How many workouts on foot say no time, so the hours lack them.
    pub untimed: u32,
}

#[derive(Debug, PartialEq)]
pub struct Goal {
    pub target: Option<u32>,
    pub planned: u32,
    /// Of the target, at most 1. None without one.
    pub share: Option<f64>,
    /// In a week with a typical week: how much more than the target filling could not avoid, less
    /// below 0. None if it fits.
    pub off: Option<i32>,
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
    /// Of the week with the most, planned or done, for the bar.
    pub share: f64,
    /// What was done on foot in a week that is over. None if nothing is known of it.
    pub done: Option<u32>,
    /// On the scale of `share`.
    pub done_share: Option<f64>,
}

/// None without a plan.
pub fn card(store: &Store, today: Date) -> Result<Option<Card>, TrainingError> {
    let Plan {
        weeks,
        workouts,
        dates,
    } = Plan::load(store.conn())?;
    if weeks.is_empty() && dates.is_empty() {
        return Ok(None);
    }
    let mut ahead = workouts
        .into_iter()
        .filter(|w| w.draft.day >= today && w.draft.kind != Kind::Rest)
        .peekable();
    let day = ahead.peek().map(|w| w.draft.day);
    let race = dates
        .into_iter()
        .map(|date| date.draft)
        .find(|date| date.kind == DateKind::Race && date.last_day >= today);
    let load = load(store, today)?.filter(|load| load.growth == Growth::TooFast);
    Ok(Some(Card {
        too_fast: load.map(|load| load.ratio),
        workouts: ahead.take_while(|w| Some(w.draft.day) == day).collect(),
        race: race.map(|race| Race {
            days_left: u32::try_from((race.first_day - today).get_days()).unwrap_or_default(),
            first_day: race.first_day,
            name: race.name,
        }),
    }))
}

/// The workout `id`. None once it is deleted, as below.
pub fn workout(store: &Store, id: &str) -> Result<Option<Workout>, TrainingError> {
    let mut workouts = Plan::load(store.conn())?.workouts.into_iter();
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
    let actual = Actual::load(store.conn())?;
    // As filling counts them.
    let mut sized = plan.workouts.clone();
    for workout in &mut sized {
        if let Some(done) = actual.as_linked(workout) {
            workout.draft = done;
        }
    }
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
                targets: Box::new(targets(&sized, monday, week)),
                filled_from: typical_week_name(store, week)?,
                week: week.clone(),
            },
            None => WeekState::Gap,
        },
    };
    let day = |day: Date| Day {
        day,
        workouts: cloned(&plan.workouts, |w| w.draft.day == day),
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

fn typical_week_name(store: &Store, week: &WeekDraft) -> Result<Option<String>, TrainingError> {
    let Some(id) = &week.typical_week else {
        return Ok(None);
    };
    let mut typical = typical_weeks(store)?.into_iter();
    let typical = typical.find(|typical| typical.id == *id);
    Ok(typical.map(|typical| typical.draft.name))
}

pub fn overview(store: &Store, today: Date) -> Result<Overview, TrainingError> {
    let plan = Plan::load(store.conn())?;
    let actual = Actual::load(store.conn())?;
    let completing = actual.completing(&plan.workouts);
    let weeks: Vec<_> = plan
        .weeks
        .into_iter()
        .map(|(monday, week)| {
            let sunday = sunday_of(monday);
            let planned = plan.workouts.iter().map(|w| &w.draft);
            let planned = minutes_on_foot(planned.filter(|w| (monday..=sunday).contains(&w.day)));
            WeekRow {
                monday,
                sunday,
                phase: week.phase,
                is_key: week.is_key,
                is_lighter: week.is_lighter,
                is_this_week: monday == monday_of(today),
                minutes: week.minutes.or((planned > 0).then_some(planned)),
                share: 0.0,
                done: actual.past_minutes(monday, &plan.workouts, &completing, today),
                done_share: None,
            }
        })
        .collect();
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
    Ok(Overview { items, open_at })
}

pub(crate) fn targets(workouts: &[Workout], monday: Date, week: &WeekDraft) -> Targets {
    let sunday = sunday_of(monday);
    let planned = workouts.iter().map(|w| &w.draft);
    let planned: Vec<_> = planned
        .filter(|w| (monday..=sunday).contains(&w.day))
        .collect();
    let goal = |target: Option<u32>, planned| Goal {
        target,
        planned,
        share: target.and_then(|target| share(planned, target)),
        off: None,
    };
    // Less than a step is only rounding.
    let fitted = |target: Option<u32>, planned: u32, step: u32| Goal {
        off: target
            .filter(|target| week.typical_week.is_some() && planned.abs_diff(*target) >= step)
            .map(|target| planned.cast_signed() - target.cast_signed()),
        ..goal(target, planned)
    };
    let on_foot = || planned.iter().filter(|w| w.kind.is_on_foot());
    let distance_of = |day: Date| {
        let on_day = on_foot().filter(|w| w.day == day);
        on_day.filter_map(|w| w.distance).sum()
    };
    let climbing = planned.iter().filter(|w| w.kind.climbs());
    Targets {
        minutes: fitted(
            week.minutes,
            minutes_on_foot(planned.iter().copied()),
            MINUTES_STEP,
        ),
        climb: fitted(
            week.climb,
            climbing.filter_map(|w| w.climb).sum(),
            CLIMB_STEP,
        ),
        longest: goal(
            week.longest,
            on_foot().map(|w| distance_of(w.day)).max().unwrap_or(0),
        ),
        untimed: on_foot().filter(|w| w.minutes.is_none()).count() as u32,
    }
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
    use crate::fixture::{add_date, add_weeks, add_workout, done, edit, publish, store, workout};
    use crate::save_week;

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
        // The longest day has two, after New Year.
        add(5, Kind::Race, 60, 10, 200);
        add(5, Kind::Hike, 60, 5, 100);
        add(6, Kind::Run, 80, 14, 0);
        add(7, Kind::Run, 500, 80, 5000);
        for kind in [Kind::Hike, Kind::Race, Kind::Bike, Kind::Rest] {
            add_workout(&store, workout(day(1), kind));
        }

        let page = super::week(&store, day(4), MONDAY).unwrap();
        let WeekState::InPlan { targets, .. } = page.state else {
            panic!("{:?}", page.state);
        };
        let goal = |target, planned, share| Goal {
            target,
            planned,
            share,
            off: None,
        };
        assert_eq!(targets.minutes, goal(Some(400), 240, Some(0.6)));
        assert_eq!(targets.climb, goal(Some(1000), 1250, Some(1.0)));
        assert_eq!(targets.longest, goal(None, 15_000, None));
        // The bike and the rest do not count.
        assert_eq!(targets.untimed, 2);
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
            let shown = workouts.map(|w| (w.draft.day, w.draft.kind));
            shown.collect::<Vec<_>>()
        };
        let both = [(day(0), Kind::Run), (day(0), Kind::Strength)];
        assert_eq!(shown(-3), both);
        assert_eq!(shown(0), both);
        assert_eq!(shown(1), [(day(8), Kind::Bike)]);
        assert_eq!(shown(9), []);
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
        add_date(&store, "Holiday", DateKind::NoRunning, MONDAY, day(9));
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
