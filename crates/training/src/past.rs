//! What Health shows of the training that was done: the load of each day, how hard it was, and the
//! activities against the plan.

use std::collections::HashMap;
use std::iter;

use hugin_store::{Store, activity};
use jiff::ToSpan;
use jiff::civil::{Date, Time};

use crate::TrainingError;
use crate::activity::Activity;
use crate::actual::{Actual, Measure, Outcome};
use crate::load::{EasyShare, Load, easy_share, is_mostly_above_easy, load_of};
use crate::plan::{Kind, LONG, Plan, Workout, monday_of};

/// The hardest workout of a day, from the easiest on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effort {
    /// Nothing, or only what is no training, such as a walk that was not planned.
    Rest,
    Easy,
    /// Planned as hard, or mostly above heart rate zone 2.
    Hard,
    /// Planned as the long one and not cut short, or 90 minutes and more.
    Long,
}

#[derive(Debug, PartialEq)]
pub struct DayLoad {
    pub day: Date,
    pub parts: Vec<LoadPart>,
    /// None if Garmin gave none.
    pub load: Option<f64>,
    /// Of the highest day it is shown with.
    pub share: f64,
    /// Whether it is known that nothing was done.
    pub is_rest: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeekLoad {
    /// None if Garmin gave none.
    pub load: Option<f64>,
    /// Of the highest week it is shown with.
    pub share: f64,
}

/// One activity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadPart {
    pub kind: Kind,
    /// As it was planned.
    pub is_hard: bool,
    pub load: Option<f64>,
    /// Of the highest day it is shown with.
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoneActivity {
    pub activity: Activity,
    /// On the clock where it was recorded.
    pub started: Option<Time>,
    pub plan: InPlan,
    /// By heart rate zones. None without any heart rate.
    pub zones: Option<EasyShare>,
}

/// Whether an activity counted in the plan.
#[derive(Debug, Clone, PartialEq)]
pub enum InPlan {
    /// It completes this one.
    Planned {
        workout: Box<Workout>,
        is_shorter: bool,
        is_faster: bool,
    },
    /// Whether it still counts for the goals of its week: on foot or climbing.
    Extra { counts: bool },
    /// Its week has no plan.
    NoPlan,
}

/// The activities of a month.
#[derive(Debug, PartialEq)]
pub struct MonthDone {
    pub first: Date,
    /// Of all of them.
    pub minutes: u32,
    /// The newest first.
    pub activities: Vec<DoneActivity>,
}

/// The load of an activity among those of its week and the three before.
#[derive(Debug, PartialEq)]
pub struct ActivityLoads {
    /// Every day from the first Monday on. The last one is that of the activity, with its load only.
    pub days: Vec<DayLoad>,
    /// How hard those with more load were, each once. Empty if it has the most, None if every
    /// kind of training there was in these weeks had some.
    pub more: Option<Vec<Effort>>,
}

/// Everything done, matched with the plan.
pub struct Past {
    plan: Plan,
    actual: Actual,
    /// The index of the workout an activity completes, by the id of the activity.
    completed: HashMap<i64, usize>,
    /// By the id of the activity.
    started: HashMap<i64, Time>,
    today: Date,
}

impl Past {
    pub fn load(store: &Store, today: Date) -> Result<Self, TrainingError> {
        let plan = Plan::adapted(store.conn())?;
        let actual = Actual::load(store.conn())?;
        let completed = {
            let completing = actual.completing(&plan.workouts);
            let workouts = plan.workouts.iter().enumerate();
            workouts
                .filter_map(|(index, w)| Some((completing.get(w.id.as_str())?.id, index)))
                .collect()
        };
        let started = activity::all(store.conn())?.into_iter();
        let started = started.filter_map(|a| Some((a.id, a.started?.time())));
        Ok(Self {
            started: started.collect(),
            plan,
            actual,
            completed,
            today,
        })
    }

    /// The load as of each day from `from` to `to`. As [`crate::load`] says it on that day.
    pub fn loads(&self, from: Date, to: Date) -> Vec<(Date, Option<Load>)> {
        days(from, to)
            .map(|day| (day, load_of(&self.actual.activities, day)))
            .collect()
    }

    /// The hardest workout of each day from `from` to `to`. None while it is not known.
    pub fn efforts(&self, from: Date, to: Date) -> Vec<(Date, Option<Effort>)> {
        let mut hardest: HashMap<Date, Effort> = HashMap::new();
        let done = self.actual.activities.iter();
        let done = done.map(|activity| (activity.day, self.effort(activity)));
        let marked = self.marked().map(|w| (w.draft.day, effort_of(w)));
        for (day, effort) in done.chain(marked) {
            let day = hardest.entry(day).or_insert(effort);
            *day = effort.max(*day);
        }
        let known = |day| match hardest.get(&day) {
            // A walk before the watch has uploaded the rest of the day.
            None | Some(Effort::Rest) => self.is_complete(day).then_some(Effort::Rest),
            found => found.copied(),
        };
        days(from, to).map(|day| (day, known(day))).collect()
    }

    /// The week of `day` from Monday to Sunday.
    pub fn week(&self, day: Date) -> Vec<DayLoad> {
        let monday = monday_of(day);
        let mut week: Vec<_> = days(monday, monday.saturating_add(6.days()))
            .map(|day| self.day_load(day))
            .collect();
        scale(&mut week);
        week
    }

    /// The load of everything in the week of `day`. None if Garmin gave none.
    pub fn week_load(&self, day: Date) -> Option<f64> {
        let monday = monday_of(day);
        let of_week = self.actual.activities.iter();
        sum(of_week.filter(|a| monday_of(a.day) == monday))
    }

    /// Those of some weeks that are shown together, by their Mondays.
    pub fn week_loads(&self, mondays: &[Date]) -> Vec<WeekLoad> {
        let loads: Vec<_> = mondays.iter().map(|m| self.week_load(*m)).collect();
        let most = loads
            .iter()
            .flatten()
            .fold(0.0, |most, load| load.max(most));
        let share = |load: Option<f64>| load.filter(|_| most > 0.0).map_or(0.0, |l| l / most);
        let loads = loads.into_iter();
        loads
            .map(|load| WeekLoad {
                load,
                share: share(load),
            })
            .collect()
    }

    /// The activities of `day` in the order they were started.
    pub fn on(&self, day: Date) -> Vec<DoneActivity> {
        let of_day = self.actual.activities.iter().filter(|a| a.day == day);
        of_day.map(|activity| self.done(activity)).collect()
    }

    /// The workouts of `day` that are only marked as done.
    pub fn marked_on(&self, day: Date) -> Vec<Workout> {
        let of_day = self.marked().filter(|workout| workout.draft.day == day);
        of_day.cloned().collect()
    }

    /// The months that have an activity, the newest first.
    pub fn months(&self) -> Vec<MonthDone> {
        let mut months: Vec<MonthDone> = Vec::new();
        for activity in self.actual.activities.iter().rev() {
            let first = activity.day.first_of_month();
            if months.last().is_none_or(|month| month.first != first) {
                months.push(MonthDone {
                    first,
                    minutes: 0,
                    activities: Vec::new(),
                });
            }
            if let Some(month) = months.last_mut() {
                month.minutes += activity.minutes().unwrap_or(0);
                month.activities.push(self.done(activity));
            }
        }
        months
    }

    /// How many activities there are, and the newest one.
    pub fn latest(&self) -> Option<(u32, &Activity)> {
        let count = self.actual.activities.len() as u32;
        Some((count, self.actual.activities.last()?))
    }

    /// The day of the oldest activity.
    pub fn first_day(&self) -> Option<Date> {
        Some(self.actual.activities.first()?.day)
    }

    /// None once Garmin has deleted it.
    pub fn activity(&self, id: i64) -> Option<DoneActivity> {
        let mut all = self.actual.activities.iter();
        all.find(|a| a.id == id).map(|activity| self.done(activity))
    }

    /// What was measured beside what was planned, of those both have. Empty if it was not planned.
    pub fn measures(&self, done: &DoneActivity) -> Vec<Measure> {
        match &done.plan {
            InPlan::Planned { workout, .. } => Measure::all(&done.activity, &workout.draft),
            InPlan::Extra { .. } | InPlan::NoPlan => Vec::new(),
        }
    }

    /// None if Garmin gave the activity no load.
    pub fn loads_around(&self, activity: &Activity) -> Option<ActivityLoads> {
        let own = activity.load?;
        let first = monday_of(activity.day).saturating_sub(21.days());
        let mut loads: Vec<_> = days(first, activity.day)
            .map(|day| self.day_load(day))
            .collect();
        if let Some(last) = loads.last_mut() {
            last.parts = vec![self.part(activity)];
            last.load = Some(own);
        }
        scale(&mut loads);
        let nearby = self.actual.activities.iter();
        let nearby = nearby.filter(|a| (first..=activity.day).contains(&a.day));
        let (mut kinds, mut more) = (Vec::new(), Vec::new());
        for other in nearby {
            let effort = self.effort(other);
            kinds.push(effort);
            if other.load > Some(own) {
                more.push(effort);
            }
        }
        more.sort();
        more.dedup();
        let mut trained = kinds.iter().filter(|kind| **kind != Effort::Rest);
        let is_all = !more.is_empty() && trained.all(|kind| more.contains(kind));
        Some(ActivityLoads {
            days: loads,
            more: (!is_all).then_some(more),
        })
    }

    fn workout(&self, activity: &Activity) -> Option<&Workout> {
        let index = self.completed.get(&activity.id)?;
        self.plan.workouts.get(*index)
    }

    fn outcome(&self, workout: &Workout, activity: Option<&Activity>) -> Option<Outcome> {
        let completing = activity.map(|activity| (workout.id.as_str(), activity));
        let completing = completing.into_iter().collect();
        self.actual.outcome(workout, &completing, self.today)
    }

    fn done(&self, activity: &Activity) -> DoneActivity {
        let plan = match self.workout(activity) {
            Some(workout) => {
                let (is_shorter, is_faster) = match self.outcome(workout, Some(activity)) {
                    Some(Outcome::Done {
                        is_shorter,
                        is_faster,
                        ..
                    }) => (is_shorter, is_faster),
                    _ => (false, false),
                };
                InPlan::Planned {
                    workout: Box::new(workout.clone()),
                    is_shorter,
                    is_faster,
                }
            }
            None if self.plan.week(monday_of(activity.day)).is_some() => InPlan::Extra {
                counts: activity.kind.climbs(),
            },
            None => InPlan::NoPlan,
        };
        DoneActivity {
            zones: easy_share(iter::once(activity)),
            started: self.started.get(&activity.id).copied(),
            activity: activity.clone(),
            plan,
        }
    }

    /// As it was done, whatever the plan said.
    fn effort(&self, activity: &Activity) -> Effort {
        let workout = self.workout(activity);
        if workout.is_none() && !activity.is_always_training() {
            return Effort::Rest;
        }
        let is_long = workout.is_some_and(|workout| {
            let is_shorter = matches!(
                self.outcome(workout, Some(activity)),
                Some(Outcome::Done {
                    is_shorter: true,
                    ..
                })
            );
            workout.is_long() && !is_shorter
        });
        if is_long || activity.minutes() >= Some(LONG) {
            Effort::Long
        } else if workout.is_some_and(|w| w.draft.is_hard) || is_mostly_above_easy(activity) {
            Effort::Hard
        } else {
            Effort::Easy
        }
    }

    /// The workouts that are marked as done and have no activity.
    fn marked(&self) -> impl Iterator<Item = &Workout> {
        let workouts = self.plan.workouts.iter().enumerate();
        let has_activity = |index: &usize| self.completed.values().any(|used| used == index);
        workouts
            .filter(move |(index, workout)| {
                workout.draft.day <= self.today
                    && matches!(self.outcome(workout, None), Some(Outcome::Done { .. }))
                    && !has_activity(index)
            })
            .map(|(_, workout)| workout)
    }

    /// Whether everything that was done on `day` is there.
    fn is_complete(&self, day: Date) -> bool {
        let complete = self.actual.complete.as_ref();
        complete.is_some_and(|days| days.contains(&day)) && day < self.today
    }

    /// Not yet scaled.
    fn day_load(&self, day: Date) -> DayLoad {
        let of_day = || self.actual.activities.iter().filter(|a| a.day == day);
        let parts: Vec<_> = of_day().map(|activity| self.part(activity)).collect();
        DayLoad {
            day,
            load: sum(of_day()),
            share: 0.0,
            is_rest: parts.is_empty() && self.is_complete(day),
            parts,
        }
    }

    fn part(&self, activity: &Activity) -> LoadPart {
        LoadPart {
            kind: activity.kind,
            is_hard: self.workout(activity).is_some_and(|w| w.draft.is_hard),
            load: activity.load,
            share: 0.0,
        }
    }
}

/// Of a workout that is only marked as done.
fn effort_of(workout: &Workout) -> Effort {
    if workout.is_long() || workout.takes_long() {
        Effort::Long
    } else if workout.draft.is_hard {
        Effort::Hard
    } else {
        Effort::Easy
    }
}

fn days(from: Date, to: Date) -> impl Iterator<Item = Date> {
    from.series(1.day()).take_while(move |day| *day <= to)
}

fn sum<'a>(activities: impl Iterator<Item = &'a Activity>) -> Option<f64> {
    activities
        .filter_map(|activity| activity.load)
        .reduce(|sum, load| sum + load)
}

fn scale(days: &mut [DayLoad]) {
    let most = days.iter().filter_map(|day| day.load).fold(0.0, f64::max);
    if most <= 0.0 {
        return;
    }
    for day in days {
        day.share = day.load.unwrap_or(0.0) / most;
        for part in &mut day.parts {
            part.share = part.load.unwrap_or(0.0) / most;
        }
    }
}

#[cfg(test)]
mod tests {
    use hugin_store::activity::COMPLETE;
    use hugin_store::metric;
    use jiff::civil::date;
    use uuid::Uuid;

    use super::*;
    use crate::fixture::{add_weeks, add_workout, done, publish, store, workout};
    use crate::{Correction, WorkoutDraft, correct};

    const MONDAY: Date = date(2026, 12, 28);
    const TODAY: Date = date(2027, 1, 3);

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(offset.days())
    }

    /// All days before today are uploaded.
    fn uploaded() -> Store {
        let store = store();
        metric::set_complete(store.conn(), COMPLETE, day(-60)..TODAY).unwrap();
        store
    }

    fn plan(store: &Store, offset: i32, is_hard: bool, minutes: u32) -> String {
        let draft = WorkoutDraft {
            is_hard,
            minutes: Some(minutes),
            ..workout(day(offset), Kind::Run)
        };
        add_workout(store, draft)
    }

    fn efforts(store: &Store) -> Vec<Option<Effort>> {
        let past = Past::load(store, TODAY).unwrap();
        let efforts = past.efforts(MONDAY, TODAY).into_iter();
        efforts.map(|(_, effort)| effort).collect()
    }

    fn with(id: i64, offset: i32, sport: &str, minutes: u32, load: f64) -> activity::Activity {
        activity::Activity {
            load: Some(load),
            ..done(id, day(offset), sport, minutes, 5000)
        }
    }

    #[test]
    fn a_day_is_as_hard_as_its_hardest_workout() {
        let store = uploaded();
        add_weeks(&store, &[MONDAY]);
        plan(&store, 1, true, 50);
        publish(&store, &with(1, 1, "running", 50, 90.0));
        publish(&store, &with(2, 1, "yoga", 30, 5.0));
        // Not planned, and mostly above zone 2.
        let mut fast = with(3, 2, "running", 40, 90.0);
        fast.zones = [Some(300.0), Some(300.0), Some(1900.0), None, None];
        publish(&store, &fast);
        publish(&store, &with(4, 3, "walking", 120, 30.0));
        publish(&store, &with(5, 4, "road_biking", 90, 80.0));
        publish(&store, &with(6, 5, "running", 89, 80.0));
        use Effort::{Easy, Hard, Long, Rest};
        let expected = [Rest, Hard, Hard, Rest, Long, Easy];
        // Today is not over.
        let expected: Vec<_> = expected.map(Some).into_iter().chain([None]).collect();
        assert_eq!(efforts(&store), expected);

        // Neither is a day the watch has not uploaded.
        metric::set_complete(store.conn(), COMPLETE, day(-60)..day(3)).unwrap();
        let known = efforts(&store);
        assert_eq!(
            (known[0], known[3], known[4]),
            (Some(Rest), None, Some(Long))
        );
    }

    #[test]
    fn a_long_workout_cut_short_is_easy_and_one_marked_as_done_counts() {
        let store = uploaded();
        add_weeks(&store, &[MONDAY]);
        plan(&store, 0, false, 120);
        publish(&store, &with(1, 0, "running", 50, 50.0));
        plan(&store, 1, false, 120);
        publish(&store, &with(2, 1, "running", 70, 50.0));
        let marked = plan(&store, 2, true, 60);
        correct(&store, Uuid::now_v7(), 1, &marked, Correction::Mark).unwrap();
        plan(&store, 3, true, 60);
        let expected = [Effort::Easy, Effort::Long, Effort::Hard, Effort::Rest];
        assert_eq!(efforts(&store)[..4], expected.map(Some));
        let past = Past::load(&store, TODAY).unwrap();
        assert_eq!(past.marked_on(day(2)).len(), 1);
        assert_eq!(past.marked_on(day(1)).len(), 0);
    }

    #[test]
    fn a_past_load_is_what_it_was_on_its_day() {
        let store = uploaded();
        for n in 0..50 {
            let load = if n > 45 { 200.0 } else { 50.0 };
            let offset = n - 44;
            publish(&store, &with(n.into(), offset, "running", 50, load));
        }
        let past = Past::load(&store, TODAY).unwrap();
        let loads = past.loads(day(-30), TODAY);
        assert_eq!(loads.len(), 37);
        assert_eq!(loads[0].1, None, "in the first 28 days");
        for (day, load) in &loads {
            assert_eq!(*load, crate::load(&store, *day).unwrap(), "{day}");
        }
        let ratio = |offset| {
            let mut found = loads.iter().filter(|(d, _)| *d == day(offset));
            found.next().unwrap().1.unwrap().ratio
        };
        assert_eq!(ratio(1), 1.0);
        // Then come 200 a day: 5 and 2 days of a week, 26 and 2 of four.
        assert_eq!(ratio(3), 1.53);
    }

    #[test]
    fn a_week_has_the_load_of_each_day_and_rests_only_when_known() {
        let store = uploaded();
        add_weeks(&store, &[MONDAY]);
        plan(&store, 1, true, 50);
        publish(&store, &with(1, 1, "running", 50, 90.0));
        publish(&store, &with(2, 1, "strength_training", 30, 30.0));
        publish(&store, &with(3, 5, "running", 50, 60.0));
        publish(&store, &done(4, day(3), "running", 50, 9000));
        let past = Past::load(&store, TODAY).unwrap();
        let week = past.week(TODAY);
        let shown: Vec<_> = week.iter().map(|d| (d.load, d.share, d.is_rest)).collect();
        let rest = (None, 0.0, true);
        let expected = [
            rest,
            (Some(120.0), 1.0, false),
            rest,
            // Garmin gave no load.
            (None, 0.0, false),
            rest,
            (Some(60.0), 0.5, false),
            // Today can still have one.
            (None, 0.0, false),
        ];
        assert_eq!(shown, expected);
        let parts: Vec<_> = week[1].parts.iter().map(|p| (p.is_hard, p.share)).collect();
        assert_eq!(parts, [(true, 0.75), (false, 0.25)]);
        let weeks = past.week_loads(&[day(-7), MONDAY]);
        let weeks: Vec<_> = weeks.iter().map(|w| (w.load, w.share)).collect();
        assert_eq!(weeks, [(None, 0.0), (Some(180.0), 1.0)]);
    }

    #[test]
    fn an_activity_says_whether_it_counted() {
        let store = uploaded();
        add_weeks(&store, &[MONDAY]);
        let id = plan(&store, 1, false, 50);
        publish(&store, &with(1, 1, "running", 20, 90.0));
        publish(&store, &with(2, 2, "hiking", 40, 30.0));
        publish(&store, &with(3, 2, "strength_training", 40, 30.0));
        publish(&store, &with(4, -7, "running", 100, 100.0));
        publish(&store, &with(5, -28, "running", 100, 500.0));
        let past = Past::load(&store, TODAY).unwrap();
        let plan = |id| past.activity(id).unwrap().plan;
        assert!(matches!(
            plan(1),
            InPlan::Planned { workout, is_shorter: true, is_faster: false } if workout.id == id
        ));
        assert_eq!(plan(2), InPlan::Extra { counts: true });
        assert_eq!(plan(3), InPlan::Extra { counts: false });
        assert_eq!(plan(4), InPlan::NoPlan);
        assert_eq!(past.activity(9), None);
        assert_eq!(past.measures(&past.activity(1).unwrap()).len(), 1);
        let months = past.months();
        let shown = |month: &MonthDone| {
            let ids = month.activities.iter().map(|done| done.activity.id);
            (month.first, month.minutes, ids.collect::<Vec<_>>())
        };
        let (december, november) = (date(2026, 12, 1), date(2026, 11, 1));
        let months: Vec<_> = months.iter().map(shown).collect();
        // The strength counts with its pauses.
        let expected = [(december, 205, vec![3, 2, 1, 4]), (november, 100, vec![5])];
        assert_eq!(months, expected);

        // The one of four weeks before is too old.
        let loads = past
            .loads_around(&past.activity(2).unwrap().activity)
            .unwrap();
        assert_eq!((loads.days.len(), loads.days[0].day), (24, day(-21)));
        let last = loads.days.last().unwrap();
        assert_eq!((last.load, last.share), (Some(30.0), 0.3));
    }

    #[test]
    fn an_activity_names_the_kinds_with_more_load_unless_it_is_all_of_them() {
        let store = uploaded();
        publish(&store, &with(1, 0, "running", 50, 60.0));
        publish(&store, &with(2, 1, "running", 40, 40.0));
        publish(&store, &with(3, 2, "running", 100, 100.0));
        publish(&store, &with(4, 3, "running", 40, 50.0));
        publish(&store, &with(5, 4, "running", 40, 110.0));
        let more = |store: &Store, id| {
            let past = Past::load(store, TODAY).unwrap();
            let activity = past.activity(id).unwrap().activity;
            past.loads_around(&activity).unwrap().more
        };
        // There was no hard run.
        assert_eq!(more(&store, 4), None);
        assert_eq!(more(&store, 5), Some(vec![]));
        publish(&store, &with(6, 1, "walking", 60, 55.0));
        assert_eq!(more(&store, 4), None);
        publish(&store, &with(1, 0, "running", 50, 45.0));
        assert_eq!(more(&store, 4), Some(vec![Effort::Rest, Effort::Long]));
    }
}
