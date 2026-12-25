//! What to offer at a moment: ready questions, and the line that reminds of the review.

use hugin_store::{Store, day, setting};
use jiff::ToSpan;
use jiff::civil::{Date, DateTime, Weekday};

use crate::CoachError;
use crate::facts::{Growth, Kind, Pain};

/// The hour of Sunday from which the week can be reviewed.
const REVIEW_FROM: i8 = 18;

/// How many days before a race it is asked about.
const RACE_NEAR: i32 = 28;

const MOST_READY: usize = 4;

/// The Monday of the last week that was reviewed, or whose line was dismissed.
const SETTLED: &str = "coach_review_settled";

/// What a ready question is about. The app has its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    ReviewWeek,
    /// Today's check-in names noticeable pain.
    Pain,
    /// This and the next three: the first value out of its normal range in this morning's signal,
    /// amber or red.
    BadNight,
    LowHrv,
    HighHeartRate,
    LowBattery,
    HardTomorrow,
    TooMuch,
    LessTime,
    NextRace,
    /// There is no plan.
    Start,
    /// How the training is going.
    Progress,
}

/// The first value out of its normal range in the signal of a morning, in the order below. A green
/// one has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// Short, or with a low score.
    Night,
    Hrv,
    HeartRate,
    BodyBattery,
}

impl Flag {
    fn question(self) -> Ready {
        match self {
            Self::Night => Ready::BadNight,
            Self::Hrv => Ready::LowHrv,
            Self::HeartRate => Ready::HighHeartRate,
            Self::BodyBattery => Ready::LowBattery,
        }
    }
}

/// The question about a morning whose signal is amber or red.
pub fn morning_question(flag: Option<Flag>, pain: Option<Pain>) -> Option<Ready> {
    let flag = flag?;
    let hurts = pain == Some(Pain::Noticeable);
    Some(if hurts { Ready::Pain } else { flag.question() })
}

/// What the ready questions depend on.
#[derive(Debug, Clone)]
pub struct Moment {
    pub now: DateTime,
    pub has_plan: bool,
    /// Whether Garmin has any activity.
    pub has_activities: bool,
    /// Of this morning.
    pub flag: Option<Flag>,
    pub pain: Option<Pain>,
    pub growth: Option<Growth>,
    /// The workouts of tomorrow that are not done, each with whether it is hard.
    pub tomorrow: Vec<(Kind, bool)>,
    /// The first day of the next one.
    pub race: Option<Date>,
}

/// The ready questions that fit, the most fitting first.
pub fn ready(moment: &Moment) -> Vec<Ready> {
    let today = day::of(moment.now);
    let has_week = moment.has_plan || moment.has_activities;
    let is_review = has_week && review_week(moment.now).is_some();
    let is_hard = |(kind, is_hard): &(Kind, bool)| *is_hard || *kind == Kind::Race;
    let is_race_near = moment
        .race
        .is_some_and(|race| (0..=RACE_NEAR).contains(&(race - today).get_days()));
    // On Sunday evening the running week leaves nothing to fit.
    let is_week_open = today.weekday() != Weekday::Sunday;
    let all = [
        (moment.pain == Some(Pain::Noticeable)).then_some(Ready::Pain),
        is_review.then_some(Ready::ReviewWeek),
        moment.flag.map(Flag::question),
        (moment.tomorrow.iter().any(is_hard)).then_some(Ready::HardTomorrow),
        (moment.growth == Some(Growth::TooFast)).then_some(Ready::TooMuch),
        (!moment.has_plan).then_some(Ready::Start),
        (moment.has_plan && is_week_open).then_some(Ready::LessTime),
        is_race_near.then_some(Ready::NextRace),
        (has_week && !is_review).then_some(Ready::ReviewWeek),
        has_week.then_some(Ready::Progress),
    ];
    all.into_iter().flatten().take(MOST_READY).collect()
}

/// The Monday of the week to look back at, from Sunday 18:00 through Monday.
pub(crate) fn review_week(now: DateTime) -> Option<Date> {
    let today = day::of(now);
    let days = match today.weekday() {
        Weekday::Sunday if now >= today.at(REVIEW_FROM, 0, 0, 0) => 6,
        Weekday::Monday => 7,
        _ => return None,
    };
    today.checked_sub(days.days()).ok()
}

/// Whether the plan card asks to review the week.
pub fn is_review_due(store: &Store, now: DateTime) -> Result<bool, CoachError> {
    Ok(is_due(now, settled(store)?))
}

fn settled(store: &Store) -> Result<Option<Date>, CoachError> {
    Ok(setting::read(store.conn(), SETTLED, |day| {
        day.parse().ok()
    })?)
}

fn is_due(now: DateTime, settled: Option<Date>) -> bool {
    review_week(now).is_some_and(|week| settled.is_none_or(|settled| settled < week))
}

/// Sends the line away until the next week is over.
pub fn dismiss_review(store: &Store, now: DateTime) -> Result<(), CoachError> {
    match review_week(now) {
        Some(week) => settle(store, week),
        None => Ok(()),
    }
}

/// A review of an older week that is answered late does not bring back the line of a later one.
pub(crate) fn settle(store: &Store, week: Date) -> Result<(), CoachError> {
    if settled(store)?.is_some_and(|settled| settled >= week) {
        return Ok(());
    }
    Ok(setting::write(store.conn(), SETTLED, &week.to_string())?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    /// A Monday.
    const MONDAY: Date = date(2026, 12, 14);

    fn at(days: i32, hour: i8) -> DateTime {
        MONDAY.saturating_add(days.days()).at(hour, 0, 0, 0)
    }

    fn moment(now: DateTime) -> Moment {
        Moment {
            now,
            has_plan: true,
            has_activities: true,
            flag: None,
            pain: Some(Pain::None),
            growth: Some(Growth::Steady),
            tomorrow: vec![(Kind::Run, false)],
            race: None,
        }
    }

    #[test]
    fn a_week_is_reviewed_from_sunday_evening_through_monday() {
        for (now, week) in [
            (at(5, 23), None),
            (at(6, 17), None),
            (at(6, 18), Some(MONDAY)),
            (at(7, 0), Some(MONDAY)),
            (at(7, 23), Some(MONDAY)),
            (at(8, 3), Some(MONDAY)),
            (at(8, 4), None),
        ] {
            assert_eq!(review_week(now), week, "{now}");
        }
    }

    #[test]
    fn the_line_stays_away_until_the_next_week_is_over() {
        assert!(is_due(at(7, 9), None));
        assert!(!is_due(at(7, 9), Some(MONDAY)));
        assert!(!is_due(at(9, 9), None));
        assert!(is_due(at(13, 18), Some(MONDAY)));
    }

    #[test]
    fn a_late_review_of_an_older_week_does_not_bring_the_line_back() {
        let store = Store::open_in_memory(&[setting::MIGRATIONS]).unwrap();
        dismiss_review(&store, at(14, 9)).unwrap();
        settle(&store, MONDAY).unwrap();
        assert!(!is_review_due(&store, at(14, 9)).unwrap());
    }

    #[test]
    fn a_bad_morning_is_asked_about_by_its_reason() {
        let night = Some(Flag::Night);
        let asked = morning_question(night, Some(Pain::Minor));
        assert_eq!(asked, Some(Ready::BadNight));
        let asked = morning_question(night, Some(Pain::Noticeable));
        assert_eq!(asked, Some(Ready::Pain));
        assert_eq!(morning_question(None, Some(Pain::Noticeable)), None);
    }

    #[test]
    fn ready_questions_fit_the_moment() {
        use Ready::{
            HardTomorrow, LessTime, LowHrv, NextRace, Progress, ReviewWeek, Start, TooMuch,
        };
        let wednesday = moment(at(2, 9));
        assert_eq!(ready(&wednesday), [LessTime, ReviewWeek, Progress]);
        assert_eq!(ready(&moment(at(6, 19))), [ReviewWeek, Progress]);
        assert_eq!(ready(&moment(at(6, 9))), [ReviewWeek, Progress]);
        // On Monday at 1:00 it is still Sunday.
        assert_eq!(ready(&moment(at(7, 1))), [ReviewWeek, Progress]);
        assert_eq!(ready(&moment(at(7, 4))), [ReviewWeek, LessTime, Progress]);
        let hard = Moment {
            flag: Some(Flag::Hrv),
            pain: Some(Pain::Noticeable),
            growth: Some(Growth::TooFast),
            tomorrow: vec![(Kind::Run, false), (Kind::Race, false)],
            ..wednesday.clone()
        };
        assert_eq!(ready(&hard), [Ready::Pain, LowHrv, HardTomorrow, TooMuch]);
        let race = |days: i32| Moment {
            race: Some(at(2 + days, 9).date()),
            ..wednesday.clone()
        };
        assert!(ready(&race(28)).contains(&NextRace));
        assert!(!ready(&race(29)).contains(&NextRace));
        let nothing = Moment {
            has_plan: false,
            has_activities: false,
            flag: None,
            pain: None,
            growth: None,
            tomorrow: Vec::new(),
            ..wednesday
        };
        assert_eq!(ready(&nothing), [Start]);
    }
}
