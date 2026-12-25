//! A week with less or more time: its goals change alike.

use hugin_store::Store;
use jiff::civil::Date;

use crate::plan::{Plan, WeekDraft, monday_of};
use crate::{Number, TrainingError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WeekSize {
    /// There is less time.
    Less,
    /// The load is too high. It is marked as an easy one.
    Easier,
    /// Measured by the last week before that was neither easy nor big, as the next one.
    Easy,
    Big,
}

const STEP: u32 = 30;
const CLIMB_STEP: u32 = 10;
const DISTANCE_STEP: u32 = 100;

impl WeekSize {
    fn percent(self) -> u32 {
        match self {
            Self::Less => 75,
            Self::Easier => 80,
            Self::Easy => 60,
            Self::Big => 115,
        }
    }
}

/// The week of `day` with other goals: with these `minutes`, or as many as `size` proposes. None
/// without a goal for the hours, or with one too small to have a part of.
pub(crate) fn resized(
    store: &Store,
    day: Date,
    size: WeekSize,
    minutes: Option<u32>,
) -> Result<Option<WeekDraft>, TrainingError> {
    let (plan, monday) = (Plan::load(store.conn())?, monday_of(day));
    let Some(mut draft) = resize(&plan, monday, size, minutes) else {
        return Ok(None);
    };
    let own = plan.week(monday).and_then(|week| week.minutes);
    let mut in_week = plan.workouts.iter().filter(|w| {
        let (kind, day) = (w.draft.kind, w.draft.day);
        kind.is_on_foot() && monday_of(day) == monday
    });
    let has_km = in_week.any(|w| w.draft.minutes.is_none() && w.draft.distance.is_some());
    if size != WeekSize::Big && draft.minutes > own && has_km {
        // The other goals grow with the hours, up to those it had before it was made smaller.
        let sql = "SELECT full_minutes FROM plan_week WHERE monday = ?1 AND deleted_at IS NULL";
        let mut full = store.conn().prepare(sql)?;
        let full: Option<u32> = full.query_row([monday], |row| row.get(0))?;
        let most = draft.minutes.min(full.max(own));
        if let Some(least) = resize(&plan, monday, WeekSize::Less, most) {
            (draft.climb, draft.longest) = (least.climb, least.longest);
        }
    }
    Ok(Some(draft))
}

pub(crate) fn resize(
    plan: &Plan,
    monday: Date,
    size: WeekSize,
    minutes: Option<u32>,
) -> Option<WeekDraft> {
    let week = plan.week(monday).filter(|week| week.minutes > Some(0))?;
    let mut before = plan.weeks.iter().rev().filter(|(earlier, other)| {
        *earlier < monday && !other.is_key && !other.is_lighter && other.minutes > Some(0)
    });
    let base = match size {
        WeekSize::Less | WeekSize::Easier => week,
        WeekSize::Easy | WeekSize::Big => before.next().map_or(week, |(_, other)| other),
    };
    let usual = base.minutes.filter(|minutes| *minutes > 0)?;
    let part = |value: u32, step, of: (u32, u32)| {
        let (new, old) = (u64::from(of.0), u64::from(of.1) * u64::from(step));
        ((u64::from(value) * new + old / 2) / old) as u32 * step
    };
    let steps = usual / STEP;
    let proposed = part(usual, STEP, (size.percent(), 100));
    let proposed = match size {
        WeekSize::Big => proposed.max((steps + 1) * STEP),
        _ if proposed < usual => proposed,
        _ => usual.saturating_sub(1) / STEP * STEP,
    };
    // Only a big week, or one with more hours than it has, raises its goals.
    let is_raised = size == WeekSize::Big || minutes > week.minutes;
    let least = |new: Option<u32>, own: Option<u32>| match new.zip(own) {
        Some((new, own)) if !is_raised => Some(new.min(own)),
        _ => new,
    };
    let proposed = least(Some(proposed), week.minutes).unwrap_or(proposed);
    let minutes = minutes.or(Some(proposed).filter(|minutes| *minutes > 0))?;
    let minutes = minutes.min(Number::WeekMinutes.max());
    // One that the other week does not have changes with the hours of this one.
    let alike = |of: fn(&WeekDraft) -> Option<u32>, step, number: Number| {
        let sized = |week: &WeekDraft| {
            let whole = week.minutes.filter(|minutes| *minutes > 0)?;
            Some(part(of(week)?, step, (minutes, whole)).min(number.max()))
        };
        sized(base).or_else(|| sized(week))
    };
    Some(WeekDraft {
        minutes: Some(minutes),
        climb: least(
            alike(|week| week.climb, CLIMB_STEP, Number::WeekClimb),
            week.climb,
        ),
        longest: least(
            alike(|week| week.longest, DISTANCE_STEP, Number::WeekLongest),
            week.longest,
        ),
        is_key: match size {
            WeekSize::Less => week.is_key,
            size => size == WeekSize::Big,
        },
        is_lighter: match size {
            WeekSize::Less => week.is_lighter,
            size => size != WeekSize::Big,
        },
        ..week.clone()
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{edit, store};
    use crate::save_week;

    #[test]
    fn a_size_scales_all_goals_alike() {
        const MONDAY: Date = date(2026, 12, 28);
        let store = store();
        let add = |monday, minutes, is_key| {
            let draft = WeekDraft {
                minutes: Some(minutes),
                climb: Some(minutes * 2),
                longest: Some(minutes * 50),
                is_key,
                ..WeekDraft::default()
            };
            save_week(&store, &edit(MONDAY), monday, draft).unwrap();
        };
        add(MONDAY, 330, false);
        add(date(2027, 1, 4), 600, true);
        add(date(2027, 1, 11), 200, false);
        let size = |day, size, minutes| {
            let week = resized(&store, day, size, minutes).unwrap().unwrap();
            let goals = [week.minutes, week.climb, week.longest].map(Option::unwrap);
            (goals, week.is_key, week.is_lighter)
        };
        let last = date(2027, 1, 13);
        for (day, size_of, minutes, expected) in [
            (
                MONDAY,
                WeekSize::Less,
                None,
                ([240, 480, 12_000], false, false),
            ),
            (
                MONDAY,
                WeekSize::Less,
                Some(200),
                ([200, 400, 10_000], false, false),
            ),
            (
                MONDAY,
                WeekSize::Easier,
                None,
                ([270, 540, 13_500], false, true),
            ),
            // By the first week, for the one between them is a big one, but no more than it had.
            (
                last,
                WeekSize::Easy,
                None,
                ([200, 400, 10_000], false, true),
            ),
            (last, WeekSize::Big, None, ([390, 780, 19_500], true, false)),
            // Nothing before it, so by its own goal.
            (
                MONDAY,
                WeekSize::Easy,
                None,
                ([210, 420, 10_500], false, true),
            ),
        ] {
            assert_eq!(size(day, size_of, minutes), expected, "{size_of:?}");
        }
        // The first has no longest day, so the own one is a part of the own hours.
        let draft = WeekDraft {
            minutes: Some(330),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(MONDAY), MONDAY, draft).unwrap();
        let week = resized(&store, last, WeekSize::Easy, None);
        assert_eq!(week.unwrap().unwrap().longest, Some(10_000));
        // Rounded, a small goal is still less, or there is none.
        let last = date(2027, 1, 18);
        for (goal, less, big) in [
            (60, Some(30), 90),
            (30, None, 60),
            (20, None, 30),
            (100, Some(90), 120),
        ] {
            add(last, goal, false);
            let week = Plan::load(store.conn())
                .unwrap()
                .week(last)
                .unwrap()
                .clone();
            let plan = Plan {
                weeks: vec![(last, week)],
                ..Plan::load(store.conn()).unwrap()
            };
            let minutes = |size| resize(&plan, last, size, None).map(|week| week.minutes.unwrap());
            assert_eq!(minutes(WeekSize::Less), less);
            assert_eq!(minutes(WeekSize::Big), Some(big));
        }
        // Without a goal there is nothing to be a part of, whatever the weeks before have.
        let empty = date(2027, 1, 25);
        save_week(&store, &edit(MONDAY), empty, WeekDraft::default()).unwrap();
        assert_eq!(resized(&store, empty, WeekSize::Easy, None).unwrap(), None);
        let gap = resized(&store, date(2027, 2, 1), WeekSize::Less, None);
        assert_eq!(gap.unwrap(), None);
    }
}
