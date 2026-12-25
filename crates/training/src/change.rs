//! Every change of the plan by hand: tried out first or made, as one step that can be taken back.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};

use crate::TrainingError;
use crate::actual::{Correction, correct};
use crate::adapt::{Condition, put_back};
use crate::easier::{Relief, eased, make_easier};
use crate::edit::{
    add_week, add_weeks_until, delete_date, delete_week, delete_workout, fill_week, save_date,
    save_week, save_workout, scale_week,
};
use crate::plan::{DateDraft, WeekDraft, WorkoutDraft};
use crate::preview::{Preview, compared};
use crate::propose::take_back;
use crate::refill::{Edit, replace_own};
use crate::resize::{WeekSize, resized};
use crate::typical::{TypicalWeekDraft, delete_typical_week, save_typical_week, set_usual_week};
use crate::undo::{self, Undo};

/// An `id` of None is something new. Days name their week.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// `start` is what a form began with, as in [`save_workout`].
    SaveWorkout {
        id: Option<String>,
        start: Option<WorkoutDraft>,
        draft: WorkoutDraft,
    },
    DeleteWorkout(String),
    /// A hard workout is easy with the same size, an easy one a third shorter.
    MakeEasier(String),
    MoveWorkout {
        id: String,
        day: Date,
    },
    /// It stays visible and is never made up for.
    SkipWorkout(String),
    CorrectWorkout {
        id: String,
        correction: Correction,
    },
    SaveDate {
        id: Option<String>,
        draft: DateDraft,
    },
    DeleteDate(String),
    AddWeek,
    /// All weeks from the last one to that of this race.
    AddWeeksUntil(String),
    SaveWeek {
        day: Date,
        draft: WeekDraft,
    },
    /// To `minutes`, by default what `size` proposes.
    ResizeWeek {
        day: Date,
        size: WeekSize,
        minutes: Option<u32>,
    },
    DeleteWeek(Date),
    /// Fills it anew in place of the own entries.
    ReplaceOwn(Date),
    /// Fills an empty one from the usual week.
    FillWeek(Date),
    /// This week no longer makes up for what is missed.
    StopMakingUp,
    SaveTypicalWeek {
        id: Option<String>,
        draft: TypicalWeekDraft,
    },
    SetUsualWeek(String),
    DeleteTypicalWeek(String),
}

/// How many changes can be taken back.
const KEPT: u32 = 20;

/// How many weeks follow the one a new plan begins with.
const FIRST_WEEKS: i32 = 11;

/// What a change would lead to. Nothing is changed. `last` is as for [`crate::adapt`].
pub fn try_change(
    store: &Store,
    edit: &Edit,
    last: Condition,
    change: Change,
) -> Result<Preview, TrainingError> {
    let _undone = store.transaction()?;
    Ok(carry_out(store, edit, last, change)?.0)
}

/// Makes a change, which [`last_change`] calls `name`. Returns the id for [`undo_change`], None if
/// nothing is another by it.
pub fn make_change(
    store: &Store,
    edit: &Edit,
    last: Condition,
    change: Change,
    name: &str,
) -> Result<Option<String>, TrainingError> {
    let tx = store.transaction()?;
    let (_, mut undo) = carry_out(store, edit, last, change)?;
    undo.name = Some(name.to_owned());
    let id = undo.json().map(|undo| {
        let id = (edit.new_id)().to_string();
        tx.execute(
            "INSERT INTO plan_change (id, undo) VALUES (?1, ?2)",
            (&id, undo),
        )?;
        tx.execute(
            "DELETE FROM plan_change
             WHERE id NOT IN (SELECT id FROM plan_change ORDER BY id DESC LIMIT ?1)",
            [KEPT],
        )?;
        Ok::<_, TrainingError>(id)
    });
    let id = id.transpose()?;
    tx.commit()?;
    Ok(id)
}

fn carry_out(
    store: &Store,
    edit: &Edit,
    last: Condition,
    change: Change,
) -> Result<(Preview, Undo), TrainingError> {
    let new = |id: Option<String>| id.unwrap_or_else(|| (edit.new_id)().to_string());
    // Something new has its id from now on.
    let change = match change {
        Change::SaveWorkout { id, start, draft } => Change::SaveWorkout {
            id: Some(new(id)),
            start,
            draft,
        },
        Change::SaveDate { id, draft } => Change::SaveDate {
            id: Some(new(id)),
            draft,
        },
        other => other,
    };
    let proposed: Vec<_> = change.id().map(str::to_owned).into_iter().collect();
    compared(store, edit.today, last, &proposed, || {
        make(store, edit, change)
    })
}

impl Change {
    /// Of the one workout or date it is about.
    fn id(&self) -> Option<&str> {
        match self {
            Self::SaveWorkout { id, .. } | Self::SaveDate { id, .. } => id.as_deref(),
            Self::DeleteWorkout(id)
            | Self::MakeEasier(id)
            | Self::MoveWorkout { id, .. }
            | Self::SkipWorkout(id)
            | Self::CorrectWorkout { id, .. }
            | Self::DeleteDate(id) => Some(id),
            _ => None,
        }
    }
}

fn make(store: &Store, edit: &Edit, change: Change) -> Result<(), TrainingError> {
    let Edit { new_id, now, today } = *edit;
    let id = |id: Option<String>| id.unwrap_or_else(|| new_id().to_string());
    let shown = |id: &str| crate::workout(store, id)?.ok_or(TrainingError::Deleted);
    match change {
        Change::SaveWorkout {
            id: it,
            start,
            draft,
        } => save_workout(store, &id(it), now, start, draft),
        Change::DeleteWorkout(id) => delete_workout(store, now, &id),
        Change::MakeEasier(id) => {
            let shown = shown(&id)?;
            match eased(&shown) {
                None => Ok(()),
                Some(_) if shown.draft.is_hard => {
                    make_easier(store, new_id(), now, &id, Relief::Easy)
                }
                Some(shorter) => save_workout(store, &id, now, None, shorter),
            }
        }
        Change::MoveWorkout { id, day } => {
            let draft = WorkoutDraft {
                day,
                ..shown(&id)?.draft
            };
            save_workout(store, &id, now, None, draft)
        }
        Change::SkipWorkout(id) => make_easier(store, new_id(), now, &id, Relief::Rest),
        Change::CorrectWorkout { id, correction } => correct(store, new_id(), now, &id, correction),
        Change::SaveDate { id: it, draft } => save_date(store, edit, &id(it), draft),
        Change::DeleteDate(id) => delete_date(store, edit, &id),
        Change::AddWeek => add_week(store, edit),
        Change::AddWeeksUntil(id) => {
            let race = crate::key_date(store, &id)?.ok_or(TrainingError::Deleted)?;
            add_weeks_until(store, edit, race.draft.last_day)
        }
        Change::SaveWeek { day, draft } => save_week(store, edit, day, draft),
        Change::ResizeWeek { day, size, minutes } => match resized(store, day, size, minutes)? {
            Some(draft) if size == WeekSize::Big => save_week(store, edit, day, draft),
            Some(draft) => scale_week(store, edit, day, draft),
            None => Ok(()),
        },
        Change::DeleteWeek(day) => delete_week(store, now, day),
        Change::ReplaceOwn(day) => replace_own(store, edit, day),
        Change::FillWeek(day) => fill_week(store, edit, day),
        Change::StopMakingUp => put_back(store, now, today),
        Change::SaveTypicalWeek { id: it, draft } => {
            save_typical_week(store, edit, &id(it), draft)?;
            // A plan can begin with it.
            if crate::view::has_weeks(store)? {
                Ok(())
            } else {
                add_weeks_until(store, edit, today.saturating_add(FIRST_WEEKS.weeks()))
            }
        }
        Change::SetUsualWeek(id) => set_usual_week(store, edit, &id),
        Change::DeleteTypicalWeek(id) => delete_typical_week(store, now, &id),
    }
}

/// Takes a change back. False, and nothing is changed, if any of it was changed again since, or got
/// done or over.
pub fn undo_change(store: &Store, now: i64, today: Date, id: &str) -> Result<bool, TrainingError> {
    let tx = store.transaction()?;
    let Some(undo) = undo_of(&tx, id)? else {
        return Ok(false);
    };
    let is_possible = take_back(store, now, today, &undo)?;
    if is_possible {
        tx.execute("DELETE FROM plan_change WHERE id = ?1", [id])?;
        tx.commit()?;
    }
    Ok(is_possible)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LastChange {
    pub id: String,
    /// What it was. None for one of an old version.
    pub name: Option<String>,
}

/// The last change, if it can be taken back.
pub fn last_change(store: &Store, today: Date) -> Result<Option<LastChange>, TrainingError> {
    let _undone = store.transaction()?;
    let last: Option<String> =
        store
            .conn()
            .query_row("SELECT max(id) FROM plan_change", (), |row| row.get(0))?;
    let Some(id) = last else { return Ok(None) };
    let undo = undo_of(store.conn(), &id)?.unwrap_or_default();
    let name = undo::name(&undo);
    Ok(undo::restore(store, 0, today, &undo)?.then_some(LastChange { id, name }))
}

fn undo_of(conn: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT undo FROM plan_change WHERE id = ?1";
    conn.query_row(sql, [id], |row| row.get(0)).optional()
}

#[cfg(test)]
mod tests {
    use hugin_store::metric;
    use jiff::civil::date;

    use super::*;
    use crate::fixture::{
        add_build_week, add_weeks, add_workout, build, build_week, date_of, done, edit, minutes,
        publish, store, workouts,
    };
    use crate::{DateKind, Kind, Number, Outcome, Source, WorkoutActual, week_actual};

    const MONDAY: Date = date(2026, 12, 28);
    const LAST: Condition = Condition {
        signal: None,
        hurts: false,
    };

    fn day(offset: i32) -> Date {
        MONDAY.saturating_add(offset.days())
    }

    /// This week and the next one, both from the typical week.
    fn filled() -> Store {
        let store = store();
        add_build_week(&store);
        for monday in [MONDAY, day(7)] {
            save_week(&store, &edit(day(-1)), monday, build(260)).unwrap();
        }
        store
    }

    fn drafts(store: &Store) -> Vec<WorkoutDraft> {
        let workouts = workouts(store, MONDAY).into_iter();
        workouts.map(|workout| workout.draft).collect()
    }

    fn on(store: &Store, day: Date) -> crate::Workout {
        let mut on_day = workouts(store, day);
        on_day.retain(|workout| workout.draft.day == day);
        on_day.remove(0)
    }

    fn last_id(store: &Store, today: Date) -> Option<String> {
        last_change(store, today).unwrap().map(|last| last.id)
    }

    fn columns(store: &Store, day: Date, today: Date) -> Vec<crate::Column> {
        let moment = crate::Moment {
            today,
            now: today.at(8, 0, 0, 0),
            read: None,
            morning: LAST,
            last: LAST,
        };
        let training = crate::training(store, day, moment).unwrap().unwrap();
        training.week.columns
    }

    fn both(store: &Store) -> Vec<(i8, u32)> {
        [minutes(store, MONDAY), minutes(store, day(7))].concat()
    }

    /// Tries it, makes it and takes it back. Returns how many days change.
    fn round(store: &Store, today: Date, change: Change) -> u32 {
        let all = || {
            let of = |day| week_actual(store, day, today).unwrap().days;
            (
                of(MONDAY),
                of(day(7)),
                crate::overview(store, today).unwrap(),
            )
        };
        let before = all();
        let preview = try_change(store, &edit(today), LAST, change.clone()).unwrap();
        assert_eq!(all(), before, "trying {change:?}");
        let id = make_change(store, &edit(today), LAST, change.clone(), "it").unwrap();
        for picture in &preview.pictures {
            let shown = columns(store, picture.monday, today);
            assert_eq!(picture.after.len(), 7);
            for (after, shown) in picture.after.iter().zip(shown) {
                let sizes = |column: &crate::Column| {
                    let parts = column.parts.iter().map(|part| (part.kind, part.minutes));
                    parts.collect::<Vec<_>>()
                };
                assert_eq!(sizes(after), sizes(&shown), "{change:?}");
            }
        }
        assert_eq!(last_id(store, today), id);
        assert!(undo_change(store, 2, today, &id.unwrap()).unwrap());
        assert_eq!(all(), before, "taking back {change:?}");
        preview.changed_days
    }

    #[test]
    fn every_change_is_shown_before_and_undone_in_one_step() {
        let store = filled();
        let hard = on(&store, day(2)).id;
        let easy = on(&store, day(1)).id;
        let usual = crate::typical_weeks(&store).unwrap().remove(0);
        let mut other = usual.draft.clone();
        other.workouts.remove(0);
        for (change, days) in [
            (Change::MakeEasier(hard.clone()), 1),
            (Change::MakeEasier(easy.clone()), 1),
            (Change::SkipWorkout(easy.clone()), 1),
            (
                Change::MoveWorkout {
                    id: hard,
                    day: day(3),
                },
                2,
            ),
            (Change::DeleteWorkout(easy), 1),
            (
                Change::ResizeWeek {
                    day: MONDAY,
                    size: WeekSize::Less,
                    minutes: None,
                },
                2,
            ),
            (Change::DeleteWeek(day(7)), 6),
            (
                Change::SaveTypicalWeek {
                    id: Some(usual.id),
                    draft: other,
                },
                4,
            ),
            (
                Change::SaveDate {
                    id: None,
                    draft: DateDraft {
                        last_day: day(6),
                        ..date_of(DateKind::TimeOff, day(4))
                    },
                },
                4,
            ),
            // It gets the hours of the usual week.
            (Change::AddWeek, 6),
        ] {
            let changed = round(&store, day(-1), change.clone());
            // Skipping leaves every workout as it is.
            let is_kept = matches!(change, Change::SkipWorkout(_));
            assert_eq!(changed, if is_kept { 0 } else { days }, "{change:?}");
        }
    }

    #[test]
    fn a_new_plan_has_twelve_weeks_and_is_filled_up_to_a_race() {
        let store = store();
        let today = day(2);
        let weeks = || crate::plan::Plan::load(store.conn()).unwrap().weeks;
        let ahead = || crate::overview(&store, today).unwrap().race_ahead;
        let race = date_of(DateKind::Race, day(16 * 7 + 5));
        save_date(&store, &edit(today), "race", race).unwrap();
        assert_eq!(ahead(), None);
        let set_up = Change::SaveTypicalWeek {
            id: None,
            draft: TypicalWeekDraft {
                name: "Build".to_owned(),
                workouts: build_week(),
            },
        };
        let make = |change: &Change| {
            let make = make_change(&store, &edit(today), LAST, change.clone(), "it");
            make.unwrap().unwrap()
        };
        let undo = |id: &str| assert!(undo_change(&store, 1, today, id).unwrap());
        undo(&make(&set_up));
        assert_eq!(weeks(), []);
        make(&set_up);
        assert_eq!(weeks().len(), 12);
        let usual = minutes(&store, day(7));
        assert_eq!(usual.iter().map(|(_, minutes)| minutes).sum::<u32>(), 380);

        // The last one is to have fewer hours, which those after it do not take over.
        let fewer = WeekDraft {
            minutes: Some(200),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(today), day(77), fewer).unwrap();
        let last = minutes(&store, day(77));
        assert_ne!(last, usual);
        let until = Change::AddWeeksUntil(ahead().unwrap().id);
        let preview = try_change(&store, &edit(today), LAST, until.clone()).unwrap();
        assert_eq!((preview.pictures.len(), preview.changed_days), (5, 29));
        let id = make(&until);
        assert_eq!(weeks().len(), 17);
        assert!(weeks()[12..].iter().all(|(_, w)| w.minutes == Some(260)));
        assert_eq!(minutes(&store, day(77)), last);
        for week in 12..16 {
            assert_eq!(minutes(&store, day(7 * week)), usual, "{week}");
        }
        // The race takes the place of the ride of that Saturday.
        let days: Vec<_> = minutes(&store, day(16 * 7)).iter().map(|m| m.0).collect();
        assert_eq!(days, [2, 3, 4, 5, 6, 7]);
        assert_eq!(ahead(), None);
        undo(&id);
        assert_eq!((weeks().len(), ahead().is_some()), (12, true));

        // After the plan is over it goes on with the week of today, also for a race in it.
        let later = day(16 * 7);
        make_change(&store, &edit(later), LAST, until, "it").unwrap();
        assert_eq!(weeks().len(), 13);
        assert_eq!(crate::overview(&store, day(200)).unwrap().race_ahead, None);
    }

    #[test]
    fn a_usual_week_without_hours_fills_the_plan_without_a_goal() {
        use jiff::civil::Weekday::{Friday, Tuesday};
        let sized = |weekday, kind, minutes, distance| crate::TypicalWorkout {
            minutes,
            distance,
            ..crate::fixture::typical(weekday, kind, 0, 0, 0)
        };
        let by_distance = sized(Friday, Kind::Run, None, Some(12_000));
        for (workouts, number, usual_planned) in [
            (
                vec![by_distance.clone()],
                Some(Number::WeekDistance),
                Some(12_000),
            ),
            (
                vec![sized(Friday, Kind::Strength, Some(30), None)],
                None,
                None,
            ),
            // The hours of one of two runs are no goal for the week.
            (
                vec![sized(Tuesday, Kind::Run, Some(40), None), by_distance],
                Some(Number::WeekMinutes),
                None,
            ),
        ] {
            let store = store();
            let set_up = Change::SaveTypicalWeek {
                id: None,
                draft: TypicalWeekDraft {
                    name: "Build".to_owned(),
                    workouts: workouts.clone(),
                },
            };
            let edit = edit(MONDAY);
            let preview = try_change(&store, &edit, LAST, set_up.clone()).unwrap();
            assert_eq!(preview.added_until(), Some(day(83)));
            for week in &preview.weeks {
                let after = preview.size_change(week).and_then(|change| change.after);
                assert_eq!(after, usual_planned);
            }
            make_change(&store, &edit, LAST, set_up, "it").unwrap();
            let weeks = crate::plan::Plan::load(store.conn()).unwrap().weeks;
            assert_eq!(weeks.len(), 12);
            for (monday, week) in weeks {
                assert_eq!(week.minutes, None);
                assert_eq!(
                    crate::fixture::workouts(&store, monday).len(),
                    workouts.len()
                );
            }
            let usual = crate::overview(&store, MONDAY).unwrap().usual.unwrap();
            assert_eq!((usual.planned, usual.weeks), (usual_planned, 12));
            let moment = crate::Moment {
                today: MONDAY,
                now: MONDAY.at(8, 0, 0, 0),
                read: None,
                morning: LAST,
                last: LAST,
            };
            let week = crate::training(&store, day(7), moment)
                .unwrap()
                .unwrap()
                .week;
            assert_eq!(week.status.unwrap().kind, crate::StatusKind::AsPlanned);
            assert_eq!(week.number, number);
        }
    }

    #[test]
    fn a_picture_says_what_stays_and_which_day_is_free() {
        let store = filled();
        let today = day(2);
        let try_it = |change| try_change(&store, &edit(today), LAST, change).unwrap();
        // Friday gets shorter. The easy run of Tuesday stays, but is called the same.
        let less = |minutes| Change::ResizeWeek {
            day: MONDAY,
            size: WeekSize::Less,
            minutes: Some(minutes),
        };
        let preview = try_it(less(240));
        let picture = &preview.pictures[0];
        let kept: Vec<_> = picture.kept().iter().map(|p| (p.kind, p.is_hard)).collect();
        let rest = [
            (Kind::Strength, false),
            (Kind::Bike, false),
            (Kind::Run, false),
        ];
        assert_eq!(kept, [&[(Kind::Run, true)][..], &rest].concat());
        assert!(picture.kept()[3].is_long);
        assert_eq!(picture.freed_day(), None);
        assert_eq!(preview.floors(&preview.weeks[0]), []);
        let floors = [crate::Floor::Hard, crate::Floor::Long, crate::Floor::Half];
        let preview = try_it(less(200));
        assert_eq!(preview.floors(&preview.weeks[0]), floors);
        // An own run and a race without a time are said in any change of their week.
        let own = WorkoutDraft {
            minutes: Some(60),
            ..crate::fixture::workout(day(4), Kind::Run)
        };
        add_workout(&store, own);
        let race = date_of(DateKind::Race, day(6));
        save_date(&store, &edit(today), "race", race).unwrap();
        let preview = try_it(less(100));
        let week = &preview.weeks[0];
        let floors = [crate::Floor::Own, crate::Floor::Hard];
        assert_eq!(preview.floors(week), floors);
        assert!(week.after.as_ref().unwrap().lacks_time);

        let usual = crate::typical_weeks(&store).unwrap().remove(0).draft;
        let mut other = usual.clone();
        let mut changed = |day: usize, minutes, distance| {
            let workout = &mut other.workouts[day];
            [workout.minutes, workout.distance] = [minutes, distance];
            crate::typical_picture(&usual, &other, MONDAY).freed_day()
        };
        assert_eq!(changed(0, None, Some(8000)), None);
        other.workouts.remove(0);
        let picture = crate::typical_picture(&usual, &other, MONDAY);
        assert_eq!(picture.freed_day(), Some(day(1)));
    }

    #[test]
    fn a_week_in_km_gets_shorter_in_km_and_never_longer() {
        let sizes = |store: &Store| -> Vec<_> {
            let workouts = workouts(store, MONDAY).into_iter();
            workouts
                .map(|w| (w.draft.minutes, w.draft.distance))
                .collect()
        };
        let km = [6500, 7000, 7700, 3000];
        // With and without times in the usual week, which filled this one before it had them.
        for minutes in [[None; 4], [40, 45, 55, 40].map(Some)] {
            let usual = |minutes: [Option<u32>; 4]| {
                let kinds = [Kind::Run, Kind::Run, Kind::Run, Kind::Hike];
                let days = [1, 3, 5, 6].map(|offset| day(offset).weekday());
                let workouts = (0..4).map(|n| crate::TypicalWorkout {
                    id: Some(format!("w{n}")),
                    minutes: minutes[n],
                    is_long: n == 2,
                    climb: Some(100),
                    ..crate::fixture::typical(days[n], kinds[n], 0, km[n], 0)
                });
                TypicalWeekDraft {
                    name: "Build".to_owned(),
                    workouts: workouts.collect(),
                }
            };
            let store = store();
            crate::save_typical_week(&store, &edit(MONDAY), "Build", usual([None; 4])).unwrap();
            let goals = WeekDraft {
                climb: Some(400),
                longest: Some(7700),
                ..build(300)
            };
            save_week(&store, &edit(day(-1)), MONDAY, goals.clone()).unwrap();
            let before = sizes(&store);
            assert_eq!(before, km.map(|km| (None, Some(km))));
            for (n, minutes) in minutes.iter().enumerate() {
                let sql = "UPDATE typical_workout SET minutes = ?1 WHERE id = ?2";
                let conn = store.conn();
                conn.execute(sql, (minutes, format!("w{n}"))).unwrap();
            }
            let resize = |size, minutes| Change::ResizeWeek {
                day: MONDAY,
                size,
                minutes,
            };
            let made = |size, minutes| {
                let (now, change) = (edit(day(-1)), resize(size, minutes));
                let preview = try_change(&store, &now, LAST, change.clone()).unwrap();
                let id = make_change(&store, &now, LAST, change, "it").unwrap();
                let after = sizes(&store);
                let week = crate::plan::Plan::load(store.conn()).unwrap();
                let week = week.week(MONDAY).unwrap().clone();
                assert!(undo_change(&store, 1, day(-1), &id.unwrap()).unwrap());
                (preview.fits(&preview.weeks[0]), after, week)
            };
            // It takes 2 h 52.
            for (size, minutes) in [
                (WeekSize::Less, Some(240)),
                (WeekSize::Easy, None),
                (WeekSize::Easier, None),
            ] {
                let (fits, after, _) = made(size, minutes);
                assert!(fits, "{size:?}");
                assert_eq!(after, before);
            }
            let (fits, after, _) = made(WeekSize::Less, Some(330));
            assert!(!fits);
            assert_eq!(after, before);

            let (fits, after, week) = made(WeekSize::Less, Some(120));
            assert!(!fits);
            assert_eq!(week.longest, Some(3100));
            assert_eq!(
                after,
                [5000, 5800, 3100, 2300].map(|km| (None, Some(km))),
                "{minutes:?}"
            );
            // With more time again the km come back, but no more than usual.
            for (goal, longest) in [(240, 6200), (120, 3100), (300, 7800), (420, 7800)] {
                make_change(
                    &store,
                    &edit(day(-1)),
                    LAST,
                    resize(WeekSize::Less, Some(goal)),
                    "it",
                )
                .unwrap();
                let week = crate::plan::Plan::load(store.conn()).unwrap();
                assert_eq!(week.week(MONDAY).unwrap().longest, Some(longest));
                if goal > 120 {
                    // The long one follows its goal, which is rounded each time.
                    let long = longest.max(7700);
                    let full = [6500, 7000, long, 3000].map(|km| (None, Some(km)));
                    assert_eq!(sizes(&store), full, "{goal}");
                }
            }
            // The same for the hours the coach proposes.
            let goals = WeekDraft {
                minutes: Some(240),
                ..goals
            };
            let before = sizes(&store);
            crate::edit::propose_week(&store, &edit(day(-1)), MONDAY, goals).unwrap();
            assert_eq!(
                [0, 1, 3].map(|n| sizes(&store)[n]),
                [0, 1, 3].map(|n| before[n])
            );
        }
    }

    #[test]
    fn a_smaller_week_with_times_gets_shorter_and_longer_again() {
        let store = filled();
        let now = edit(day(-1));
        let goals = WeekDraft {
            climb: Some(600),
            longest: Some(18_000),
            ..build(300)
        };
        save_week(&store, &now, MONDAY, goals).unwrap();
        let before = drafts(&store);
        let hours = |goal| {
            let less = Change::ResizeWeek {
                day: MONDAY,
                size: WeekSize::Less,
                minutes: Some(goal),
            };
            make_change(&store, &now, LAST, less, "it").unwrap();
            minutes(&store, MONDAY)
        };
        let shorter = [(2, 20), (3, 60), (4, 30), (5, 30), (6, 90), (7, 70)];
        assert_eq!(hours(180), shorter);
        hours(300);
        assert_eq!(drafts(&store), before);
        let longer = [(2, 60), (3, 60), (4, 30), (5, 90), (6, 90), (7, 145)];
        assert_eq!(hours(360), longer);
    }

    /// A week filled from easy runs, each with its day, minutes and metres.
    fn of_runs(goals: WeekDraft, runs: &[(i32, Option<u32>, Option<u32>)]) -> Store {
        let store = store();
        let run = |(offset, minutes, distance): &(i32, _, _)| crate::TypicalWorkout {
            minutes: *minutes,
            distance: *distance,
            climb: None,
            ..crate::fixture::typical(day(*offset).weekday(), Kind::Run, 0, 0, 0)
        };
        let workouts = runs.iter().map(run).collect();
        crate::fixture::add_typical_week(&store, "Build", workouts);
        save_week(&store, &edit(day(-1)), MONDAY, goals).unwrap();
        store
    }

    fn less(minutes: u32) -> Change {
        Change::ResizeWeek {
            day: MONDAY,
            size: WeekSize::Less,
            minutes: Some(minutes),
        }
    }

    #[test]
    fn a_smaller_week_in_km_stays_small_when_it_is_filled_again() {
        let runs: Vec<_> = (0..7).map(|offset| (offset, None, Some(8000))).collect();
        let store = of_runs(build(360), &runs);
        let now = edit(day(-1));
        make_change(&store, &now, LAST, less(180), "it").unwrap();
        crate::fixture::add_date(&store, "Flu", DateKind::TimeOff, MONDAY, MONDAY);
        // Half an hour for each of the six that are left.
        for draft in drafts(&store) {
            assert_eq!((draft.minutes, draft.distance), (None, Some(5000)));
        }
        assert_eq!(drafts(&store).len(), 6);
    }

    #[test]
    fn what_was_missed_in_km_takes_nothing_from_the_days_to_come() {
        let runs = [(1, 20_000), (4, 10_000), (6, 10_000)].map(|(d, km)| (d, None, Some(km)));
        let store = of_runs(build(240), &runs);
        let before = drafts(&store);
        let thursday = edit(day(3));
        let read = day(-60)..day(3);
        metric::set_complete(store.conn(), hugin_store::activity::COMPLETE, read).unwrap();
        let preview = try_change(&store, &thursday, LAST, less(150)).unwrap();
        assert!(preview.fits(&preview.weeks[0]));
        make_change(&store, &thursday, LAST, less(150), "it").unwrap();
        assert_eq!(drafts(&store), before);
    }

    #[test]
    fn a_farther_longest_day_counts_in_the_smaller_week() {
        for longest in [None, Some(15_000)] {
            let store = filled();
            let week = |minutes, longest| WeekDraft {
                longest,
                ..build(minutes)
            };
            save_week(&store, &edit(day(-1)), MONDAY, week(500, longest)).unwrap();
            let far = week(330, Some(25_000));
            crate::edit::propose_week(&store, &edit(day(-1)), MONDAY, far).unwrap();
            let on_foot = drafts(&store).into_iter().filter(|w| w.kind.is_on_foot());
            assert_eq!(on_foot.filter_map(|w| w.minutes).sum::<u32>(), 330);
        }
    }

    #[test]
    fn more_time_makes_nothing_smaller() {
        let km = Some(20_000);
        let runs = [
            (0, None, km),
            (2, Some(60), Some(9000)),
            (4, None, km),
            (6, Some(60), None),
        ];
        let store = of_runs(build(300), &runs);
        let before = drafts(&store);
        make_change(&store, &edit(day(-1)), LAST, less(330), "it").unwrap();
        assert_eq!(drafts(&store), before);
        // Also not the climbing after a step that fitted.
        let goals = WeekDraft {
            climb: Some(700),
            ..build(500)
        };
        let store = filled();
        save_week(&store, &edit(day(-1)), MONDAY, goals).unwrap();
        let mut climb = 0;
        for goal in [420, 430] {
            make_change(&store, &edit(day(-1)), LAST, less(goal), "it").unwrap();
            let all = drafts(&store).into_iter().filter_map(|w| w.climb).sum();
            assert!(all >= climb, "{goal}");
            climb = all;
        }
    }

    #[test]
    fn a_run_without_a_size_counts_an_hour_and_stays_without() {
        let runs = [(1, None, None), (3, Some(60), None), (5, Some(60), None)];
        let store = of_runs(build(300), &runs);
        let before = drafts(&store);
        for (goal, fits) in [(180, true), (120, false)] {
            let preview = try_change(&store, &edit(day(-1)), LAST, less(goal)).unwrap();
            assert_eq!(preview.fits(&preview.weeks[0]), fits);
        }
        make_change(&store, &edit(day(-1)), LAST, less(120), "it").unwrap();
        let after = drafts(&store);
        assert_eq!(after[0], before[0]);
        assert_eq!([after[1].minutes, after[2].minutes], [Some(30); 2]);
        // Nothing fits where there is nothing.
        let empty = of_runs(build(300), &[]);
        let preview = try_change(&empty, &edit(day(-1)), LAST, less(240)).unwrap();
        assert!(!preview.fits(&preview.weeks[0]));
    }

    #[test]
    fn a_week_without_a_usual_one_stays_as_it_is_and_says_why() {
        let store = store();
        let goals = WeekDraft {
            minutes: Some(300),
            ..WeekDraft::default()
        };
        save_week(&store, &edit(day(-1)), MONDAY, goals).unwrap();
        for offset in [1, 5] {
            let run = WorkoutDraft {
                distance: Some(15_000),
                ..crate::fixture::workout(day(offset), Kind::Run)
            };
            add_workout(&store, run);
        }
        let before = drafts(&store);
        for (goal, fits, floors) in [
            (180, true, &[][..]),
            (120, false, &[crate::Floor::Own][..]),
            (300, false, &[]),
        ] {
            let less = Change::ResizeWeek {
                day: MONDAY,
                size: WeekSize::Less,
                minutes: Some(goal),
            };
            let preview = try_change(&store, &edit(day(-1)), LAST, less.clone()).unwrap();
            let week = &preview.weeks[0];
            assert_eq!((preview.fits(week), preview.floors(week)), (fits, floors));
            assert_eq!(week.least(), None);
            make_change(&store, &edit(day(-1)), LAST, less, "it").unwrap();
            assert_eq!(drafts(&store), before);
        }
    }

    #[test]
    fn the_picture_does_not_show_what_lies_in_another_week() {
        let store = filled();
        let moved = |day| {
            let change = Change::MoveWorkout {
                id: on(&store, self::day(4)).id,
                day,
            };
            let preview = try_change(&store, &edit(self::day(-1)), LAST, change).unwrap();
            let mut workouts = preview.workouts.iter();
            let workout = workouts.find(|workout| workout.is_proposed).unwrap();
            preview.is_pictured(workout)
        };
        assert_eq!([day(3), day(7)].map(moved), [true, false]);
    }

    #[test]
    fn a_change_touches_neither_own_entries_nor_days_until_today() {
        let store = filled();
        let own = add_workout(
            &store,
            WorkoutDraft {
                minutes: Some(20),
                ..crate::fixture::workout(day(4), Kind::Run)
            },
        );
        let today = day(2);
        let less = Change::ResizeWeek {
            day: today,
            size: WeekSize::Less,
            minutes: Some(120),
        };
        let before = both(&store);
        make_change(&store, &edit(today), LAST, less, "it").unwrap();
        let after = both(&store);
        // Tuesday and today, and the next week.
        assert_eq!(after[..2], before[..2]);
        assert_eq!(after[after.len() - 6..], before[before.len() - 6..]);
        assert_eq!(on(&store, day(4)).id, own);
        assert_ne!(after, before);
    }

    #[test]
    fn the_time_that_is_done_is_not_what_a_week_without_times_has() {
        let store = store();
        let usual = |distance| Change::SaveTypicalWeek {
            id: None,
            draft: TypicalWeekDraft {
                name: "Build".to_owned(),
                workouts: vec![crate::TypicalWorkout {
                    minutes: None,
                    distance: Some(distance),
                    ..crate::fixture::typical(jiff::civil::Weekday::Friday, Kind::Run, 0, 0, 0)
                }],
            },
        };
        make_change(&store, &edit(MONDAY), LAST, usual(12_000), "it").unwrap();
        publish(&store, &done(1, MONDAY, "running", 30, 5000));
        let friday = crate::fixture::workouts(&store, MONDAY).remove(0);
        for (minutes, expected) in [
            (None, (Number::WeekDistance, 17_000, 19_000)),
            // Its time makes the week whole, but before it was not.
            (Some(80), (Number::WeekDistance, 17_000, 19_000)),
        ] {
            let draft = WorkoutDraft {
                distance: Some(14_000),
                minutes,
                ..friday.draft.clone()
            };
            let change = Change::SaveWorkout {
                id: Some(friday.id.clone()),
                start: None,
                draft,
            };
            let preview = try_change(&store, &edit(day(1)), LAST, change).unwrap();
            let change = preview.size_change(&preview.weeks[0]).unwrap();
            let sides = (change.before.unwrap(), change.after.unwrap());
            assert_eq!((change.number, sides.0, sides.1), expected);
        }
    }

    #[test]
    fn a_preview_says_at_least_or_nothing_while_a_run_has_no_time() {
        let store = store();
        add_weeks(&store, &[MONDAY]);
        let run = |offset, minutes, distance| WorkoutDraft {
            minutes,
            distance,
            ..crate::fixture::workout(day(offset), Kind::Run)
        };
        let last = add_workout(&store, run(4, Some(120), None));
        let first = add_workout(&store, run(2, Some(60), None));
        let preview = |id: &str, draft| {
            let change = Change::SaveWorkout {
                id: Some(id.to_owned()),
                start: None,
                draft,
            };
            try_change(&store, &edit(MONDAY), LAST, change).unwrap()
        };
        let change = |preview: &Preview| preview.size_change(&preview.weeks[0]);
        let shorter = change(&preview(&first, run(2, Some(30), None))).unwrap();
        assert_eq!((shorter.before, shorter.after), (Some(180), Some(150)));
        let by_km = preview(&last, run(4, None, Some(20_000)));
        assert_eq!(change(&by_km), None);
        let after = by_km.weeks[0].after.as_ref().unwrap().on_foot().unwrap();
        assert_eq!((after.amount, after.is_least), (60, true));

        // 30 min are done, two runs have only km, and the race takes 2 h.
        for (id, offset) in [(&first, 2), (&last, 4)] {
            crate::save_workout(&store, id, 1, None, run(offset, None, Some(9000))).unwrap();
        }
        publish(&store, &done(1, MONDAY, "running", 30, 5000));
        let race = Change::SaveDate {
            id: None,
            draft: DateDraft {
                minutes: Some(120),
                ..date_of(DateKind::Race, day(6))
            },
        };
        let with_race = try_change(&store, &edit(day(1)), LAST, race).unwrap();
        let after = with_race.weeks[0]
            .after
            .as_ref()
            .unwrap()
            .on_foot()
            .unwrap();
        assert_eq!((after.amount, after.is_least), (150, true));
    }

    #[test]
    fn a_missed_workout_can_be_marked_and_that_undone() {
        let store = filled();
        metric::set_complete(
            store.conn(),
            hugin_store::activity::COMPLETE,
            day(-7)..day(2),
        )
        .unwrap();
        let outcome = || {
            let mut days = week_actual(&store, MONDAY, day(3)).unwrap().days;
            let WorkoutActual { outcome, .. } = days.remove(1).workouts.remove(0);
            outcome.unwrap()
        };
        assert_eq!(outcome(), Outcome::NotDone);
        let mark = Change::CorrectWorkout {
            id: on(&store, day(1)).id,
            correction: Correction::Mark,
        };
        let id = make_change(&store, &edit(day(3)), LAST, mark, "it")
            .unwrap()
            .unwrap();
        assert!(matches!(outcome(), Outcome::Done { .. }));
        assert!(undo_change(&store, 2, day(3), &id).unwrap());
        assert_eq!(outcome(), Outcome::NotDone);
        assert!(!undo_change(&store, 2, day(3), &id).unwrap(), "only once");
    }

    #[test]
    fn undoing_a_refit_keeps_what_was_chosen_before() {
        let store = filled();
        let today = day(-1);
        let make = |change| {
            make_change(&store, &edit(today), LAST, change, "it")
                .unwrap()
                .unwrap()
        };
        let id = on(&store, day(1)).id;
        let skipped = make(Change::SkipWorkout(id.clone()));
        let mut usual = crate::typical_weeks(&store).unwrap().remove(0);
        usual.draft.workouts[0].weekday = jiff::civil::Weekday::Monday;
        let refit = make(Change::SaveTypicalWeek {
            id: Some(usual.id),
            draft: usual.draft,
        });
        let state = || {
            columns(&store, MONDAY, today)
                .into_iter()
                .flat_map(|c| c.parts)
                .find(|part| part.workout.as_ref() == Some(&id))
                .unwrap()
                .state
        };
        assert_eq!(
            (on(&store, MONDAY).id, state()),
            (id.clone(), crate::PartState::Skipped)
        );
        assert!(undo_change(&store, 2, today, &refit).unwrap());
        assert_eq!(
            (on(&store, day(1)).id, state()),
            (id.clone(), crate::PartState::Skipped)
        );
        assert!(undo_change(&store, 2, today, &skipped).unwrap());
        assert_eq!(state(), crate::PartState::Planned);
    }

    #[test]
    fn a_choice_can_be_undone_until_its_day_is_done_or_over() {
        for change in [Change::MakeEasier, Change::SkipWorkout] {
            let store = filled();
            let id = on(&store, day(2)).id;
            let undo = make_change(&store, &edit(day(2)), LAST, change(id), "it")
                .unwrap()
                .unwrap();
            assert!(!undo_change(&store, 2, day(3), &undo).unwrap());
            assert_eq!(last_id(&store, day(3)), None);
            assert_eq!(last_id(&store, day(2)), Some(undo.clone()));
        }
        let store = filled();
        let eased = Change::MakeEasier(on(&store, day(2)).id);
        let undo = make_change(&store, &edit(day(2)), LAST, eased, "it")
            .unwrap()
            .unwrap();
        publish(&store, &done(1, day(2), "running", 60, 9000));
        assert!(!undo_change(&store, 2, day(2), &undo).unwrap());
        // A run in spite of the skip then counts for it.
        let store = filled();
        let hard = on(&store, day(2)).id;
        let undo = make_change(&store, &edit(day(2)), LAST, Change::SkipWorkout(hard), "it")
            .unwrap()
            .unwrap();
        publish(&store, &done(1, day(2), "running", 60, 9000));
        let outcome = || {
            let mut days = week_actual(&store, MONDAY, day(2)).unwrap().days;
            days.remove(2).workouts.remove(0).outcome
        };
        assert_eq!(outcome(), Some(Outcome::Skipped));
        assert!(undo_change(&store, 2, day(2), &undo).unwrap());
        assert!(matches!(outcome(), Some(Outcome::Done { .. })));
    }

    #[test]
    fn undoing_leaves_the_size_of_a_day_that_is_over() {
        let store = filled();
        let complete = |until| {
            metric::set_complete(
                store.conn(),
                hugin_store::activity::COMPLETE,
                day(-7)..until,
            )
            .unwrap()
        };
        complete(day(2));
        crate::adapt(&store, day(2), LAST).unwrap();
        let friday = || {
            let id = on(&store, day(4)).id;
            crate::workout(&store, &id).unwrap().unwrap().draft.minutes
        };
        assert!(friday() > Some(60));
        let mark = Change::CorrectWorkout {
            id: on(&store, day(1)).id,
            correction: Correction::Mark,
        };
        let id = make_change(&store, &edit(day(2)), LAST, mark, "it")
            .unwrap()
            .unwrap();
        assert_eq!(friday(), Some(60));
        assert!(undo_change(&store, 2, day(5), &id).unwrap());
        assert_eq!(friday(), Some(60));
    }

    #[test]
    fn there_is_never_a_second_usual_week() {
        let store = filled();
        let mut usual = crate::typical_weeks(&store).unwrap().remove(0);
        let today = day(-1);
        let delete = Change::DeleteTypicalWeek(usual.id);
        let deleted = make_change(&store, &edit(today), LAST, delete, "it")
            .unwrap()
            .unwrap();
        usual
            .draft
            .workouts
            .iter_mut()
            .for_each(|workout| workout.id = None);
        let new = Change::SaveTypicalWeek {
            id: None,
            draft: usual.draft,
        };
        make_change(&store, &edit(today), LAST, new, "it").unwrap();
        assert!(!undo_change(&store, 2, today, &deleted).unwrap());
    }

    #[test]
    fn a_change_can_be_undone_until_what_it_touched_changes_again() {
        let store = filled();
        let today = day(-1);
        let make = |change| make_change(&store, &edit(today), LAST, change, "it").unwrap();
        let easy = on(&store, day(1)).id;
        let first = make(Change::MakeEasier(easy.clone())).unwrap();
        let elsewhere = make(Change::SkipWorkout(on(&store, day(9)).id)).unwrap();
        assert_eq!(last_id(&store, today), Some(elsewhere.clone()));
        assert!(undo_change(&store, 2, today, &first).unwrap());
        let first = make(Change::MakeEasier(easy.clone())).unwrap();
        let second = make(Change::MakeEasier(easy.clone())).unwrap();
        assert!(!undo_change(&store, 2, today, &first).unwrap());
        assert!(undo_change(&store, 2, today, &second).unwrap());
        assert!(undo_change(&store, 2, today, &elsewhere).unwrap());
        // Nothing changes, so there is nothing to undo.
        let week = crate::WeekDraft {
            source: Source::Other("Build".to_owned()),
            ..build(260)
        };
        let same = Change::SaveWeek {
            day: MONDAY,
            draft: week,
        };
        assert_eq!(make(same), None);
        // Once it is done, it is done.
        let eased = make(Change::MakeEasier(easy)).unwrap();
        publish(&store, &done(1, day(1), "running", 30, 5000));
        assert!(!undo_change(&store, 2, day(1), &eased).unwrap());
    }
}
