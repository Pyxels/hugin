//! A week of eating against the targets, and the weight on the same days.

use hugin_store::Store;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::balance;
use crate::days::{self, Counted, Mark};
use crate::expenditure::monday;
use crate::pace::hundredths;
use crate::plan::{self, TargetError};
use crate::weight::{self, Trend};

/// The room above and below the weights of a week, in kg.
const ROOM: f64 = 0.1;

#[derive(Debug, Clone, PartialEq)]
pub struct Week {
    /// From Monday on.
    pub days: [Day; 7],
    /// The mean kcal of the finished days that count. None if there are none.
    pub eaten: Option<u32>,
    /// The mean of the targets of the same days. None if one of them has none.
    pub target: Option<u32>,
    pub counted: u32,
    /// The days before today, counted or left out.
    pub finished: u32,
    /// None without a weigh-in up to its end.
    pub weight: Option<Weight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Counted,
    /// Not finished yet, so it is not in the averages.
    Today,
    NotLogged,
    /// Marked as incomplete.
    LeftOut,
    Future,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub day: Date,
    pub state: State,
    pub eaten: f64,
    /// Its own one, with what a higher day or the training changes.
    pub target: Option<u32>,
    /// The kcal of it for training, below 0 for fewer.
    pub training: i32,
    pub column: Column,
}

/// The parts of a column from its foot on, of the height of the chart.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Column {
    pub eaten: f64,
    /// Beyond the target.
    pub over: f64,
    /// Where the target is.
    pub target: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Weight {
    /// By day from Monday on.
    pub weigh_ins: [Option<f64>; 7],
    /// None before the first weigh-in and for days to come.
    pub trend: [Option<f64>; 7],
    /// The line of the goal of that Monday from its trend on: its two ends.
    pub goal: Option<(f64, f64)>,
    /// The latest of the trend.
    pub kg: f64,
    /// Since the Sunday before, to 0.01 kg. None without a trend there or a weigh-in since.
    pub change: Option<f64>,
    /// What its scale runs between.
    pub low: f64,
    pub high: f64,
}

/// The Mondays of the weeks there are, up to this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weeks {
    /// Of the first week with food or a weigh-in, else this one.
    pub first: Date,
    /// The one to open with: on Mondays that of the week before, if it has anything.
    pub opening: Date,
}

pub fn weeks(store: &Store, today: Date) -> Result<Weeks, TargetError> {
    let this = monday(today);
    let first = first_day(&Counted::load(store)?, &weight::entries(store)?);
    let first = first.map_or(this, monday).min(this);
    Ok(Weeks {
        first,
        opening: monday(today.saturating_sub(1.days())).max(first),
    })
}

/// The first day with food or a weigh-in.
fn first_day(food: &Counted, weights: &[weight::Entry]) -> Option<Date> {
    let days = [food.first_logged, weights.first().map(|entry| entry.day)];
    days.into_iter().flatten().min()
}

/// The week from `start`, a Monday.
pub fn read(store: &Store, start: Date, today: Date) -> Result<Week, TargetError> {
    let start = monday(start);
    let counted = Counted::load(store)?;
    let entries = weight::entries(store)?;
    let mut days = Vec::new();
    for offset in 0..7 {
        days.push(day(
            store,
            &counted,
            start.saturating_add(offset.days()),
            today,
        )?);
    }
    let highest = days
        .iter()
        .flat_map(|day| [day.eaten, day.target.map_or(0.0, f64::from)]);
    let highest = highest.fold(0.0, f64::max);
    for day in days.iter_mut().filter(|_| highest > 0.0) {
        let target = day.target.map(f64::from);
        let within = target.map_or(day.eaten, |target| day.eaten.min(target));
        day.column = Column {
            eaten: within / highest,
            over: (day.eaten - within) / highest,
            target: target.map(|target| target / highest),
        };
    }
    let of_mean: Vec<&Day> = days
        .iter()
        .filter(|day| day.state == State::Counted)
        .collect();
    let mean = |kcal: Option<f64>| {
        let days = of_mean.len() as f64;
        kcal.filter(|_| days > 0.0)
            .map(|kcal| (kcal / days).round() as u32)
    };
    let targets = of_mean.iter().map(|day| day.target.map(f64::from));
    Ok(Week {
        eaten: mean(Some(of_mean.iter().map(|day| day.eaten).sum())),
        target: mean(targets.sum()),
        counted: of_mean.len() as u32,
        finished: days.iter().filter(|day| day.day < today).count() as u32,
        weight: weight_of(store, &entries, start, today)?,
        days: std::array::from_fn(|at| days[at].clone()),
    })
}

fn day(store: &Store, counted: &Counted, day: Date, today: Date) -> Result<Day, TargetError> {
    let state = if day > today {
        State::Future
    } else if day == today {
        State::Today
    } else if !counted
        .between(day, day.saturating_add(1.days()))
        .is_empty()
    {
        State::Counted
    } else if days::marked(store, day)? == Some(Mark::Incomplete) {
        State::LeftOut
    } else {
        State::NotLogged
    };
    let target = balance::target(store, day)?;
    Ok(Day {
        day,
        state,
        eaten: days::kcal(store, day)?,
        target: target.map(|target| target.kcal),
        training: target.map_or(0, |target| target.training),
        column: Column::default(),
    })
}

fn weight_of(
    store: &Store,
    entries: &[weight::Entry],
    start: Date,
    today: Date,
) -> Result<Option<Weight>, TargetError> {
    let day = |at: usize| start.saturating_add((at as i32).days());
    let Some(trend) = Trend::of(entries) else {
        return Ok(None);
    };
    let known = |day: Date| (day <= today).then(|| trend.on(day)).flatten();
    let line: [Option<f64>; 7] = std::array::from_fn(|at| known(day(at)));
    let Some(kg) = line.iter().flatten().last().copied() else {
        return Ok(None);
    };
    let weigh_ins: [Option<f64>; 7] = std::array::from_fn(|at| {
        let entry = entries.iter().find(|entry| entry.day == day(at));
        entry.map(|entry| entry.kg)
    });
    let goal = plan::basis(store.conn(), start)?
        .zip(line[0])
        .map(|(basis, from)| {
            let weekly = basis.choice.goal.weekly_kg(from);
            (from, from + weekly * 6.0 / 7.0)
        });
    let shown = weigh_ins.iter().chain(&line).flatten().copied();
    let shown = shown.chain(goal.into_iter().flat_map(|(from, to)| [from, to]));
    let (low, high) = shown.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), kg| {
        (low.min(kg), high.max(kg))
    });
    let before = trend.on(start.saturating_sub(1.days()));
    let before = before.filter(|_| weigh_ins.iter().any(Option::is_some));
    Ok(Some(Weight {
        weigh_ins,
        trend: line,
        goal,
        kg,
        change: before.map(|before| hundredths(kg - before)),
        low: low - ROOM,
        high: high + ROOM,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fixture, day};
    use crate::target::{Choice, Goal};
    use hugin_store::metric;
    use jiff::civil::Weekday;

    fn week(f: &Fixture, start: i32, today: i32) -> Week {
        read(&f.store, day(start), day(today)).unwrap()
    }

    fn states(week: &Week) -> [State; 7] {
        std::array::from_fn(|at| week.days[at].state)
    }

    #[test]
    fn the_averages_are_of_the_same_days() {
        use State::{Counted, Future, LeftOut, NotLogged, Today};
        let f = Fixture::new(2000.0);
        f.weigh(0, 80.0);
        f.choose(
            0,
            Choice {
                higher_days: vec![Weekday::Friday],
                ..Choice::new(Goal::Hold)
            },
        );
        // Friday gets 2400 kcal, the other days 1930.
        f.eat(0, 1900.0);
        f.eat(1, 2100.0);
        f.eat(2, 300.0);
        f.mark(2, Mark::Incomplete);
        f.eat(4, 2600.0);
        f.mark(5, Mark::Fasted);
        f.eat(6, 500.0);
        let week = |today| week(&f, 0, today);
        let ended = week(7);
        assert_eq!(
            states(&ended),
            [
                Counted, Counted, LeftOut, NotLogged, Counted, Counted, Counted
            ]
        );
        // 7100 kcal and targets of 10120 on five days.
        assert_eq!(
            (ended.eaten, ended.target, ended.counted, ended.finished),
            (Some(1420), Some(2024), 5, 7)
        );
        let friday = &ended.days[4];
        assert_eq!(
            (friday.target, friday.column.eaten),
            (Some(2400), 2400.0 / 2600.0)
        );
        assert!((friday.column.over - 200.0 / 2600.0).abs() < 1e-9);
        assert_eq!(ended.days[3].column.eaten, 0.0);

        // Today is on its way and does not count.
        let running = week(4);
        assert_eq!(
            states(&running),
            [Counted, Counted, LeftOut, NotLogged, Today, Future, Future]
        );
        assert_eq!((running.eaten, running.target), (Some(2000), Some(1930)));
        assert_eq!((running.counted, running.finished), (2, 4));
        let first = week(0);
        assert_eq!((first.eaten, first.target, first.counted), (None, None, 0));
    }

    #[test]
    fn a_training_day_counts_with_its_own_target() {
        let f = Fixture::new(2000.0);
        f.weigh(0, 80.0);
        f.choose(0, Choice::new(Goal::Hold));
        let plan = [0.0, 1500.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        for (n, kcal) in plan.into_iter().enumerate() {
            let day = day(n as i32);
            metric::publish(f.store.conn(), day, metric::PLANNED_KCAL, Some(kcal)).unwrap();
        }
        metric::publish(f.store.conn(), day(0), metric::USUAL_KCAL, Some(300.0)).unwrap();
        crate::training::set_follows(&f.store, true, day(0)).unwrap();
        f.eat_daily(0..2, 2000.0);
        let week = week(&f, 0, 2);
        let more = week.days[1].training;
        assert!(more > 0);
        assert_eq!(week.days[1].target, Some(2000 + more as u32));
        assert_eq!(week.target, Some(2000 + more as u32 / 2));
        assert_eq!((week.eaten, week.days[0].training), (Some(2000), 0));
    }

    #[test]
    fn a_day_before_the_first_goal_has_no_target() {
        let f = Fixture::new(2000.0);
        f.weigh(0, 80.0);
        f.eat_daily(0..4, 1000.0);
        f.choose(2, Choice::new(Goal::Hold));
        let week = week(&f, 0, 4);
        assert_eq!((week.eaten, week.target), (Some(1000), None));
        assert_eq!(
            (week.days[1].target, week.days[2].target),
            (None, Some(2000))
        );
        assert_eq!(week.weight.unwrap().goal, None);
    }

    #[test]
    fn the_weight_stands_on_the_same_days() {
        let f = Fixture::new(2000.0);
        f.weigh_daily(3..14, 80.0);
        f.choose(7, Choice::new(Goal::Lose(1.0)));
        f.weigh(10, 70.0);
        let weight = |start, today| week(&f, start, today).weight.unwrap();
        let first = weight(0, 13);
        assert_eq!((first.weigh_ins[2], first.weigh_ins[3]), (None, Some(80.0)));
        assert_eq!(
            (first.trend[2], first.trend[3], first.change),
            (None, Some(80.0), None)
        );
        let second = weight(7, 11);
        // 70 of 80 kg, then back a tenth of the way.
        assert_eq!(second.trend[3], Some(79.0));
        assert!((second.kg - 79.1).abs() < 1e-9);
        assert_eq!((second.trend[5], second.change), (None, Some(-0.9)));
        let (from, to) = second.goal.unwrap();
        assert!((from - 80.0).abs() < 1e-9 && (to - (80.0 - 0.8 * 6.0 / 7.0)).abs() < 1e-9);
        assert_eq!((second.low, second.high), (69.9, 80.1));
        let without = weight(14, 16);
        assert_eq!((without.weigh_ins, without.change), ([None; 7], None));
        assert_eq!(week(&Fixture::empty_store(), 0, 3).weight, None);
    }

    #[test]
    fn it_opens_with_the_week_before_on_mondays() {
        let f = Fixture::empty_store();
        let open = |today| {
            let weeks = weeks(&f.store, day(today)).unwrap();
            (weeks.first, weeks.opening)
        };
        let this = (day(7), day(7));
        assert_eq!([open(7), open(9)], [this, this]);
        f.eat(7, 100.0);
        assert_eq!(open(7), this);
        f.eat(3, 100.0);
        assert_eq!(
            [open(7), open(8), open(13), open(14)],
            [0, 7, 7, 7].map(|opening| (day(0), day(opening)))
        );
    }
}
