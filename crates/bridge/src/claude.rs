//! What every question to Claude needs: the check of a key, the model, the costs and the failures.

use hugin_nutrition::claude::{self, Client, Failure, Model, READING};
use hugin_nutrition::describe::DescribeError;
use hugin_nutrition::food::FoodError;
use jiff::civil::Date;

use crate::{BridgeError, Hugin};

#[derive(uniffi::Enum)]
pub enum ClaudeModel {
    Sonnet,
    Opus,
    Haiku,
}

/// About what Claude cost, in dollars.
#[derive(uniffi::Record)]
pub struct ClaudeCosts {
    pub month: f64,
    pub total: f64,
}

#[uniffi::export]
impl Hugin {
    /// Asks Claude whether the key works and can use the chosen model. Free, and changes nothing.
    pub fn check_claude_key(&self, key: String) -> Result<(), BridgeError> {
        let model = claude::model(&self.store())?;
        let checked = Client::new(&key, model, READING).check();
        checked.map_err(|failure| failed(failure, 0.0))
    }

    pub fn claude_costs(&self, today: Date) -> Result<ClaudeCosts, BridgeError> {
        let costs = claude::costs(&self.store(), today).map_err(FoodError::from)?;
        Ok(ClaudeCosts {
            month: costs.month,
            total: costs.total,
        })
    }
}

impl Hugin {
    /// Asks the chosen model one thing and notes what it cost, also when it failed. Returns the answer and
    /// its cost in dollars. The database is free meanwhile.
    pub(crate) fn ask_claude<T, E: Into<DescribeError>>(
        &self,
        key: &str,
        today: Date,
        ask: impl FnOnce(&Client) -> Result<T, E>,
    ) -> Result<(T, f64), BridgeError> {
        let model = claude::model(&self.store())?;
        let client = Client::new(key, model, READING);
        let answer = ask(&client);
        let cost = client.spent();
        claude::add_cost(&self.store(), today, cost).map_err(FoodError::from)?;
        let answer = answer.map_err(|error| match error.into() {
            DescribeError::Food(error) => error.into(),
            DescribeError::Failed(failure) => failed(failure, cost),
        })?;
        Ok((answer, cost))
    }
}

/// Only an answer costs something, so the failures without one do not say what it was.
pub(crate) fn failed(failure: Failure, cost: f64) -> BridgeError {
    match failure {
        Failure::Offline => BridgeError::ClaudeOffline,
        Failure::KeyRejected => BridgeError::ClaudeKeyRejected,
        Failure::NoCredit => BridgeError::ClaudeNoCredit,
        Failure::TooManyRequests => BridgeError::ClaudeTooManyRequests,
        Failure::ModelUnavailable => BridgeError::ClaudeModelUnavailable,
        Failure::RetentionNeeded => BridgeError::ClaudeRetentionNeeded,
        Failure::NotAnswering => BridgeError::ClaudeNotAnswering,
        Failure::Unusable => BridgeError::ClaudeUnusable { cost },
        Failure::NothingFound => BridgeError::ClaudeNothingFound { cost },
    }
}

same_variants!(ClaudeModel => Model: Sonnet Opus Haiku);
same_variants!(Model => ClaudeModel: Sonnet Opus Haiku);
