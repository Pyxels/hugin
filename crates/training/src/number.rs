//! The limits and steps of the numbers in the forms and the file.

use crate::TrainingError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Number {
    WeekMinutes,
    WeekClimb,
    WeekLongest,
    /// On foot. It is only shown.
    WeekDistance,
    WorkoutMinutes,
    WorkoutDistance,
    WorkoutClimb,
}

impl Number {
    pub(crate) fn max(self) -> u32 {
        match self {
            Self::WeekMinutes => 100 * 60,
            Self::WorkoutMinutes => 48 * 60,
            Self::WeekLongest | Self::WeekDistance | Self::WorkoutDistance => 500_000,
            Self::WeekClimb | Self::WorkoutClimb => 50_000,
        }
    }

    /// How much is one of what the user enters: hours for a week and km, else minutes and metres.
    pub(crate) fn unit(self) -> u32 {
        match self {
            Self::WeekMinutes => 60,
            Self::WeekLongest | Self::WeekDistance | Self::WorkoutDistance => 1000,
            Self::WeekClimb | Self::WorkoutMinutes | Self::WorkoutClimb => 1,
        }
    }

    /// A value in its unit, as it is shown and typed: 450 minutes of a week are 7.5 hours.
    pub fn shown(self, value: u32) -> f64 {
        f64::from(value) / f64::from(self.unit())
    }

    /// The value of `shown`, a number in its unit.
    pub(crate) fn of(self, shown: f64) -> u32 {
        (shown * f64::from(self.unit())).round() as u32
    }

    /// The value of what is typed in its unit. None if nothing is.
    pub fn typed(self, text: &str) -> Result<Option<u32>, TrainingError> {
        if text.is_empty() {
            return Ok(None);
        }
        let shown = text.parse();
        let shown = shown.map_err(|_| TrainingError::NotNumber { number: self })?;
        Ok(Some(self.of(shown)))
    }

    /// The highest one allowed, in its unit.
    pub(crate) fn high(self) -> u32 {
        self.max() / self.unit()
    }

    pub(crate) fn check(self, value: Option<u32>) -> Result<(), TrainingError> {
        if value.is_some_and(|value| value > self.max()) {
            return Err(TrainingError::OutOfRange {
                number: self,
                high: self.high(),
            });
        }
        Ok(())
    }

    /// The next number up or down, None past the limits.
    pub fn step(self, value: u32, up: bool) -> Option<u32> {
        let size = match self {
            Self::WeekMinutes => 30,
            Self::WorkoutMinutes => 5,
            Self::WeekLongest | Self::WeekDistance | Self::WorkoutDistance => 1000,
            Self::WeekClimb => 100,
            Self::WorkoutClimb => 50,
        };
        let next = if up {
            value.saturating_add(size).min(self.max())
        } else {
            value.saturating_sub(size)
        };
        let moved = if up { next > value } else { next < value };
        moved.then_some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_typed_in_its_unit() {
        assert_eq!(Number::WeekMinutes.shown(450), 7.5);
        let typed = |number: Number, text| number.typed(text).unwrap();
        // Shown with two decimals, 6 h 40 is still 6 h 40.
        assert_eq!(typed(Number::WeekMinutes, "6.67"), Some(400));
        assert_eq!(typed(Number::WorkoutDistance, "8.45"), Some(8450));
        assert_eq!(typed(Number::WorkoutMinutes, "50."), Some(50));
        assert_eq!(typed(Number::WorkoutMinutes, ""), None);
        assert!(matches!(
            Number::WorkoutMinutes.typed("."),
            Err(TrainingError::NotNumber { .. })
        ));
        assert_eq!(Number::WeekMinutes.step(5990, true), Some(6000));
        assert_eq!(Number::WeekMinutes.step(6000, true), None);
        assert_eq!(Number::WorkoutClimb.step(20, false), Some(0));
    }
}
