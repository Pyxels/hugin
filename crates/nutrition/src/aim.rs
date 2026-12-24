//! Another goal that someone proposes and the user accepts: checked and made like the user's own,
//! and taken back.

use hugin_store::Store;
use jiff::civil::{Date, Weekday};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::expenditure;
use crate::plan::{self, TargetError};
use crate::target::{Basis, Choice, Goal, Limit};

/// What another goal leads to.
#[derive(Debug, Clone, PartialEq)]
pub struct Aim {
    /// None without a goal so far.
    pub before: Option<Aimed>,
    pub after: Aimed,
    /// Why the target is not what the goal asks for.
    pub limit: Option<Limit>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aimed {
    pub goal: Goal,
    /// The mean of the week.
    pub kcal: u32,
    /// The change this leads to, below 0 for a loss.
    pub weekly_kg: f64,
}

impl Aimed {
    /// In percent of the weight a week, below 0 to lose.
    pub fn weekly_percent(&self) -> f64 {
        self.goal.signed_percent()
    }
}

impl Aim {
    /// For [`Aim::read`].
    pub fn json(&self) -> String {
        let aimed = |aimed: &Aimed| {
            json!({
                "weekly_percent": aimed.weekly_percent(),
                "kcal": aimed.kcal,
                "weekly_kg": aimed.weekly_kg,
            })
        };
        let limit = self.limit.map(|limit| match limit {
            Limit::WeeklyLoss => "weekly_loss",
            Limit::Share => "share",
            Limit::Floor => "floor",
        });
        json!({
            "before": self.before.as_ref().map(aimed),
            "after": aimed(&self.after),
            "limit": limit,
        })
        .to_string()
    }

    /// None if it is not from [`Aim::json`].
    pub fn read(json: &str) -> Option<Self> {
        let aim: Value = serde_json::from_str(json).ok()?;
        let aimed = |aimed: &Value| {
            Some(Aimed {
                goal: Goal::from_signed_percent(aimed["weekly_percent"].as_f64()?),
                kcal: u32::try_from(aimed["kcal"].as_u64()?).ok()?,
                weekly_kg: aimed["weekly_kg"].as_f64()?,
            })
        };
        Some(Self {
            before: aimed(&aim["before"]),
            after: aimed(&aim["after"])?,
            limit: match aim["limit"].as_str() {
                Some("weekly_loss") => Some(Limit::WeeklyLoss),
                Some("share") => Some(Limit::Share),
                Some("floor") => Some(Limit::Floor),
                _ => None,
            },
        })
    }

    /// What it changes as it is now.
    pub fn basis(&self) -> String {
        let percent = self
            .before
            .map(|before| before.weekly_percent().to_string());
        percent.unwrap_or_default()
    }
}

/// The weekly percent that someone asks for in words, or what is wrong with them.
pub fn read(action: &str, values: &[(String, String)]) -> Result<f64, String> {
    let [(field, value)] = values else {
        return Err("a calorie_goal has the one field weekly_percent".to_owned());
    };
    if action != "change" || field != "weekly_percent" {
        return Err("of a calorie_goal only weekly_percent can change".to_owned());
    }
    let percent = value.trim().parse();
    percent.map_err(|_| format!("\"{value}\" is no number"))
}

/// What the choice of today would lead to with another goal, in percent of the weight a week, below
/// 0 to lose. Everything else stays as it was chosen. None if it is the goal already.
pub fn aim(store: &Store, today: Date, weekly_percent: f64) -> Result<Option<Aim>, TargetError> {
    let (choice, before) = choice(store, today, weekly_percent)?;
    let outlook = |choice: Choice| -> Result<_, TargetError> {
        let goal = choice.goal;
        let outlook = plan::preview(store, today, choice)?;
        let aimed = Aimed {
            goal,
            kcal: outlook.mean.kcal,
            weekly_kg: outlook.weekly_kg,
        };
        Ok((aimed, outlook.limit))
    };
    let (after, limit) = outlook(choice)?;
    let before = before.map(|basis| outlook(basis.choice)).transpose()?;
    let before = before.map(|(before, _)| before);
    let is_new = before.is_none_or(|before| before.goal != after.goal);
    Ok(is_new.then_some(Aim {
        before,
        after,
        limit,
    }))
}

fn choice(
    store: &Store,
    today: Date,
    weekly_percent: f64,
) -> Result<(Choice, Option<Basis>), TargetError> {
    if weekly_percent.is_nan() {
        return Err(TargetError::OutOfRange);
    }
    let goal = Goal::from_signed_percent(weekly_percent);
    let before = plan::basis(store.conn(), today)?;
    let choice = before.as_ref().map(|basis| basis.choice.clone());
    let choice = Choice {
        goal,
        ..choice.unwrap_or(Choice::new(goal))
    };
    Ok((choice, before))
}

/// Sets the goal from `today` on. Returns what [`take_back`] needs.
pub fn accept(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    today: Date,
    weekly_percent: f64,
) -> Result<String, TargetError> {
    let (choice, before) = choice(store, today, weekly_percent)?;
    let tx = store.transaction()?;
    let is_first = expenditure::latest(&tx, today)?.is_none();
    plan::choose(store, new_id, now, today, choice)?;
    let after = plan::basis(&tx, today)?;
    tx.commit()?;
    let undo = json!({
        "from": today.to_string(),
        "before": before.as_ref().map(numbers),
        "after": after.as_ref().map(numbers),
        // When it wrote the first expenditure too.
        "expenditure_at": is_first.then_some(now),
    });
    Ok(undo.to_string())
}

/// Gives the target back that was there before an accepted goal, from `today` on. False if that is
/// not possible: the target was changed again since, or there was none and days have passed with it.
pub fn take_back(
    store: &Store,
    new_id: Uuid,
    now: i64,
    today: Date,
    undo: &str,
) -> Result<bool, TargetError> {
    let tx = store.transaction()?;
    let Some(before) = before(store, today, undo)? else {
        return Ok(false);
    };
    match before {
        Some(basis) => plan::write(&tx, new_id, now, today, &basis)?,
        None => {
            plan::remove(&tx, now, today)?;
            let undo: Value = serde_json::from_str(undo).unwrap_or_default();
            if let Some(at) = undo["expenditure_at"].as_i64() {
                expenditure::remove_unchanged(&tx, now, today, at)?;
            }
        }
    }
    tx.commit()?;
    Ok(true)
}

pub fn can_take_back(store: &Store, today: Date, undo: &str) -> Result<bool, TargetError> {
    Ok(before(store, today, undo)?.is_some())
}

/// The target to go back to, if that is possible.
fn before(store: &Store, today: Date, undo: &str) -> Result<Option<Option<Basis>>, TargetError> {
    let undo: Value = serde_json::from_str(undo).unwrap_or_default();
    let current = plan::basis(store.conn(), today)?;
    let Some(after) = basis(&undo["after"]).filter(|after| Some(after) == current.as_ref()) else {
        return Ok(None);
    };
    drop(after);
    let is_of_today = undo["from"].as_str() == Some(&*today.to_string());
    Ok(match basis(&undo["before"]) {
        Some(before) => Some(Some(before)),
        None => is_of_today.then_some(None),
    })
}

fn numbers(basis: &Basis) -> Value {
    let choice = &basis.choice;
    let days = choice.higher_days.iter();
    let days: Vec<_> = days.map(|day| day.to_monday_one_offset()).collect();
    json!({
        "weekly_percent": choice.goal.signed_percent(),
        "floor": choice.floor,
        "protein_per_kg": choice.protein_per_kg,
        "fat_percent": choice.fat_percent,
        "higher_days": days,
        "higher_percent": choice.higher_percent,
        "expenditure": basis.expenditure,
        "kg": basis.kg,
    })
}

fn basis(numbers: &Value) -> Option<Basis> {
    let whole = |field: &str| u32::try_from(numbers[field].as_u64()?).ok();
    let days = numbers["higher_days"].as_array()?.iter();
    let days = days.map(|day| {
        let day = i8::try_from(day.as_i64()?).ok()?;
        Weekday::from_monday_one_offset(day).ok()
    });
    Some(Basis {
        choice: Choice {
            goal: Goal::from_signed_percent(numbers["weekly_percent"].as_f64()?),
            floor: whole("floor")?,
            protein_per_kg: numbers["protein_per_kg"].as_f64()?,
            fat_percent: whole("fat_percent")?,
            higher_days: days.collect::<Option<_>>()?,
            higher_percent: whole("higher_percent")?,
        },
        expenditure: numbers["expenditure"].as_f64()?,
        kg: numbers["kg"].as_f64()?,
    })
}

/// What is wrong with a proposed goal, in words. None if something else failed.
pub fn problem(error: &TargetError) -> Option<String> {
    match error {
        TargetError::OutOfRange => Some(format!(
            "it can be to lose {} to {} %, to hold with 0, or to gain {} to {} % of the weight a week",
            Goal::LOSE.start(),
            Goal::LOSE.end(),
            Goal::GAIN.start(),
            Goal::GAIN.end()
        )),
        TargetError::NoWeight | TargetError::NoExpenditure => Some(error.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day};

    fn accepted(f: &Fixture, n: i32, percent: f64) -> String {
        super::accept(&f.store, Uuid::now_v7, 1, day(n), percent).unwrap()
    }

    fn kcal(f: &Fixture, n: i32) -> Option<u32> {
        let target = plan::day(&f.store, day(n)).unwrap();
        target.map(|day| day.target.kcal)
    }

    fn back(f: &Fixture, n: i32, undo: &str) -> bool {
        let can = can_take_back(&f.store, day(n), undo).unwrap();
        assert_eq!(
            take_back(&f.store, Uuid::now_v7(), 2, day(n), undo).unwrap(),
            can
        );
        can
    }

    #[test]
    fn a_goal_is_tried_accepted_and_taken_back() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        let mut choice = Choice::new(Goal::Lose(0.5));
        choice.higher_days = vec![Weekday::Saturday];
        choice.fat_percent = 35;
        f.choose(0, choice.clone());
        let aim = aim(&f.store, day(3), 0.0).unwrap().unwrap();
        assert_eq!(aim.before.unwrap().kcal, 1960);
        assert_eq!((aim.after.kcal, aim.after.weekly_kg), (2400, 0.0));
        assert_eq!(Aim::read(&aim.json()), Some(aim));
        assert!(super::aim(&f.store, day(3), -0.5).unwrap().is_none());

        let undo = accepted(&f, 3, 0.0);
        let new = plan::basis(f.store.conn(), day(3)).unwrap().unwrap().choice;
        assert_eq!((new.goal, new.fat_percent), (Goal::Hold, 35));
        // The past keeps its target either way.
        let before = kcal(&f, 2);
        assert!(back(&f, 5, &undo));
        assert_eq!(kcal(&f, 2), before);
        assert_ne!(kcal(&f, 4), before);
        assert_eq!(kcal(&f, 8), before);
        assert!(!back(&f, 5, &undo));

        // Changed again since, also only its macros.
        let undo = accepted(&f, 6, -0.25);
        f.choose(6, Choice::new(Goal::Lose(0.25)));
        assert!(!back(&f, 6, &undo));
    }

    #[test]
    fn a_first_goal_can_be_taken_back_on_its_day() {
        let f = Fixture::new(2400.0);
        let error = aim(&f.store, day(0), -0.5).unwrap_err();
        assert!(problem(&error).unwrap().contains("weight"));
        f.weigh(0, 80.0);
        assert!(
            aim(&f.store, day(0), -0.5)
                .unwrap()
                .unwrap()
                .before
                .is_none()
        );
        let undo = accepted(&f, 0, -0.5);
        assert!(!back(&f, 1, &undo));
        assert!(back(&f, 0, &undo));
        assert_eq!(kcal(&f, 0), None);
    }

    #[test]
    fn the_expenditure_of_a_first_goal_goes_with_it() {
        let f = Fixture::empty_store();
        let conn = f.store.conn();
        let key = hugin_store::metric::TOTAL_KCAL;
        for n in -28..0 {
            hugin_store::metric::publish(conn, day(n), key, Some(2400.0)).unwrap();
        }
        hugin_store::metric::set_complete(conn, key, day(-28)..day(0)).unwrap();
        f.weigh(0, 80.0);
        let latest = || expenditure::latest(conn, day(0)).unwrap().map(|e| e.kcal);
        let undo = accepted(&f, 0, -0.5);
        assert_eq!(latest(), Some(2400.0));
        assert!(back(&f, 0, &undo));
        assert_eq!(latest(), None);

        // One typed since stays, also the same.
        let undo = accepted(&f, 0, -0.5);
        plan::set_expenditure(&f.store, Uuid::now_v7, 3, day(0), 2400.0).unwrap();
        assert!(back(&f, 0, &undo));
        assert_eq!(latest(), Some(2400.0));
    }

    #[test]
    fn a_goal_beyond_the_limits_is_none() {
        let f = Fixture::new(2400.0);
        f.weigh(0, 80.0);
        let field = |name: &str, value: &str| vec![(name.to_owned(), value.to_owned())];
        assert_eq!(read("change", &field("weekly_percent", "-0.5")), Ok(-0.5));
        for (action, values) in [
            ("delete", field("weekly_percent", "0")),
            ("change", field("floor", "1200")),
            ("change", field("weekly_percent", "a lot")),
            ("change", Vec::new()),
        ] {
            assert!(read(action, &values).is_err());
        }
        for percent in [-1.5, -0.1, 0.05, 0.8, f64::NAN, f64::NEG_INFINITY] {
            let error = aim(&f.store, day(0), percent).unwrap_err();
            assert!(
                problem(&error).unwrap().contains("0.25 to 1 %"),
                "{percent}"
            );
            assert!(super::accept(&f.store, Uuid::now_v7, 1, day(0), percent).is_err());
        }
        assert_eq!(kcal(&f, 0), None);
    }
}
