//! The limits and steps of the numbers in the forms and the file.

use crate::TrainingError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Number {
    WeekMinutes,
    WeekClimb,
    WeekLongest,
    WorkoutMinutes,
    WorkoutDistance,
    WorkoutClimb,
}

impl Number {
    fn max(self) -> u32 {
        match self {
            Self::WeekMinutes => 100 * 60,
            Self::WorkoutMinutes => 48 * 60,
            Self::WeekLongest | Self::WorkoutDistance => 500_000,
            Self::WeekClimb | Self::WorkoutClimb => 50_000,
        }
    }

    /// How much is one of what the user enters: hours for a week and km, else minutes and metres.
    pub(crate) fn unit(self) -> u32 {
        match self {
            Self::WeekMinutes => 60,
            Self::WeekLongest | Self::WorkoutDistance => 1000,
            Self::WeekClimb | Self::WorkoutMinutes | Self::WorkoutClimb => 1,
        }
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
            Self::WeekLongest | Self::WorkoutDistance => 1000,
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
