//! What a target follows from: the calories, the macros and the higher days.

use std::ops::RangeInclusive;

use jiff::civil::Weekday;

use crate::food;

/// What a kilogram more or less a week is in kcal a day: 7700 / 7.
pub(crate) const KCAL_PER_WEEKLY_KG: f64 = 1100.0;

/// The largest loss aimed at, in kg a week.
const MOST_LOSS: f64 = 1.0;

/// The least share of the expenditure a target is.
const LEAST_SHARE: f64 = 0.75;

/// The most a day gets for training, as a share of its target.
const MOST_FOR_TRAINING: f64 = 0.5;

/// In g per kg of trend weight.
const LEAST_FAT: f64 = 0.6;

const MOST_HIGHER_DAYS: usize = 3;

/// The number of a [`Choice`] that a button steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    WeeklyPercent,
    Floor,
    ProteinPerKg,
    FatPercent,
    HigherPercent,
}

/// The weekly change aimed at, in percent of the trend weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    Lose(f64),
    Hold,
    Gain(f64),
}

impl Goal {
    pub const LOSE: RangeInclusive<f64> = 0.25..=1.0;
    pub const GAIN: RangeInclusive<f64> = 0.1..=0.5;

    /// To lose or gain at the default rate.
    pub const LOSE_DEFAULT: Self = Self::Lose(0.5);
    pub const GAIN_DEFAULT: Self = Self::Gain(0.25);

    fn is_valid(self) -> bool {
        match self {
            Self::Lose(percent) => Self::LOSE.contains(&percent),
            Self::Hold => true,
            Self::Gain(percent) => Self::GAIN.contains(&percent),
        }
    }

    /// Below 0 to lose.
    pub(crate) fn signed_percent(self) -> f64 {
        match self {
            Self::Lose(percent) => -percent,
            Self::Hold => 0.0,
            Self::Gain(percent) => percent,
        }
    }

    /// In kg a week for a weight of `kg`, below 0 to lose.
    pub(crate) fn weekly_kg(self, kg: f64) -> f64 {
        kg * self.signed_percent() / 100.0
    }

    /// What Hugin aims for, which is no faster a loss than fits.
    pub(crate) fn aimed_kg(self, kg: f64) -> f64 {
        self.weekly_kg(kg).max(-MOST_LOSS)
    }

    /// The next rate up or down.
    fn stepped(self, up: bool) -> Option<Self> {
        match self {
            Self::Lose(percent) => step(percent, 20.0, up, &Self::LOSE).map(Self::Lose),
            Self::Hold => None,
            Self::Gain(percent) => step(percent, 20.0, up, &Self::GAIN).map(Self::Gain),
        }
    }

    pub(crate) fn from_signed_percent(percent: f64) -> Self {
        if percent < 0.0 {
            Self::Lose(-percent)
        } else if percent > 0.0 {
            Self::Gain(percent)
        } else {
            Self::Hold
        }
    }
}

/// What the user chose.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub goal: Goal,
    /// No day's target is below it, in kcal.
    pub floor: u32,
    pub protein_per_kg: f64,
    pub fat_percent: u32,
    /// Those that get more, from Monday on. None of them turns higher days off.
    pub higher_days: Vec<Weekday>,
    /// How much more they get.
    pub higher_percent: u32,
}

impl Choice {
    pub const FLOOR: RangeInclusive<u32> = 1200..=1500;
    pub const PROTEIN_PER_KG: RangeInclusive<f64> = 1.2..=2.2;
    pub const FAT_PERCENT: RangeInclusive<u32> = 20..=50;
    pub const HIGHER_PERCENT: RangeInclusive<u32> = 5..=50;

    /// With the defaults for everything but the goal.
    pub fn new(goal: Goal) -> Self {
        Self {
            goal,
            floor: 1500,
            protein_per_kg: 1.8,
            fat_percent: 30,
            higher_days: Vec::new(),
            higher_percent: 20,
        }
    }

    /// With the next value up or down of a number, None past its last one.
    pub fn stepped(&self, number: Number, up: bool) -> Option<Self> {
        let whole = |value: u32, per_one: f64, range: &RangeInclusive<u32>| {
            let range = f64::from(*range.start())..=f64::from(*range.end());
            step(f64::from(value), per_one, up, &range).map(|value| value.round() as u32)
        };
        let mut next = self.clone();
        match number {
            Number::WeeklyPercent => next.goal = self.goal.stepped(up)?,
            Number::Floor => next.floor = whole(self.floor, 0.02, &Self::FLOOR)?,
            Number::ProteinPerKg => {
                next.protein_per_kg = step(self.protein_per_kg, 10.0, up, &Self::PROTEIN_PER_KG)?;
            }
            Number::FatPercent => {
                next.fat_percent = whole(self.fat_percent, 1.0, &Self::FAT_PERCENT)?;
            }
            Number::HigherPercent => {
                next.higher_percent = whole(self.higher_percent, 0.2, &Self::HIGHER_PERCENT)?;
            }
        }
        Some(next)
    }

    /// With `day` as a higher day, or without it if it is one. None if there are too many.
    pub fn toggled(&self, day: Weekday) -> Option<Self> {
        let mut next = self.clone();
        next.higher_days.retain(|other| *other != day);
        if next.higher_days.len() == self.higher_days.len() {
            next.higher_days.push(day);
            next.higher_days
                .sort_by_key(|day| day.to_monday_zero_offset());
        }
        (next.higher_days.len() <= MOST_HIGHER_DAYS).then_some(next)
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.goal.is_valid()
            && Self::FLOOR.contains(&self.floor)
            && self.floor.is_multiple_of(10)
            && Self::PROTEIN_PER_KG.contains(&self.protein_per_kg)
            && Self::FAT_PERCENT.contains(&self.fat_percent)
            && self.higher_days.len() <= MOST_HIGHER_DAYS
            && Self::HIGHER_PERCENT.contains(&self.higher_percent)
    }
}

/// Why a target is not what the goal asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// At most 1 kg a week is lost.
    WeeklyLoss,
    /// At most 25 % below the expenditure.
    Share,
    Floor,
}

impl Limit {
    /// How it is stored.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::WeeklyLoss => "weekly_loss",
            Self::Share => "share",
            Self::Floor => "floor",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let mut all = [Self::WeeklyLoss, Self::Share, Self::Floor].into_iter();
        all.find(|limit| limit.name() == name)
    }
}

/// The target of one day, in kcal and g.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub kcal: u32,
    pub protein: u32,
    pub carbs: u32,
    pub fat: u32,
    pub is_higher: bool,
    /// How many of the kcal are for training, below 0 when they are fewer than without it.
    pub training: i32,
}

impl Target {
    /// The parts of the bar of protein, carbs and fat.
    pub fn shares(&self) -> [f64; 3] {
        let [protein, carbs, fat] = [self.protein, self.carbs, self.fat].map(f64::from);
        food::energy_shares(protein, carbs, fat)
    }
}

/// A target, as what it was decided with.
#[derive(Debug, Clone, PartialEq)]
pub struct Basis {
    pub choice: Choice,
    pub expenditure: f64,
    /// The trend weight.
    pub kg: f64,
}

/// The protein and the fat in g that were chosen, each only if it does not fit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GivenUp {
    pub protein: Option<u32>,
    pub fat: Option<(u32, FatReason)>,
}

/// Why the fat is not what was chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FatReason {
    /// It is more: the least for the weight.
    Least,
    /// It is more, but the calories do not allow the least for the weight.
    BelowLeast,
    /// The calories do not allow more.
    Calories,
}

impl Basis {
    /// The mean of the week, and the limit that decided it.
    pub fn kcal(&self) -> (u32, Option<Limit>) {
        let change = self.choice.goal.weekly_kg(self.kg);
        let aimed = self.choice.goal.aimed_kg(self.kg);
        let wanted = tens(self.expenditure + aimed * KCAL_PER_WEEKLY_KG);
        let share = self.least_share();
        let floor = f64::from(self.choice.floor);
        let limit = if wanted < floor && share <= floor {
            Some(Limit::Floor)
        } else if wanted < share {
            Some(Limit::Share)
        } else if change < -MOST_LOSS {
            Some(Limit::WeeklyLoss)
        } else {
            None
        };
        (wanted.max(share).max(floor) as u32, limit)
    }

    /// The least kcal by the expenditure.
    fn least_share(&self) -> f64 {
        (self.expenditure * LEAST_SHARE / 10.0).ceil() * 10.0
    }

    /// How much more the higher days get, in whole percent: less than chosen if the other days
    /// would go below the floor.
    pub fn higher_percent(&self) -> u32 {
        let (kcal, _) = self.kcal();
        let higher = self.choice.higher_days.len() as f64;
        if higher == 0.0 {
            return self.choice.higher_percent;
        }
        let floor = f64::from(self.choice.floor);
        let most = (7.0 - floor * (7.0 - higher) / f64::from(kcal)) / higher - 1.0;
        // Without the tiny addition 15 % could come out as 14.999.
        let most = (most * 100.0 + 1e-6).floor() as u32;
        self.choice.higher_percent.min(most)
    }

    pub fn on(&self, day: Weekday) -> Target {
        let mean = f64::from(self.kcal().0);
        let higher = self.choice.higher_days.len() as f64;
        let factor = 1.0 + f64::from(self.higher_percent()) / 100.0;
        let is_higher = self.choice.higher_days.contains(&day);
        let kcal = if higher == 0.0 {
            mean
        } else if is_higher {
            tens(mean * factor)
        } else {
            tens(mean * (7.0 - higher * factor) / (7.0 - higher))
        };
        self.split(kcal, is_higher)
    }

    /// How far training can move the target of a day, in kcal. The low days beside higher ones can be
    /// below the share of the expenditure already. They then give up nothing.
    pub(crate) fn training_range(&self, day: Weekday) -> RangeInclusive<f64> {
        let kcal = f64::from(self.on(day).kcal);
        let least = self.least_share().max(f64::from(self.choice.floor));
        let most = (kcal * MOST_FOR_TRAINING / 10.0).floor() * 10.0;
        (least - kcal).min(0.0)..=most
    }

    /// The target of a day with `training` kcal more or less, from the carbs. If they are too few,
    /// protein gives way first, down to its least, then fat.
    pub(crate) fn with_training(&self, day: Weekday, training: i32) -> Target {
        let target = self.on(day);
        if training == 0 {
            return target;
        }
        let kcal = f64::from(target.kcal.saturating_add_signed(training));
        let [protein, fat] = [target.protein, target.fat].map(f64::from);
        let least_protein = (self.kg * Choice::PROTEIN_PER_KG.start()).round();
        let left = ((kcal - 9.0 * fat) / 4.0).floor();
        let protein = protein.min(left.max(least_protein));
        let fat = fat.min(((kcal - 4.0 * protein) / 9.0).floor().max(0.0));
        let carbs = (kcal - 4.0 * protein - 9.0 * fat) / 4.0;
        Target {
            kcal: kcal as u32,
            protein: protein as u32,
            carbs: carbs.max(0.0).round() as u32,
            fat: fat as u32,
            training,
            ..target
        }
    }

    /// The mean of the week with its macros.
    pub fn mean(&self) -> Target {
        self.split(f64::from(self.kcal().0), false)
    }

    fn split(&self, kcal: f64, is_higher: bool) -> Target {
        let (protein, fat_share) = self.protein_and_fat_share(f64::from(self.kcal().0));
        let protein = protein.min(kcal / 4.0).round();
        // Rounding can take a gram more than there is.
        let fat = ((kcal - 4.0 * protein) * fat_share / 9.0).max(0.0).round();
        let carbs = (kcal - 4.0 * protein - 9.0 * fat) / 4.0;
        Target {
            kcal: kcal as u32,
            protein: protein as u32,
            carbs: carbs.max(0.0).round() as u32,
            fat: fat as u32,
            is_higher,
            training: 0,
        }
    }

    /// What of the chosen macros the mean of the week does not have.
    pub fn given_up(&self) -> GivenUp {
        let mean = self.mean();
        let kcal = f64::from(mean.kcal);
        let protein = (self.kg * self.choice.protein_per_kg).round() as u32;
        let fat = kcal * f64::from(self.choice.fat_percent) / 900.0;
        let fat = fat.round() as u32;
        let left = (kcal - self.protein_and_fat_share(kcal).0 * 4.0) / 9.0;
        let reason = if mean.fat < fat {
            FatReason::Calories
        } else if left + 1e-6 < self.kg * LEAST_FAT {
            FatReason::BelowLeast
        } else {
            FatReason::Least
        };
        GivenUp {
            protein: (protein != mean.protein).then_some(protein),
            // Rounding alone can make a gram.
            fat: (fat.abs_diff(mean.fat) > 1).then_some((fat, reason)),
        }
    }

    /// The protein of every day in g, and which part of the other kcal is fat.
    fn protein_and_fat_share(&self, kcal: f64) -> (f64, f64) {
        let per_gram = self.kg * 4.0;
        let least_protein = per_gram * Choice::PROTEIN_PER_KG.start();
        let fat = kcal * f64::from(self.choice.fat_percent) / 100.0;
        let fat = fat.max(self.kg * LEAST_FAT * 9.0);
        let protein = (per_gram * self.choice.protein_per_kg)
            .min(kcal - fat)
            .max(least_protein)
            .min(kcal);
        let rest = kcal - protein;
        let share = if rest > 0.0 {
            fat.min(rest) / rest
        } else {
            0.0
        };
        (protein / 4.0, share)
    }
}

/// The weekly change in kg that eating `kcal` a day leads to.
pub(crate) fn weekly_kg(kcal: u32, expenditure: f64) -> f64 {
    (f64::from(kcal) - expenditure) / KCAL_PER_WEEKLY_KG
}

/// The next of the values that are 1 / `per_one` apart, None past the last one in `range`.
fn step(value: f64, per_one: f64, up: bool, range: &RangeInclusive<f64>) -> Option<f64> {
    let moved = (value * per_one).round() + if up { 1.0 } else { -1.0 };
    let next = (moved / per_one).clamp(*range.start(), *range.end());
    (if up { next > value } else { next < value }).then_some(next)
}

pub(crate) fn tens(kcal: f64) -> f64 {
    (kcal / 10.0).round() * 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basis(goal: Goal, expenditure: f64, kg: f64) -> Basis {
        Basis {
            choice: Choice::new(goal),
            expenditure,
            kg,
        }
    }

    fn grams(target: Target) -> [u32; 4] {
        [target.kcal, target.protein, target.carbs, target.fat]
    }

    #[test]
    fn a_target_is_the_expenditure_and_the_weekly_change_within_the_limits() {
        let kcal = |goal, expenditure, kg| basis(goal, expenditure, kg).kcal();
        // 0.5 % of 80 kg are 0.4 kg or 440 kcal a day.
        assert_eq!(kcal(Goal::Lose(0.5), 2500.0, 80.0), (2060, None));
        assert_eq!(kcal(Goal::Hold, 2504.0, 80.0), (2500, None));
        assert_eq!(kcal(Goal::Gain(0.25), 2500.0, 80.0), (2720, None));

        // 1 % of 130 kg would be 1.3 kg.
        let most = (3900, Some(Limit::WeeklyLoss));
        assert_eq!(kcal(Goal::Lose(1.0), 5000.0, 130.0), most);
        // 0.8 kg or 880 kcal are more than a quarter of 2404, which leaves 1803.
        let share = (1810, Some(Limit::Share));
        assert_eq!(kcal(Goal::Lose(1.0), 2404.0, 80.0), share);
        let floor = (1500, Some(Limit::Floor));
        assert_eq!(kcal(Goal::Lose(0.5), 1900.0, 80.0), floor);
        // Also for who burns less than that.
        assert_eq!(kcal(Goal::Hold, 1000.0, 20.0), floor);

        let mut lower = basis(Goal::Lose(0.5), 1700.0, 80.0);
        lower.choice.floor = 1200;
        assert_eq!(lower.kcal(), (1280, Some(Limit::Share)));
        lower.expenditure = 1500.0;
        assert_eq!(lower.kcal(), (1200, Some(Limit::Floor)));
    }

    #[test]
    fn macros_that_do_not_fit_take_from_the_protein_then_from_the_fat() {
        let on = |expenditure, kg, protein_per_kg, fat_percent| {
            let mut basis = basis(Goal::Hold, expenditure, kg);
            basis.choice.protein_per_kg = protein_per_kg;
            basis.choice.fat_percent = fat_percent;
            assert_eq!(basis.on(Weekday::Monday), basis.mean());
            (grams(basis.mean()), basis.given_up())
        };
        let given_up = |protein, fat| GivenUp { protein, fat };
        // 1.8 * 80; 30 % are 600 kcal; 2000 - 576 - 67 * 9 = 821 kcal are left.
        assert_eq!(
            on(2000.0, 80.0, 1.8, 30),
            ([2000, 144, 205, 67], given_up(None, None))
        );
        // 30 % would be 50 g, less than 0.6 * 100.
        assert_eq!(
            on(1500.0, 100.0, 1.8, 30),
            (
                [1500, 180, 60, 60],
                given_up(None, Some((50, FatReason::Least)))
            )
        );
        // 0.6 * 130 = 78 g of fat leave 798 kcal, less than 1.8 * 130 = 234 g of protein need.
        assert_eq!(
            on(1500.0, 130.0, 1.8, 30),
            (
                [1500, 200, 0, 78],
                given_up(Some(234), Some((50, FatReason::Least)))
            )
        );
        // At 1.2 * 150 = 180 g the protein stays: 780 kcal are left, too few for 0.6 * 150 = 90 g.
        assert_eq!(
            on(1500.0, 150.0, 2.2, 50),
            (
                [1500, 180, 0, 87],
                given_up(Some(330), Some((83, FatReason::BelowLeast)))
            )
        );
        // Nothing fits any more.
        let ([_, grams @ ..], given) = on(1500.0, 300.0, 2.2, 50);
        assert_eq!(
            (grams, given),
            (
                [360, 0, 7],
                given_up(Some(660), Some((83, FatReason::Calories)))
            )
        );
    }

    fn higher(expenditure: f64, days: &[Weekday], percent: u32) -> Basis {
        let mut basis = basis(Goal::Hold, expenditure, 80.0);
        basis.choice.higher_days = days.to_vec();
        basis.choice.higher_percent = percent;
        basis
    }

    #[test]
    fn higher_days_take_from_the_others() {
        use Weekday::{Friday, Saturday, Sunday};
        let weekend = higher(2000.0, &[Saturday, Sunday], 20);
        // 2000 * (7 - 2 * 1.2) / 5 = 1840
        assert_eq!(weekend.on(Friday).kcal, 1840);
        assert_eq!(weekend.on(Sunday).kcal, 2400);
        assert_eq!(5 * 1840 + 2 * 2400, 7 * 2000);
        assert!(weekend.on(Sunday).is_higher && !weekend.on(Friday).is_higher);
        // On 2000 kcal: 144 g protein and 600 of the other 1424 kcal from fat.
        assert_eq!(grams(weekend.on(Friday)), [1840, 144, 183, 59]);
        assert_eq!(grams(weekend.on(Sunday)), [2400, 144, 265, 85]);
    }

    #[test]
    fn higher_days_give_way_to_the_floor_of_the_others() {
        use Weekday::{Monday, Saturday, Sunday};
        // (7 - 1500 * 5 / 1600) / 2 - 1 = 15.6 %
        let limited = higher(1600.0, &[Saturday, Sunday], 20);
        assert_eq!(limited.higher_percent(), 15);
        // 1600 * (7 - 2 * 1.15) / 5 = 1504
        assert_eq!(limited.on(Monday).kcal, 1500);
        assert_eq!(limited.on(Saturday).kcal, 1840);
        // At the floor there is nothing to give.
        let none = higher(1500.0, &[Saturday], 5);
        assert_eq!(none.higher_percent(), 0);
        assert_eq!((none.on(Monday).kcal, none.on(Saturday).kcal), (1500, 1500));
    }

    #[test]
    fn training_moves_the_carbs_until_there_are_none() {
        use Weekday::Monday;
        let of = |basis: &Basis, training| grams(basis.with_training(Monday, training));
        let normal = basis(Goal::Hold, 2000.0, 80.0);
        assert_eq!(of(&normal, 0), [2000, 144, 205, 67]);
        // 600 / 4 = 150 g more, 400 / 4 = 100 g less.
        assert_eq!(of(&normal, 600), [2600, 144, 355, 67]);
        assert_eq!(of(&normal, -400), [1600, 144, 105, 67]);

        // 200 g of protein and 78 g of fat leave no carbs in 1500 kcal, see above.
        let mut full = basis(Goal::Hold, 1500.0, 130.0);
        assert_eq!(of(&full, 0), [1500, 200, 0, 78]);
        // (1400 - 9 * 78) / 4 = 174.5
        assert_eq!(of(&full, -100), [1400, 174, 1, 78]);
        // The protein stays at 1.2 * 130 = 156, which leaves 576 kcal or 64 g of fat.
        assert_eq!(of(&full, -300), [1200, 156, 0, 64]);
        // What there is more goes to the carbs, whatever the protein lacks.
        assert_eq!(of(&full, 200), [1700, 200, 50, 78]);
        full.kg = 300.0;
        assert_eq!(of(&full, -300)[1..], [360, 0, 0]);
    }

    #[test]
    fn training_keeps_to_the_limits_of_a_day() {
        use Weekday::{Friday, Saturday, Sunday};
        // Three quarters of 2400 are 1800.
        let hold = basis(Goal::Hold, 2400.0, 80.0);
        assert_eq!(hold.training_range(Friday), -600.0..=1200.0);
        // Three quarters of 1900 are less than the floor.
        let floor = basis(Goal::Lose(0.25), 1900.0, 80.0);
        assert_eq!(floor.kcal().0, 1680);
        assert_eq!(floor.training_range(Friday), -180.0..=840.0);
        // 2600 - 880 are less than three quarters or 1950. With two higher days of 2340 the others
        // have 1950 * (7 - 2 * 1.2) / 5 = 1794, below it already.
        let mut low = higher(2600.0, &[Saturday, Sunday], 20);
        low.choice.goal = Goal::Lose(1.0);
        assert_eq!((low.on(Friday).kcal, low.on(Sunday).kcal), (1790, 2340));
        assert_eq!(low.training_range(Friday), 0.0..=890.0);
        assert_eq!(low.training_range(Sunday), -390.0..=1170.0);
    }

    #[test]
    fn no_day_goes_below_the_floor_or_adds_up_wrong() {
        let week: Vec<Weekday> = Weekday::Monday.cycle_forward().take(7).collect();
        for goal in [Goal::Lose(1.0), Goal::Hold, Goal::Gain(0.5)] {
            for expenditure in [1000.0, 1777.0, 2345.6, 6000.0] {
                for kg in [20.0, 80.0, 300.0] {
                    for (count, percent, floor) in [(0, 20, 1200), (1, 5, 1500), (3, 50, 1200)] {
                        let mut basis = basis(goal, expenditure, kg);
                        basis.choice.higher_days = week[7 - count..].to_vec();
                        basis.choice.higher_percent = percent;
                        basis.choice.floor = floor;
                        assert!(basis.choice.is_valid());
                        let days = week.iter().map(|day| basis.on(*day));
                        let days: Vec<Target> = days.collect();
                        for t in &days {
                            assert!(t.kcal >= floor, "{basis:?}");
                            let sum = 4 * (t.protein + t.carbs) + 9 * t.fat;
                            assert!(sum.abs_diff(t.kcal) <= 9, "{basis:?} {t:?}");
                        }
                        let sum: u32 = days.iter().map(|t| t.kcal).sum();
                        assert!(sum.abs_diff(7 * basis.kcal().0) <= 35, "{basis:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_number_is_stepped_to_the_ends_of_its_range() {
        let all = |number, up| {
            let start = Choice::new(Goal::Lose(0.5));
            let steps = std::iter::successors(Some(start), |c| c.stepped(number, up));
            let steps: Vec<Choice> = steps.collect();
            assert!(steps.iter().all(Choice::is_valid));
            (steps.len() - 1, steps[steps.len() - 1].clone())
        };
        let (count, last) = all(Number::WeeklyPercent, true);
        assert_eq!((count, last.goal), (10, Goal::Lose(1.0)));
        assert_eq!(all(Number::WeeklyPercent, false).1.goal, Goal::Lose(0.25));
        let (count, last) = all(Number::Floor, false);
        assert_eq!((count, last.floor), (6, 1200));
        assert_eq!(all(Number::Floor, true).0, 0);
        assert_eq!(all(Number::ProteinPerKg, true).1.protein_per_kg, 2.2);
        assert_eq!(all(Number::ProteinPerKg, false).1.protein_per_kg, 1.2);
        assert_eq!(all(Number::FatPercent, true).1.fat_percent, 50);
        let (count, last) = all(Number::HigherPercent, true);
        assert_eq!((count, last.higher_percent), (6, 50));
        assert_eq!(all(Number::HigherPercent, false).1.higher_percent, 5);
    }

    #[test]
    fn at_most_three_days_are_higher() {
        use Weekday::{Monday, Saturday, Sunday, Tuesday};
        let toggle = |choice: Choice, day| choice.toggled(day);
        let mut three = [Sunday, Monday, Saturday].into_iter();
        let three = three.try_fold(Choice::new(Goal::Hold), toggle).unwrap();
        assert_eq!(three.higher_days, [Monday, Saturday, Sunday]);
        assert_eq!(three.toggled(Tuesday), None);
        let two = three.toggled(Saturday).unwrap();
        assert_eq!(two.higher_days, [Monday, Sunday]);
    }

    #[test]
    fn a_choice_outside_its_range_is_not_valid() {
        let with = |change: fn(&mut Choice)| {
            let mut choice = Choice::new(Goal::Hold);
            change(&mut choice);
            choice.is_valid()
        };
        assert!(with(|_| ()));
        assert!(!with(|c| c.goal = Goal::Lose(1.1)));
        assert!(!with(|c| c.goal = Goal::Lose(-0.5)));
        assert!(!with(|c| c.goal = Goal::Gain(f64::NAN)));
        assert!(!with(|c| c.floor = 1190));
        assert!(!with(|c| c.floor = 1255));
        assert!(!with(|c| c.protein_per_kg = f64::NAN));
        assert!(!with(|c| c.fat_percent = 51));
        assert!(!with(|c| c.higher_percent = 51));
        assert!(!with(|c| c.higher_days = vec![Weekday::Monday; 4]));
    }
}
