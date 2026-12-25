//! An activity against the plan and the last weeks, and the list of all.

use hugin_garmin as garmin;
use hugin_health as health;
use hugin_store::Store;
use hugin_training as training;
use jiff::ToSpan;
use jiff::civil::{Date, Time};

use crate::health_day::{HealthMorningAfter, RUN_UP};
use crate::health_history::{HealthMoment, history, known};
use crate::health_value::HealthEffort;
use crate::health_week::HealthDayLoad;
use crate::plan::PlanWorkoutKind;
use crate::plan_actual::{PlanActivity, PlanEasyShare, PlanMeasure};
use crate::{BridgeError, Hugin};

#[derive(uniffi::Record)]
pub struct HealthDone {
    pub activity: PlanActivity,
    /// On the clock where it was recorded.
    pub started: Option<Time>,
    pub kcal: Option<u32>,
    /// Garmin's training load.
    pub load: Option<f64>,
    pub plan: HealthInPlan,
    /// None without any heart rate.
    pub zones: Option<PlanEasyShare>,
    pub average_heart_rate: Option<i64>,
    pub highest_heart_rate: Option<i64>,
}

/// The workout an activity completed. "Done, as planned", unless it was shorter or faster.
#[derive(uniffi::Record)]
pub struct HealthPlanned {
    pub id: String,
    /// Another one than of the activity if it was linked by hand.
    pub day: Date,
    pub kind: PlanWorkoutKind,
    pub is_hard: bool,
    /// Whether it is called a long one.
    pub is_long: bool,
    /// The name of the race it was.
    pub race: Option<String>,
    pub is_shorter: bool,
    pub is_faster: bool,
}

/// Whether it counted in the plan.
#[derive(uniffi::Enum)]
pub enum HealthInPlan {
    Planned {
        workout: HealthPlanned,
    },
    /// "Not planned", and whether it counts for the goals of the week.
    Extra {
        counts: bool,
    },
    /// Its week has no plan.
    NoPlan,
}

#[derive(uniffi::Record)]
pub struct HealthActivityPage {
    pub done: HealthDone,
    /// What was measured beside what was planned.
    pub measures: Vec<PlanMeasure>,
    /// None if Garmin gave it no load.
    pub loads: Option<HealthLoads>,
    /// None for today and while the next night is not here.
    pub after: Option<HealthMorningAfter>,
}

#[derive(uniffi::Record)]
pub struct HealthLoads {
    /// Every day of its week and the three before. The last one is the activity alone.
    pub days: Vec<HealthDayLoad>,
    /// "more only on long runs": how hard those with more load were. Empty if it has the most, None
    /// if every kind of training there was in these weeks had some.
    pub more: Option<Vec<HealthEffort>>,
}

/// "412 since 2021".
#[derive(uniffi::Record)]
pub struct HealthActivities {
    pub count: u32,
    /// The day of the oldest one. None without any.
    pub since: Option<Date>,
    /// The newest first.
    pub months: Vec<HealthActivityMonth>,
}

#[derive(uniffi::Record)]
pub struct HealthActivityMonth {
    /// Its first day.
    pub month: Date,
    /// Of all its activities.
    pub minutes: u32,
    /// The newest first.
    pub activities: Vec<HealthActivityRow>,
}

#[derive(uniffi::Record)]
pub struct HealthActivityRow {
    pub activity: PlanActivity,
    pub plan: HealthInPlan,
}

#[uniffi::export]
impl Hugin {
    /// None once Garmin has deleted it.
    pub fn health_activity(
        &self,
        id: i64,
        moment: HealthMoment,
    ) -> Result<Option<HealthActivityPage>, BridgeError> {
        let store = self.adapted(moment.today)?;
        let past = training::Past::load(&store, moment.today)?;
        let Some(found) = past.activity(id) else {
            return Ok(None);
        };
        let day = found.activity.day;
        let known = known(&store, moment)?;
        let to = day.saturating_add(1.day()).min(moment.today);
        let from = day.saturating_sub(RUN_UP.days());
        let history = history(&store, &past, known, from, to)?;
        let loads = past.loads_around(&found.activity);
        Ok(Some(HealthActivityPage {
            measures: past.measures(&found).into_iter().map(Into::into).collect(),
            done: done(&store, found)?,
            loads: loads.map(|loads| HealthLoads {
                days: loads.days.into_iter().map(Into::into).collect(),
                more: loads
                    .more
                    .map(|more| more.into_iter().map(Into::into).collect()),
            }),
            after: health::story(&history, day).after.map(Into::into),
        }))
    }

    pub fn health_activities(&self, today: Date) -> Result<HealthActivities, BridgeError> {
        let store = self.adapted(today)?;
        let past = training::Past::load(&store, today)?;
        let months = past.months().into_iter();
        Ok(HealthActivities {
            count: past.latest().map_or(0, |(count, _)| count),
            since: past.first_day(),
            months: months
                .map(|month| HealthActivityMonth {
                    month: month.first,
                    minutes: month.minutes,
                    activities: month
                        .activities
                        .into_iter()
                        .map(|done| HealthActivityRow {
                            activity: done.activity.into(),
                            plan: done.plan.into(),
                        })
                        .collect(),
                })
                .collect(),
        })
    }
}

/// What was done on `day`, in its order.
pub(crate) fn done_on(
    store: &Store,
    past: &training::Past,
    day: Date,
) -> Result<Vec<HealthDone>, BridgeError> {
    let of_day = past.on(day).into_iter();
    of_day.map(|found| done(store, found)).collect()
}

fn done(store: &Store, done: training::DoneActivity) -> Result<HealthDone, BridgeError> {
    let beats = garmin::beats(store, done.activity.id)?;
    Ok(HealthDone {
        started: done.started,
        kcal: done.activity.kcal(),
        load: done.activity.load,
        activity: done.activity.into(),
        plan: done.plan.into(),
        zones: done.zones.map(Into::into),
        average_heart_rate: beats.average,
        highest_heart_rate: beats.highest,
    })
}

same_variants!(training::Effort => HealthEffort: Rest Easy Hard Long);

impl From<training::InPlan> for HealthInPlan {
    fn from(plan: training::InPlan) -> Self {
        match plan {
            training::InPlan::Planned {
                workout,
                is_shorter,
                is_faster,
            } => Self::Planned {
                workout: HealthPlanned {
                    is_long: workout.is_long(),
                    kind: workout.draft.kind.into(),
                    is_hard: workout.draft.is_hard,
                    id: workout.id,
                    day: workout.draft.day,
                    race: workout.race,
                    is_shorter,
                    is_faster,
                },
            },
            training::InPlan::Extra { counts } => Self::Extra { counts },
            training::InPlan::NoPlan => Self::NoPlan,
        }
    }
}
