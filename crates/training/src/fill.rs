//! The workouts of a week from its typical week, fitted to its targets. The same input always gives
//! the same week.

use jiff::ToSpan;
use jiff::civil::Date;

use crate::Number;
use crate::column::usual_minutes;
use crate::plan::{DateDraft, DateKind, Kind, WeekDraft, WorkoutDraft, sunday_of};
use crate::spread::{Part, spread};
use crate::typical::TypicalWorkout;

pub(crate) const MINUTES_STEP: u32 = 5;
pub(crate) const CLIMB_STEP: u32 = 50;
const DISTANCE_STEP: u32 = 100;
/// The most climbing of the long workout, in metres per km.
const STEEPEST: u32 = 100;

pub(crate) struct Week<'a> {
    pub monday: Date,
    pub targets: &'a WeekDraft,
    /// Those of its typical week that are still to be placed.
    pub typical: Vec<&'a TypicalWorkout>,
    pub long: LongDay<'a>,
    /// What else stays, as all until today does.
    pub fixed: Vec<&'a WorkoutDraft>,
    /// What stays of what the user entered, imported or changed.
    pub own: Vec<Own<'a>>,
    pub dates: Vec<&'a DateDraft>,
    /// What never had its day in it: gone by before it was filled, or on time off that has begun. As
    /// it was planned, else as usual. The others do not get longer for it.
    pub gone: Vec<WorkoutDraft>,
    /// What is planned now, or was until time off took it, by the id of the typical workout.
    pub planned: Vec<(&'a str, &'a WorkoutDraft)>,
    /// What the goals were before, if they are what changes.
    pub before: Option<&'a WeekDraft>,
    pub limit: Limit,
    /// Whether it has one of [`crate::actual::Actual::open_races`], beside which nothing gets longer
    /// than usual, not even the long workout.
    pub has_open_race: bool,
    /// For a week that catches nothing up, which holds its hours.
    pub real: Option<Real>,
}

/// How large the workouts of a week may get for its goals. With any limit, what has only a distance
/// counts with its usual time and stays without one.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Limit {
    None,
    /// Not longer than planned, but for a longest day whose goal is raised.
    Planned,
    /// Not longer than planned, and as planned if the hours have room for that, whatever the other
    /// goals are.
    Kept,
    /// Km grow up to their usual size, the long workout up to its goal. Neither gets shorter.
    Usual,
}

/// The time of [`Week::gone`] on foot.
#[derive(Clone, Copy, Default)]
pub(crate) struct Gone {
    pub minutes: u32,
    /// Whether some of it has none.
    pub lacks_time: bool,
}

/// What the minutes on foot until today are, against what `own` and `fixed` of a week say.
#[derive(Clone, Copy, Default)]
pub(crate) struct Real {
    /// How much more of what is done, and planned today.
    pub extra: u32,
    /// Of what was missed. The others do not get longer for it.
    pub missed: u32,
}

impl Week<'_> {
    /// What is gone on foot.
    pub fn gone_on_foot(&self) -> Gone {
        let gone = self.gone.iter().filter(|w| w.kind.is_on_foot());
        Gone {
            minutes: gone.clone().filter_map(|workout| workout.minutes).sum(),
            lacks_time: gone.clone().any(|workout| workout.minutes.is_none()),
        }
    }

    /// Whether nobody knows how much time something on foot takes, one of `filled` or what else there
    /// is. Nothing gets longer than usual to reach the goal for the hours then.
    fn lacks_time(&self, filled: &[(&TypicalWorkout, WorkoutDraft)]) -> bool {
        let own = self.own.iter().filter(|own| !own.is_race);
        let own: Vec<_> = own.map(|own| self.long.counted(own)).collect();
        let others = self.fixed.iter().copied().chain(&self.gone).chain(&own);
        let mut all = others.chain(filled.iter().map(|(_, workout)| workout));
        self.has_open_race || all.any(|w| w.kind.is_on_foot() && w.minutes.is_none())
    }

    /// What stays, as it counts.
    fn staying(&self) -> impl Iterator<Item = WorkoutDraft> {
        let own = self.own.iter().map(|own| {
            let guess = usual_minutes(own.planned);
            let guess = guess.filter(|_| self.limit != Limit::None && !own.is_race);
            let own = self.long.counted(own);
            WorkoutDraft {
                minutes: own.minutes.or(guess),
                ..own
            }
        });
        let fixed = self.fixed.iter().map(|fixed| WorkoutDraft {
            minutes: self.time_of(fixed),
            ..(*fixed).clone()
        });
        own.chain(fixed)
    }

    fn time_of(&self, workout: &WorkoutDraft) -> Option<u32> {
        match self.limit {
            Limit::None => workout.minutes,
            _ => usual_minutes(workout),
        }
    }

    fn planned_for(&self, typical: &TypicalWorkout) -> Option<&WorkoutDraft> {
        let mut planned = self.planned.iter();
        let planned = planned.find(|(id, _)| typical.id.as_deref() == Some(id));
        planned.map(|(_, planned)| *planned)
    }

    /// What the days to come may take together with [`Self::staying`].
    fn room(&self, target: u32) -> u32 {
        let Real { extra, missed } = self.real.unwrap_or_default();
        (target + missed).saturating_sub(extra)
    }

    /// Whether all as it is planned takes no more than the goal for the hours.
    fn fits(&self, today: Date) -> bool {
        let filled = self.placed(today);
        let ahead = filled
            .iter()
            .map(|(typical, usual)| self.planned_for(typical).unwrap_or(usual).clone());
        let on_foot = self.staying().chain(ahead).filter(|w| w.kind.is_on_foot());
        let all: u32 = on_foot.filter_map(|w| self.time_of(&w)).sum();
        let target = self.targets.minutes;
        target.is_some_and(|target| all <= self.room(target))
    }

    /// How much a goal has grown. None where there was none.
    fn raise(&self, goal: impl Fn(&WeekDraft) -> Option<u32>) -> Option<u32> {
        let Some(before) = self.before else {
            return Some(0);
        };
        let (new, old) = goal(self.targets).zip(goal(before))?;
        Some(new.saturating_sub(old))
    }
}

pub(crate) struct Own<'a> {
    pub planned: &'a WorkoutDraft,
    pub is_race: bool,
    /// Whether it was entered, and not filled and then changed or moved.
    pub is_entered: bool,
    /// With the size of the activity linked to it.
    pub done: Option<&'a WorkoutDraft>,
}

/// The longest day of a week.
pub(crate) struct LongDay<'a> {
    longest: Option<u32>,
    typical: Option<(Date, &'a TypicalWorkout)>,
}

impl<'a> LongDay<'a> {
    pub fn new(monday: Date, targets: &WeekDraft, typical: &'a [TypicalWorkout]) -> Self {
        let typical = typical.iter().find(|workout| workout.is_long);
        let longest = targets.longest.filter(|longest| *longest > 0);
        Self {
            longest: longest.or(typical.and_then(|workout| workout.distance)),
            typical: typical.map(|workout| (workout.day_in(monday), workout)),
        }
    }

    /// Whether an own workout is the long one: nearly as far, a hard one that is no race as far, or
    /// half as far on its day.
    pub fn is_like(&self, own: &WorkoutDraft, is_race: bool) -> bool {
        let is_its_day = self.typical.is_some_and(|(day, _)| day == own.day);
        let percent = match own.kind {
            _ if is_its_day => 50,
            _ if own.is_hard && !is_race => 100,
            _ => 90,
        };
        let both = own.distance.zip(self.longest);
        let is_far = |(distance, longest)| {
            u64::from(distance) * 100 >= u64::from(longest) * percent && distance > 0
        };
        own.kind.is_on_foot() && both.is_some_and(is_far)
    }

    /// What an own workout counts with. A long one without its time or climbing gets what the
    /// typical one has as far.
    fn counted(&self, own: &Own<'_>) -> WorkoutDraft {
        let is_long = self.is_like(own.planned, own.is_race);
        let mut own = own.done.unwrap_or(own.planned).clone();
        let Some((_, typical)) = self.typical.filter(|_| is_long) else {
            return own;
        };
        if let (Some(distance), Some(before @ 1..)) = (own.distance, typical.distance) {
            let as_far =
                |usual, step, number: Number| Some(scaled(usual?, distance, before, step, number));
            let minutes = || as_far(typical.minutes, MINUTES_STEP, Number::WorkoutMinutes);
            own.minutes = own.minutes.or_else(minutes);
            let climb = || as_far(typical.climb, CLIMB_STEP, Number::WorkoutClimb);
            let climb = || climb().map(|climb| climb.min(steepest(distance)));
            own.climb = own.climb.or_else(climb);
        }
        own
    }
}

/// The most climbing of the long workout.
fn steepest(distance: u32) -> u32 {
    distance / (1000 / STEEPEST) / CLIMB_STEP * CLIMB_STEP
}

impl TypicalWorkout {
    pub(crate) fn day_in(&self, monday: Date) -> Date {
        let days = self.weekday.to_monday_zero_offset();
        monday.saturating_add(i32::from(days).days())
    }
}

impl<'a> Week<'a> {
    /// The new workouts in their usual size.
    fn placed(&self, today: Date) -> Vec<(&'a TypicalWorkout, WorkoutDraft)> {
        let week = self;
        let day_of = |workout: &TypicalWorkout| workout.day_in(week.monday);
        let is_marked = |day: Date, kind| {
            let mut dates = week.dates.iter().filter(|date| date.kind == kind);
            dates.any(|date| date.covers(day))
        };
        let has_place = |workout: &TypicalWorkout| {
            let day = day_of(workout);
            // What the user entered there takes the place of what is alike.
            let mut entered = week.own.iter().filter(|own| own.is_entered);
            let is_taken = entered.any(|own| {
                let other = own.planned;
                other.day == day && other.kind.is_like(workout.kind)
            });
            day > today
                && !is_taken
                && !is_marked(day, DateKind::Race)
                && !is_marked(day, DateKind::TimeOff)
        };
        let mut own = week.own.iter();
        let has_long = own.any(|own| week.long.is_like(own.planned, own.is_race));
        let placed = week
            .typical
            .iter()
            .filter(|w| has_place(w) && !(w.is_long && has_long));
        placed
            .map(|workout| (*workout, workout.on(day_of(workout))))
            .collect()
    }
}

/// Each new workout with the typical one it is from. Only days after `today` get any.
pub(crate) fn fill<'a>(week: &Week<'a>, today: Date) -> Vec<(&'a TypicalWorkout, WorkoutDraft)> {
    let mut filled = week.placed(today);
    let is_smaller = matches!(week.limit, Limit::Planned | Limit::Kept);
    let fits = is_smaller && week.fits(today);
    let limit = |typical: &TypicalWorkout| {
        let is_raised = typical.is_long && week.raise(|week| week.longest) > Some(0);
        let planned = week.planned_for(typical);
        planned.filter(|_| is_smaller && !(is_raised && week.limit == Limit::Planned))
    };
    let in_km = |typical: &TypicalWorkout| {
        let planned = week.planned_for(typical);
        let planned = planned.filter(|_| week.limit != Limit::None);
        planned.filter(|w| w.kind.is_on_foot() && w.minutes.is_none() && w.distance > Some(0))
    };
    let is_held = week.lacks_time(&filled) || filled.iter().any(|(w, _)| in_km(w).is_some());
    for (typical, workout) in &mut filled {
        if let Some(planned) = in_km(typical) {
            workout.minutes = None;
            workout.distance = workout.distance.filter(|d| *d > 0).or(planned.distance);
            workout.minutes = usual_minutes(workout);
        }
    }

    for (typical, long) in filled.iter_mut().filter(|(typical, _)| typical.is_long) {
        let is_longer = |longest| typical.distance.is_some_and(|usual| longest > usual);
        let longest = week.targets.longest.filter(|longest| *longest > 0);
        let limit = limit(typical).and_then(|planned| planned.distance);
        let longest = longest.map(|longest| limit.map_or(longest, |limit| longest.min(limit)));
        if let Some(longest) = longest.filter(|l| !(week.has_open_race && is_longer(*l))) {
            if let (Some(minutes), Some(distance @ 1..)) = (long.minutes, long.distance) {
                long.minutes = Some(scaled(
                    minutes,
                    longest,
                    distance,
                    MINUTES_STEP,
                    Number::WorkoutMinutes,
                ));
            }
            long.distance = Some(longest);
        }
    }

    let gone = |counted: &dyn Fn(&WorkoutDraft) -> Option<u32>| -> u32 {
        week.gone.iter().filter_map(counted).sum()
    };
    if let Some(target) = week.targets.minutes.filter(|_| !fits) {
        let missed = week.real.unwrap_or_default().missed;
        let takes = |typical: &TypicalWorkout, w: &WorkoutDraft| {
            let is_running = matches!(w.kind, Kind::Run | Kind::Hike);
            is_running && !w.is_hard && !typical.is_long
        };
        let counted = |w: &WorkoutDraft| week.time_of(w).filter(|_| w.kind.is_on_foot());
        let most = |_: &WorkoutDraft| None;
        fit(
            week,
            &mut filled,
            Goal {
                target: week.room(target),
                step: MINUTES_STEP,
                gone: missed + gone(&counted),
                raise: week.raise(|week| week.minutes),
            },
            takes,
            counted,
            most,
        )
        .into_iter()
        .for_each(|(workout, minutes)| {
            let usual = workout.minutes.filter(|_| is_held);
            workout.resize(usual.map_or(minutes, |usual| minutes.min(usual)));
        });
    }
    for (typical, workout) in &mut filled {
        let size = |workout: &WorkoutDraft| (usual_minutes(workout), workout.distance);
        let is_kept = fits && (week.limit == Limit::Kept || !typical.is_long);
        let stays = |planned: &&WorkoutDraft| is_kept || size(workout) > size(planned);
        if let Some(planned) = limit(typical).filter(stays) {
            (workout.minutes, workout.distance) = (planned.minutes, planned.distance);
        } else if let Some(planned) = in_km(typical) {
            workout.minutes = None;
            let usual = typical.distance.filter(|_| !typical.is_long);
            workout.distance = workout
                .distance
                .map(|km| usual.map_or(km, |usual| km.min(usual)));
            if week.limit == Limit::Usual {
                workout.distance = workout.distance.max(planned.distance);
            }
        } else if let Some(planned) = week.planned_for(typical)
            && week.limit == Limit::Usual
            && typical.is_long
            && size(workout) < size(planned)
        {
            (workout.minutes, workout.distance) = (planned.minutes, planned.distance);
        }
    }
    let same_climb = week
        .before
        .is_some_and(|before| before.climb == week.targets.climb);
    if fits && (same_climb || week.limit == Limit::Kept) {
        for (typical, workout) in &mut filled {
            let planned = week.planned_for(typical);
            workout.climb = planned.map_or(workout.climb, |planned| planned.climb);
        }
        return filled;
    }
    if let Some(target) = week.targets.climb {
        let takes = |_: &TypicalWorkout, w: &WorkoutDraft| !w.is_hard;
        let counted = |w: &WorkoutDraft| w.climb.filter(|_| w.kind.climbs());
        // Touring may be most of the target.
        let most = |w: &WorkoutDraft| w.distance.map(steepest);
        let goal = Goal {
            target,
            step: CLIMB_STEP,
            gone: gone(&counted),
            raise: week.raise(|week| week.climb),
        };
        fit(week, &mut filled, goal, takes, counted, most)
            .into_iter()
            .for_each(|(workout, climb)| workout.climb = Some(climb));
    }
    if week.limit == Limit::Usual {
        for (typical, workout) in &mut filled {
            if let Some(planned) = in_km(typical) {
                workout.climb = workout.climb.max(planned.climb);
            }
        }
    }
    for (_, long) in filled.iter_mut().filter(|(typical, _)| typical.is_long) {
        let most = long.distance.map(steepest);
        long.climb = long
            .climb
            .map(|climb| most.map_or(climb, |most| climb.min(most)));
    }
    filled
}

struct Goal {
    target: u32,
    step: u32,
    /// Of what is gone or missed. The others do not grow for it.
    gone: u32,
    /// How much more it is than before, None if there was none.
    raise: Option<u32>,
}

/// Spreads what the week lacks of its goal over the new workouts that take some, and returns them
/// with their new size. `most` is what the long one may get.
fn fit<'f>(
    week: &Week<'_>,
    filled: &'f mut [(&TypicalWorkout, WorkoutDraft)],
    Goal {
        target,
        step,
        gone,
        raise,
    }: Goal,
    takes: impl Fn(&TypicalWorkout, &WorkoutDraft) -> bool,
    counted: impl Fn(&WorkoutDraft) -> Option<u32>,
    most: impl Fn(&WorkoutDraft) -> Option<u32>,
) -> Vec<(&'f mut WorkoutDraft, u32)> {
    let fixed: u32 = week.staying().filter_map(|w| counted(&w)).sum();
    let (taking, others): (Vec<_>, Vec<_>) = filled
        .iter_mut()
        .partition(|(typical, w)| takes(typical, w) && counted(w).is_some_and(|usual| usual > 0));
    let others: u32 = others.iter().filter_map(|(_, w)| counted(w)).sum();
    let parts: Vec<_> = taking
        .iter()
        .map(|(typical, w)| Part {
            usual: counted(w).unwrap_or_default(),
            least: None,
            is_limited: !typical.is_long,
            most: most(w).filter(|_| typical.is_long),
        })
        .collect();
    let mut missing = target.saturating_sub(fixed + others);
    let planned: Vec<_> = taking
        .iter()
        .map(|(typical, _)| counted(week.planned_for(typical)?))
        .collect();
    let limits = planned.iter().copied().collect::<Option<Vec<u32>>>();
    let limits = limits.filter(|_| gone > 0).zip(raise);
    if gone > 0 {
        let usual: u32 = parts.iter().map(|part| part.usual).sum();
        let now = limits
            .as_ref()
            .map(|(now, raise)| now.iter().sum::<u32>() + raise);
        // What is gone leaves them their size, as far as the goal has room for it.
        let kept = missing.min(now.map_or(usual, |now| now.min(usual)));
        missing = missing.saturating_sub(gone).max(kept);
        missing = now.map_or(missing, |now| now.min(missing));
    }
    if week.real.is_some() {
        missing = missing / step * step;
    }
    let mut sizes = spread(missing, &parts, step);
    if let Some((now, 0)) = limits {
        for (size, now) in sizes.iter_mut().zip(now) {
            *size = now.min(*size);
        }
    }
    let workouts = taking.into_iter().map(|(_, workout)| workout);
    workouts.zip(sizes).collect()
}

/// `value * new / old`, rounded to `step`.
fn scaled(value: u32, new: u32, old: u32, step: u32, number: Number) -> u32 {
    let (step, old) = (u64::from(step), u64::from(old));
    let steps = (u64::from(value) * u64::from(new) + old * step / 2) / (old * step);
    u32::try_from(steps * step)
        .unwrap_or(u32::MAX)
        .min(number.max())
}

impl WorkoutDraft {
    /// Gives it another time, with which its distance changes.
    pub(crate) fn resize(&mut self, minutes: u32) {
        let minutes = minutes.min(Number::WorkoutMinutes.max());
        if let (Some(before), Some(distance)) = (self.minutes, self.distance)
            && before != minutes
        {
            self.distance = Some(scaled(
                distance,
                minutes,
                before,
                DISTANCE_STEP,
                Number::WorkoutDistance,
            ));
        }
        self.minutes = Some(minutes);
    }
}

impl DateDraft {
    pub(crate) fn covers(&self, day: Date) -> bool {
        (self.first_day..=self.last_day).contains(&day)
    }

    pub(crate) fn touches_week(&self, monday: Date) -> bool {
        self.first_day <= sunday_of(monday) && self.last_day >= monday
    }
}

#[cfg(test)]
mod tests {
    use hugin_store::{Store, activity, metric};
    use jiff::civil::{Weekday, date};

    use super::*;
    use crate::fixture::{
        add_build_week, add_date, add_typical_week, add_workout, build, date_of, done, edit,
        minutes, publish, store, typical, workout, workouts,
    };
    use uuid::Uuid;

    use crate::{Correction, TypicalWorkout, correct, save_date, save_week, week_actual};

    /// The week from here holds New Year.
    const MONDAY: Date = date(2026, 12, 28);
    const BEFORE: Date = date(2026, 12, 27);

    /// How far the hours and the climbing are off.
    fn off(store: &Store) -> (Option<i32>, Option<i32>) {
        let totals = week_actual(store, MONDAY, MONDAY).unwrap().totals.unwrap();
        (totals.minutes.off, totals.climb.off)
    }

    fn save(store: &Store, today: Date, draft: WeekDraft) {
        save_week(store, &edit(today), MONDAY, draft).unwrap();
    }

    /// 5 h 20 with 600 m and 18 km:
    /// - The long run grows from 15 to 18 km, so from 100 to 120 minutes.
    /// - With the hard hour that makes 180, so 140 are left for the easy 40 and 60: 56 and 84,
    ///   rounded to 55 and 85. Their distance grows along.
    /// - 100 m are in the hard hour, so 500 are left for the usual 50, 100 and 150. That is more
    ///   than one and a half times as much: 50 cannot grow to 75, for that is no step, 100 becomes
    ///   150, and the long run takes the other 300.
    #[test]
    fn a_week_is_fitted_to_its_targets() {
        let store = store();
        add_build_week(&store);
        let draft = WeekDraft {
            climb: Some(600),
            longest: Some(18_000),
            ..build(320)
        };
        save(&store, BEFORE, draft);
        let filled = workouts(&store, MONDAY).into_iter().map(|w| w.draft);
        let filled: Vec<_> = filled
            .map(|w| {
                let size = [w.minutes, w.distance, w.climb].map(Option::unwrap);
                (w.day.day(), w.kind, size)
            })
            .collect();
        let expected = [
            (29, Kind::Run, [55, 8300, 50]),
            (30, Kind::Run, [60, 10_000, 100]),
            (31, Kind::Strength, [30, 0, 0]),
            (1, Kind::Run, [85, 12_800, 150]),
            (2, Kind::Bike, [90, 40_000, 300]),
            (3, Kind::Run, [120, 18_000, 300]),
        ];
        assert_eq!(filled, expected);
        assert_eq!(off(&store), (None, None));
    }

    #[test]
    fn a_week_without_targets_is_the_typical_one() {
        let store = store();
        add_build_week(&store);
        let draft = WeekDraft {
            minutes: None,
            ..build(0)
        };
        save(&store, BEFORE, draft);
        let usual = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), usual);
        assert_eq!(off(&store), (None, None));
    }

    #[test]
    fn what_the_limits_leave_is_said() {
        let store = store();
        add_build_week(&store);
        let easy = |target| {
            save(&store, BEFORE, build(target));
            let all = minutes(&store, MONDAY);
            ((all[0].1, all[3].1), off(&store).0)
        };
        // 160 minutes are fixed.
        assert_eq!(easy(310), ((60, 90), None));
        assert_eq!(easy(390), ((60, 90), Some(-80)));
        assert_eq!(easy(210), ((20, 30), None));
        assert_eq!(easy(100), ((20, 30), Some(110)));
        // Of the minutes themselves only the rounding is left.
        assert_eq!(easy(262), ((40, 60), None));
    }

    #[test]
    fn the_climbing_has_limits_without_a_long_workout() {
        let store = store();
        let easy = |weekday, climb| typical(weekday, Kind::Hike, 60, 5000, climb);
        let workouts = vec![
            easy(Weekday::Tuesday, 300),
            easy(Weekday::Thursday, 0),
            easy(Weekday::Saturday, 500),
        ];
        add_typical_week(&store, "Build", workouts);
        let climbs = |target| {
            let draft = WeekDraft {
                climb: Some(target),
                minutes: None,
                ..build(0)
            };
            save(&store, BEFORE, draft);
            let all = workouts_climb(&store);
            (all, off(&store).1)
        };
        // 375 and 625: the first of two equal rests is rounded up.
        assert_eq!(climbs(1000), (vec![400, 0, 600], None));
        assert_eq!(climbs(2000), (vec![450, 0, 750], Some(-800)));
        assert_eq!(climbs(0), (vec![150, 0, 250], Some(400)));
    }

    fn workouts_climb(store: &Store) -> Vec<u32> {
        let workouts = workouts(store, MONDAY).into_iter();
        workouts.filter_map(|w| w.draft.climb).collect()
    }

    #[test]
    fn what_a_limit_adds_is_taken_from_the_others() {
        let store = store();
        let climbs = [50, 50, 50, 300];
        let days = [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Thursday,
            Weekday::Saturday,
        ];
        let workouts = days.iter().zip(climbs);
        let workouts = workouts.map(|(day, climb)| typical(*day, Kind::Run, 60, 8450, climb));
        add_typical_week(&store, "Build", workouts.collect());
        // Two thirds would be 33, 33, 33 and 200, but 50 m have no smaller step.
        let draft = WeekDraft {
            climb: Some(300),
            ..build(240)
        };
        save(&store, BEFORE, draft);
        assert_eq!(workouts_climb(&store), [50, 50, 50, 150]);
        assert_eq!(off(&store), (None, None));
        // What keeps its time keeps its distance.
        let first = &crate::fixture::workouts(&store, MONDAY)[0].draft;
        assert_eq!(first.distance, Some(8450));
    }

    #[test]
    fn rounding_keeps_the_sum() {
        let store = store();
        let days = [Weekday::Tuesday, Weekday::Thursday, Weekday::Saturday];
        let workouts = days.map(|day| typical(day, Kind::Run, 45, 7000, 0));
        // A third of 140 is 46.7. A limit is never rounded away: 25 to 65 of 45 minutes.
        add_typical_week(&store, "Build", workouts.to_vec());
        for (target, expected) in [
            (140, [50, 45, 45]),
            (145, [50, 50, 45]),
            (67, [25, 25, 25]),
            (203, [65, 65, 65]),
        ] {
            save(&store, BEFORE, build(target));
            let all: Vec<_> = minutes(&store, MONDAY).iter().map(|m| m.1).collect();
            assert_eq!(all, expected, "{target}");
        }
    }

    #[test]
    fn races_and_time_off_leave_their_mark() {
        let store = store();
        add_build_week(&store);
        let saturday = date(2027, 1, 2);
        add_date(
            &store,
            "Away",
            DateKind::TimeOff,
            BEFORE,
            date(2026, 12, 31),
        );
        add_date(&store, "Hill Ride", DateKind::Race, saturday, saturday);
        let race = DateDraft {
            minutes: Some(50),
            ..date_of(DateKind::Race, date(2027, 1, 3))
        };
        save_date(&store, &edit(BEFORE), "race", race).unwrap();
        save(&store, BEFORE, build(180));
        // Nothing until Thursday, no bike on Saturday, no long run beside the race. The one of
        // Saturday has no time, so Friday's stays as usual.
        assert_eq!(minutes(&store, MONDAY), [(5, 60), (6, 0), (7, 50)]);
    }

    #[test]
    fn a_race_without_a_time_makes_no_run_longer() {
        let sunday = date(2027, 1, 3);
        let on_foot = |store: &Store| {
            let all = minutes(store, MONDAY).into_iter();
            all.filter(|(day, _)| [2, 3, 5].contains(day))
                .collect::<Vec<_>>()
        };
        let usual = [(2, 40), (3, 60), (5, 60)];
        let longer = [(2, 50), (3, 60), (5, 80)];
        let run = Kind::Run;
        for (sport, goal, longest, distance, minutes, expected) in [
            // The usual goal, a higher and a lower one, and one for the longest day.
            (run, 260, None, None, None, usual),
            (run, 260, None, Some(10_000), None, usual),
            (run, 400, None, None, None, usual),
            (run, 130, None, None, None, [(2, 30), (3, 60), (5, 40)]),
            (run, 400, Some(20_000), None, None, usual),
            // With its time the others take what is left.
            (run, 260, None, Some(10_000), Some(70), longer),
            // One that is not on foot adds nothing to the hours anyway.
            (Kind::Bike, 190, None, None, None, longer),
        ] {
            let store = store();
            add_build_week(&store);
            let race = DateDraft {
                sport: Some(sport),
                distance,
                minutes,
                ..date_of(DateKind::Race, sunday)
            };
            save_date(&store, &edit(BEFORE), "race", race).unwrap();
            let draft = WeekDraft {
                longest,
                ..build(goal)
            };
            save(&store, BEFORE, draft);
            assert_eq!(on_foot(&store), expected, "{sport:?} {goal} {minutes:?}");
            let now = crate::Moment {
                now: BEFORE.at(8, 0, 0, 0),
                read: None,
                morning: crate::Condition::default(),
                last: crate::Condition::default(),
            };
            let week = crate::training(&store, MONDAY, now).unwrap().unwrap().week;
            let is_held = sport == run && minutes.is_none() && goal >= 260;
            assert_eq!(week.is_held_by_race, is_held, "{goal} {minutes:?}");
        }
        // On Monday it holds the week until it is done, then with its 30 min, skipped or missed.
        for (what, friday) in [("open", 60), ("done", 70), ("skipped", 90), ("missed", 90)] {
            let store = store();
            add_build_week(&store);
            let race = date_of(DateKind::Race, MONDAY);
            save_date(&store, &edit(BEFORE), "race", race).unwrap();
            let wednesday = date(2026, 12, 30);
            match what {
                "done" => publish(&store, &done(1, MONDAY, "running", 30, 5000)),
                "skipped" => {
                    let skip = crate::Change::SkipWorkout("race".to_owned());
                    let last = crate::Condition::default();
                    crate::make_change(&store, &edit(MONDAY), last, skip, "it").unwrap();
                }
                "missed" => {
                    let days = BEFORE..wednesday;
                    metric::set_complete(store.conn(), activity::COMPLETE, days).unwrap();
                }
                _ => {}
            }
            save(&store, wednesday, build(300));
            assert!(minutes(&store, MONDAY).contains(&(5, friday)), "{what}");
        }
        // The long run beside it does not grow with the longest day either.
        let store = store();
        add_build_week(&store);
        let race = date_of(DateKind::Race, date(2027, 1, 2));
        save_date(&store, &edit(BEFORE), "race", race).unwrap();
        let draft = WeekDraft {
            longest: Some(20_000),
            ..build(400)
        };
        save(&store, BEFORE, draft);
        assert_eq!(minutes(&store, MONDAY).last(), Some(&(7, 100)));
    }

    #[test]
    fn only_days_after_today_are_filled() {
        let store = store();
        add_build_week(&store);
        save(&store, BEFORE, build(260));
        let usual = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), usual);
        // On Tuesday its 40 minutes stay, and Friday takes all that is missing.
        save(&store, date(2026, 12, 29), build(280));
        let fitted = [(2, 40), (3, 60), (4, 30), (5, 80), (6, 90), (7, 100)];
        assert_eq!(minutes(&store, MONDAY), fitted);
        // Sunday is over.
        save(&store, date(2027, 1, 3), build(200));
        assert_eq!(minutes(&store, MONDAY), fitted);
    }

    #[test]
    fn a_kept_long_day_takes_the_place_of_the_long_workout() {
        let is_filled = |day, kind, distance| {
            let store = store();
            add_build_week(&store);
            save(&store, BEFORE, WeekDraft::default());
            let own = WorkoutDraft {
                distance: Some(distance),
                ..workout(day, kind)
            };
            add_workout(&store, own);
            let draft = WeekDraft {
                longest: Some(26_000),
                ..build(335)
            };
            save_week(&store, &edit(BEFORE), MONDAY, draft).unwrap();
            let all = workouts(&store, MONDAY);
            let easy = [all[0].draft.minutes, all[3].draft.minutes];
            // It counts with 175 minutes, the usual ones of 26 km, or as itself.
            if kind != Kind::Bike && distance == 26_000 {
                assert_eq!(easy, [Some(40), Some(60)]);
            }
            all.iter().any(|w| w.draft.minutes == Some(175))
        };
        let [saturday, sunday] = [date(2027, 1, 2), date(2027, 1, 3)];
        assert!(!is_filled(saturday, Kind::Run, 26_000));
        assert!(!is_filled(saturday, Kind::Hike, 23_400));
        assert!(is_filled(saturday, Kind::Run, 23_300));
        assert!(!is_filled(sunday, Kind::Run, 13_000));
        // Too short to be it, but nothing else on foot is filled beside it.
        assert!(!is_filled(sunday, Kind::Run, 12_900));
        assert!(is_filled(sunday, Kind::Bike, 60_000));
    }

    #[test]
    fn a_hard_run_takes_the_place_of_the_long_one_only_if_it_is_as_far() {
        let is_filled = |kind, is_hard, distance| {
            let store = store();
            add_build_week(&store);
            save(&store, BEFORE, WeekDraft::default());
            let own = WorkoutDraft {
                is_hard,
                distance: Some(distance),
                minutes: Some(57),
                ..workout(date(2027, 1, 2), kind)
            };
            add_workout(&store, own);
            let draft = WeekDraft {
                longest: Some(11_000),
                ..build(300)
            };
            save_week(&store, &edit(BEFORE), MONDAY, draft).unwrap();
            let mut all = workouts(&store, MONDAY).into_iter();
            all.any(|w| w.draft.distance == Some(11_000) && w.draft.minutes != Some(57))
        };
        assert!(is_filled(Kind::Run, true, 10_900));
        assert!(!is_filled(Kind::Run, true, 11_000));
        assert!(!is_filled(Kind::Run, false, 10_000));
    }

    #[test]
    fn a_linked_long_run_stays_the_long_one_and_counts_as_it_was_done() {
        let store = store();
        add_build_week(&store);
        save(&store, BEFORE, WeekDraft::default());
        let own = WorkoutDraft {
            minutes: Some(175),
            distance: Some(26_000),
            climb: Some(0),
            ..workout(date(2027, 1, 2), Kind::Run)
        };
        let id = add_workout(&store, own);
        publish(&store, &done(1, MONDAY, "running", 75, 12_000));
        correct(&store, Uuid::now_v7(), 1, &id, Correction::Link(1)).unwrap();
        let draft = WeekDraft {
            longest: Some(26_000),
            ..build(235)
        };
        save_week(&store, &edit(BEFORE), MONDAY, draft).unwrap();
        // 60 hard minutes and 75 done leave 100.
        let filled = [(2, 40), (3, 60), (4, 30), (5, 60), (6, 90), (6, 175)];
        assert_eq!(minutes(&store, MONDAY), filled);
    }

    #[test]
    fn climbing_the_user_entered_counts_as_it_is() {
        let store = store();
        let long = TypicalWorkout {
            is_long: true,
            ..typical(Weekday::Sunday, Kind::Run, 150, 20_000, 1500)
        };
        let easy = |day| typical(day, Kind::Run, 60, 9000, 300);
        let all = vec![easy(Weekday::Tuesday), easy(Weekday::Thursday), long];
        add_typical_week(&store, "Build", all);
        save(&store, BEFORE, WeekDraft::default());
        let hike = WorkoutDraft {
            distance: Some(20_000),
            climb: Some(2500),
            ..workout(date(2027, 1, 2), Kind::Hike)
        };
        add_workout(&store, hike);
        let draft = WeekDraft {
            climb: Some(3100),
            longest: Some(20_000),
            ..build(400)
        };
        save_week(&store, &edit(BEFORE), MONDAY, draft).unwrap();
        assert_eq!(workouts_climb(&store), [300, 300, 2500]);
    }

    #[test]
    fn a_filled_run_never_takes_the_place_of_the_long_one() {
        let store = store();
        add_build_week(&store);
        let draft = |minutes| WeekDraft {
            longest: Some(11_000),
            ..build(minutes)
        };
        save(&store, BEFORE, draft(230));
        // On Wednesday, after its hard 10 km.
        save(&store, date(2026, 12, 30), draft(235));
        let long = &workouts(&store, MONDAY)[5].draft;
        assert_eq!(long.distance, Some(11_000));
    }

    #[test]
    fn the_long_workout_climbs_100_m_per_km_at_most() {
        let store = store();
        let long = TypicalWorkout {
            is_long: true,
            ..typical(Weekday::Sunday, Kind::Run, 100, 15_000, 150)
        };
        let easy = typical(Weekday::Tuesday, Kind::Run, 60, 9000, 100);
        add_typical_week(&store, "Build", vec![easy, long]);
        let climbs = |climb| {
            let draft = WeekDraft {
                climb: Some(climb),
                longest: Some(16_000),
                ..build(160)
            };
            save(&store, BEFORE, draft);
            (workouts_climb(&store), off(&store).1)
        };
        assert_eq!(climbs(1700), (vec![150, 1550], None));
        assert_eq!(climbs(3850), (vec![150, 1600], Some(-2100)));
    }

    /// The long run has 1,500 m on 20 km, so 1,200 m on 12 km, and the easy ones 150 m each, which
    /// may become 200 m.
    #[test]
    fn what_the_long_workout_cannot_climb_goes_to_the_others() {
        let store = store();
        let long = TypicalWorkout {
            is_long: true,
            ..typical(Weekday::Sunday, Kind::Run, 150, 20_000, 1500)
        };
        let easy = |day| typical(day, Kind::Run, 60, 9000, 150);
        let all = vec![easy(Weekday::Tuesday), easy(Weekday::Thursday), long];
        add_typical_week(&store, "Build", all);
        let climbs = |climb| {
            let draft = WeekDraft {
                climb,
                longest: Some(12_000),
                ..build(210)
            };
            save(&store, BEFORE, draft);
            (workouts_climb(&store), off(&store).1)
        };
        assert_eq!(climbs(Some(1500)), (vec![150, 150, 1200], None));
        assert_eq!(climbs(Some(1650)), (vec![200, 200, 1200], Some(-50)));
        assert_eq!(climbs(Some(1800)), (vec![200, 200, 1200], Some(-200)));
        assert_eq!(climbs(None), (vec![150, 150, 1200], None));
    }

    #[test]
    fn a_long_workout_without_a_distance_keeps_its_time() {
        let store = store();
        let long = TypicalWorkout {
            is_long: true,
            distance: None,
            ..typical(Weekday::Sunday, Kind::Hike, 120, 0, 0)
        };
        add_typical_week(&store, "Build", vec![long]);
        let draft = WeekDraft {
            longest: Some(20_000),
            ..build(100)
        };
        save(&store, BEFORE, draft);
        let long = &workouts(&store, MONDAY)[0].draft;
        assert_eq!((long.minutes, long.distance), (Some(120), Some(20_000)));
    }
}
