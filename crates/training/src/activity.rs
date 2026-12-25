//! What was done, as `garmin` publishes it, and the climbing entered by hand for a treadmill.

use std::collections::HashMap;

use hugin_store::{Store, activity};
use jiff::civil::Date;
use rusqlite::Connection;
use uuid::Uuid;

use crate::plan::{Kind, Workout, WorkoutDraft};
use crate::{Number, TrainingError};

/// Climbing entered by hand. An incline is kept as it is, so the metres follow a corrected distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Climb {
    Metres(u32),
    /// In percent.
    Incline(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub id: i64,
    pub day: Date,
    /// As Garmin names it, such as `trail_running`.
    pub sport: Option<String>,
    /// The planned type it is the same as. Never a race or a rest.
    pub kind: Kind,
    /// On foot, touring and on the bike the time moving, else or if Garmin does not say, all of it.
    pub(crate) seconds: Option<f64>,
    pub(crate) metres: Option<f64>,
    /// What Garmin measured.
    measured_climb: Option<f64>,
    /// The climbing entered by hand, which counts instead.
    pub entered: Option<Climb>,
    /// With the share the body burns at rest.
    pub(crate) kcal: Option<f64>,
    /// Garmin's training load.
    pub load: Option<f64>,
    /// The seconds in each heart rate zone. None without any heart rate.
    pub(crate) zones: Option<[f64; 5]>,
}

impl Activity {
    /// The workout as it was done with this: as long, far and high, where that is known.
    pub(crate) fn size_of(&self, workout: &Workout) -> WorkoutDraft {
        let draft = &workout.draft;
        WorkoutDraft {
            kind: self.kind,
            minutes: self.minutes().or(draft.minutes),
            distance: self.distance().or(draft.distance),
            climb: self.climb().or(draft.climb),
            ..draft.clone()
        }
    }

    fn new(a: activity::Activity, entered: Option<Climb>) -> Self {
        let has_zones = a.zones.iter().any(|zone| zone.is_some_and(|s| s > 0.0));
        let kind = kind_of(a.kind.as_deref().unwrap_or_default());
        // Strength has pauses, and a mat does not move.
        let moves = kind.is_on_foot() || matches!(kind, Kind::Touring | Kind::Bike);
        let moving = a.moving_seconds.filter(|s| moves && *s > 0.0);
        Self {
            id: a.id,
            day: a.day,
            kind,
            sport: a.kind,
            seconds: moving.or(a.seconds),
            metres: a.metres.filter(|m| *m > 0.0),
            measured_climb: a.climb,
            entered,
            kcal: a.kcal.filter(|kcal| *kcal > 0.0),
            load: a.load,
            zones: has_zones.then(|| a.zones.map(|zone| zone.unwrap_or(0.0))),
        }
    }

    /// Whether it is training also when it was not planned, unlike a walk or yoga.
    pub(crate) fn is_always_training(&self) -> bool {
        let is_walk = has_any(self.sport.as_deref().unwrap_or_default(), &["walk"]);
        self.kind != Kind::Other && !is_walk
    }

    /// Whole minutes.
    pub fn minutes(&self) -> Option<u32> {
        self.seconds.map(whole_minutes)
    }

    /// In metres. None for one without a distance.
    pub fn distance(&self) -> Option<u32> {
        self.metres.map(|metres| metres.round() as u32)
    }

    /// With the share the body burns at rest.
    pub fn kcal(&self) -> Option<u32> {
        self.kcal.map(|kcal| kcal.round() as u32)
    }

    /// In metres, as entered or else as measured. Indoors a 0 means that nothing was measured.
    pub fn climb(&self) -> Option<u32> {
        match self.entered {
            Some(Climb::Metres(climb)) => Some(climb),
            Some(Climb::Incline(percent)) => self.metres.map(|m| climb_of_incline(m, percent)),
            None if self.takes_climb() => None,
            None => self.measured_climb.map(|climb| climb.round() as u32),
        }
    }

    /// Whether climbing can be entered or changed: indoors on foot, where none was measured.
    pub fn takes_climb(&self) -> bool {
        let sport = self.sport.as_deref().unwrap_or_default();
        let is_indoors = has_any(sport, &["treadmill", "indoor", "virtual"]);
        let is_flat = self.measured_climb.is_none_or(|climb| climb == 0.0);
        self.entered.is_some() || (self.kind.is_on_foot() && is_indoors && is_flat)
    }
}

pub(crate) fn whole_minutes(seconds: f64) -> u32 {
    seconds.round() as u32 / 60
}

/// The metres of climbing on a treadmill, whose distance is taken for the way ahead.
pub fn climb_of_incline(metres: f64, percent: f64) -> u32 {
    (metres * percent / 100.0).round() as u32
}

/// Garmin has many types of each, such as `trail_running` and `virtual_ride`. A walk is a hike.
fn kind_of(sport: &str) -> Kind {
    let is = |parts: &[&str]| has_any(sport, parts);
    if is(&["motor"]) {
        Kind::Other
    } else if is(&["run"]) {
        Kind::Run
    } else if is(&["hik", "walk", "ruck", "mountaineering", "snow_shoe"]) {
        Kind::Hike
    } else if is(&["backcountry"]) {
        Kind::Touring
    } else if is(&["cycl", "bik", "ride", "bmx"]) {
        Kind::Bike
    } else if is(&["strength"]) {
        Kind::Strength
    } else {
        Kind::Other
    }
}

fn has_any(sport: &str, parts: &[&str]) -> bool {
    parts.iter().any(|part| sport.contains(part))
}

/// All of them in the order they were started.
pub(crate) fn activities(conn: &Connection) -> rusqlite::Result<Vec<Activity>> {
    let entered = conn
        .prepare("SELECT activity, metres, incline FROM activity_climb WHERE deleted_at IS NULL")?
        .query_map((), |row| {
            let metres: Option<u32> = row.get(1)?;
            let incline: Option<f64> = row.get(2)?;
            let climb = metres.map(Climb::Metres).or(incline.map(Climb::Incline));
            Ok((row.get(0)?, climb))
        })?
        .collect::<rusqlite::Result<HashMap<i64, Option<Climb>>>>()?;
    let all = activity::all(conn)?.into_iter();
    Ok(all
        .map(|a| {
            let entered = entered.get(&a.id).copied().flatten();
            Activity::new(a, entered)
        })
        .collect())
}

/// None once Garmin has deleted it.
pub fn activity(store: &Store, id: i64) -> Result<Option<Activity>, TrainingError> {
    let mut all = activities(store.conn())?.into_iter();
    Ok(all.find(|activity| activity.id == id))
}

/// In percent. The steepest treadmills reach 40.
const MOST_INCLINE: u32 = 50;

/// Enters the climbing of an activity, or removes what was entered. An incline needs a distance.
pub fn set_climb(
    store: &Store,
    new_id: Uuid,
    now: i64,
    activity: i64,
    climb: Option<Climb>,
) -> Result<(), TrainingError> {
    let Some(climb) = climb else {
        store.conn().execute(
            "UPDATE activity_climb SET updated_at = ?1, deleted_at = ?1
             WHERE activity = ?2 AND deleted_at IS NULL",
            (now, activity),
        )?;
        return Ok(());
    };
    let metres = self::activity(store, activity)?
        .ok_or(TrainingError::Deleted)?
        .metres;
    let not = |number| TrainingError::NotNumber { number };
    let (typed, incline) = match climb {
        Climb::Metres(climb) => (Some(climb), None),
        Climb::Incline(percent) if percent > f64::from(MOST_INCLINE) => {
            return Err(TrainingError::InclineOutOfRange { high: MOST_INCLINE });
        }
        Climb::Incline(percent) if percent >= 0.0 => (None, Some(percent)),
        Climb::Incline(_) => return Err(not(Number::WorkoutClimb)),
    };
    let climbed = match (typed, incline) {
        (None, Some(percent)) => {
            climb_of_incline(metres.ok_or(not(Number::WorkoutDistance))?, percent)
        }
        (climb, _) => climb.unwrap_or_default(),
    };
    Number::WorkoutClimb.check(Some(climbed))?;
    store.conn().execute(
        "INSERT INTO activity_climb (id, activity, metres, incline, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (activity) DO UPDATE SET metres = excluded.metres,
             incline = excluded.incline, updated_at = excluded.updated_at, deleted_at = NULL",
        (new_id.to_string(), activity, typed, incline, now),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{done, publish, store};

    const DAY: Date = date(2026, 12, 28);

    #[test]
    fn a_garmin_type_is_one_of_the_plan() {
        for (sport, kind) in [
            ("trail_running", Kind::Run),
            ("treadmill_running", Kind::Run),
            ("virtual_run", Kind::Run),
            ("hiking", Kind::Hike),
            ("casual_walking", Kind::Hike),
            ("backcountry_skiing_snowboarding_ws", Kind::Touring),
            ("resort_skiing_snowboarding_ws", Kind::Other),
            ("mountain_biking", Kind::Bike),
            ("indoor_cycling", Kind::Bike),
            ("virtual_ride", Kind::Bike),
            ("motorcycling", Kind::Other),
            ("strength_training", Kind::Strength),
            ("yoga", Kind::Other),
            ("", Kind::Other),
        ] {
            assert_eq!(kind_of(sport), kind, "{sport}");
        }
    }

    #[test]
    fn climbing_is_entered_only_where_none_was_measured() {
        let store = store();
        let takes = |sport: &str, climb| {
            let mut run = done(1, DAY, sport, 60, 8000);
            run.climb = climb;
            publish(&store, &run);
            activity(&store, 1).unwrap().unwrap().takes_climb()
        };
        assert!(takes("treadmill_running", None));
        assert!(takes("indoor_walking", Some(0.0)));
        assert!(!takes("treadmill_running", Some(120.0)));
        assert!(!takes("trail_running", None));
        assert!(!takes("indoor_cycling", None));
    }

    #[test]
    fn an_incline_gives_metres_and_outlives_a_sync() {
        let store = store();
        let sync = |metres| publish(&store, &done(1, DAY, "treadmill_running", 60, metres));
        let set = |climb| set_climb(&store, Uuid::now_v7(), 1, 1, climb);
        let climb = || activity(&store, 1).unwrap().unwrap().climb();
        sync(8450);
        assert_eq!(climb(), None);
        // 4.5 % of 8450 m are 380.25 m.
        set(Some(Climb::Incline(4.5))).unwrap();
        assert_eq!(climb(), Some(380));
        sync(10_000);
        assert_eq!(climb(), Some(450));
        set(Some(Climb::Metres(500))).unwrap();
        sync(9000);
        assert_eq!(climb(), Some(500));

        // Deleted in Garmin and there again.
        hugin_store::activity::withdraw(store.conn(), 1).unwrap();
        assert_eq!(activity(&store, 1).unwrap(), None);
        sync(9000);
        assert_eq!(climb(), Some(500));
        set(None).unwrap();
        assert_eq!(climb(), None);
    }

    #[test]
    fn an_incline_that_cannot_be_is_refused() {
        let store = store();
        let set = |climb| set_climb(&store, Uuid::now_v7(), 1, 1, Some(climb));
        assert!(matches!(set(Climb::Metres(5)), Err(TrainingError::Deleted)));
        publish(&store, &done(1, DAY, "treadmill_running", 60, 0));
        let number = |result: Result<_, _>| match result {
            Err(TrainingError::NotNumber { number } | TrainingError::OutOfRange { number, .. }) => {
                number
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(number(set(Climb::Incline(5.0))), Number::WorkoutDistance);
        assert_eq!(number(set(Climb::Incline(-1.0))), Number::WorkoutClimb);
        let steep = set(Climb::Incline(50.5));
        assert!(matches!(
            steep,
            Err(TrainingError::InclineOutOfRange { high: 50 })
        ));
        assert_eq!(number(set(Climb::Incline(f64::NAN))), Number::WorkoutClimb);
        assert_eq!(number(set(Climb::Metres(50_001))), Number::WorkoutClimb);
    }
}
