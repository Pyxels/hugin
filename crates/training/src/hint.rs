//! What a week says when it grows too fast or a lighter one is due.

use jiff::ToSpan;
use jiff::civil::Date;

use crate::plan::Plan;
use crate::view::{Goal, targets};

/// `percent` is how much more it is than in the last week before that was not lighter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hint {
    MoreMinutes {
        percent: u32,
    },
    MoreClimb {
        percent: u32,
    },
    /// It is the last of `weeks` in a row.
    NoLighterWeek {
        weeks: u32,
    },
}

const MOST_MORE_PERCENT: u64 = 15;
const MOST_WEEKS: u32 = 4;

pub(crate) fn hints(plan: &Plan, monday: Date) -> Vec<Hint> {
    let Some((_, week)) = plan.weeks.iter().find(|(m, _)| *m == monday) else {
        return Vec::new();
    };
    let before = plan.weeks.iter().rev();
    let before = before
        .filter(|(earlier, week)| *earlier < monday && !week.is_lighter)
        .map(|(earlier, week)| targets(&plan.workouts, *earlier, week))
        .next();
    let mut hints = Vec::new();
    if let Some(before) = before {
        let now = targets(&plan.workouts, monday, week);
        let minutes = percent_more(&now.minutes, &before.minutes);
        hints.extend(minutes.map(|percent| Hint::MoreMinutes { percent }));
        let climb = percent_more(&now.climb, &before.climb);
        hints.extend(climb.map(|percent| Hint::MoreClimb { percent }));
    }
    let mut weeks = 0;
    let mut at = monday;
    while plan.weeks.iter().any(|(m, w)| *m == at && !w.is_lighter) {
        weeks += 1;
        at = at.saturating_sub(7.days());
    }
    if weeks > MOST_WEEKS {
        hints.push(Hint::NoLighterWeek { weeks });
    }
    hints
}

/// None within the limit, and after a week with nothing.
fn percent_more(now: &Goal, before: &Goal) -> Option<u32> {
    let size = |goal: &Goal| u64::from(goal.target.unwrap_or(goal.planned));
    let (now, before) = (size(now), size(before));
    let is_much = before > 0 && now * 100 > before * (100 + MOST_MORE_PERCENT);
    is_much
        .then(|| ((now - before) * 100 + before / 2) / before)
        .and_then(|percent| u32::try_from(percent).ok())
}

#[cfg(test)]
mod tests {
    use hugin_store::Store;
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{add_workout, edit, store, workout};
    use crate::{Kind, WeekDraft, WorkoutDraft, save_week, week};

    const MONDAY: Date = date(2026, 12, 28);

    fn monday(index: i32) -> Date {
        MONDAY.saturating_add((7 * index).days())
    }

    fn add(store: &Store, index: i32, minutes: Option<u32>, climb: u32, is_lighter: bool) {
        let draft = WeekDraft {
            minutes,
            climb: Some(climb),
            is_lighter,
            ..WeekDraft::default()
        };
        save_week(store, &edit(MONDAY), monday(index), draft).unwrap();
    }

    fn hints(store: &Store, index: i32) -> Vec<Hint> {
        week(store, monday(index), MONDAY).unwrap().hints
    }

    #[test]
    fn a_steep_week_is_compared_with_the_last_that_was_not_lighter() {
        let store = store();
        add(&store, 0, Some(400), 0, false);
        add(&store, 1, Some(200), 500, true);
        add(&store, 2, Some(460), 1000, false);
        add(&store, 3, Some(530), 1200, false);
        // Without a target its workouts count.
        add(&store, 4, None, 1380, false);
        let long = WorkoutDraft {
            minutes: Some(620),
            ..workout(monday(4), Kind::Hike)
        };
        add_workout(&store, long);
        assert_eq!(hints(&store, 0), []);
        // 460 is just 15 % above 400, and nothing is 15 % above no climbing.
        assert_eq!(hints(&store, 2), []);
        let climb = Hint::MoreClimb { percent: 20 };
        assert_eq!(hints(&store, 3), [Hint::MoreMinutes { percent: 15 }, climb]);
        assert_eq!(hints(&store, 4), [Hint::MoreMinutes { percent: 17 }]);
    }

    #[test]
    fn more_than_four_weeks_in_a_row_want_a_lighter_one() {
        let store = store();
        for index in [0, 1, 2, 3, 4, 5, 7, 8, 9, 10] {
            add(&store, index, Some(300), 100, index == 5);
        }
        assert_eq!(hints(&store, 3), []);
        assert_eq!(hints(&store, 4), [Hint::NoLighterWeek { weeks: 5 }]);
        // A lighter week and one that is not in the plan end the row.
        assert_eq!(hints(&store, 5), []);
        assert_eq!(hints(&store, 10), []);
    }
}
