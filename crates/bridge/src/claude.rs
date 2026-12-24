//! What every question to Claude needs: the check of a key, the model, the costs and the failures.

use hugin_nutrition::claude::{self, Client, Failure, Model};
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

/// The model until another is chosen.
#[uniffi::export]
pub fn default_claude_model() -> ClaudeModel {
    Model::default().into()
}

#[uniffi::export]
impl Hugin {
    /// Asks Claude whether the key works and can use the model. Free, and changes nothing.
    pub fn check_claude_key(&self, key: String, model: ClaudeModel) -> Result<(), BridgeError> {
        let checked = Client::new(&key, model.into()).check();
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
    /// Asks Claude one thing and notes what it cost, also when it failed. Returns the answer and
    /// its cost in dollars. The database is free meanwhile.
    pub(crate) fn ask_claude<T, E: Into<DescribeError>>(
        &self,
        key: &str,
        model: ClaudeModel,
        today: Date,
        ask: impl FnOnce(&Client) -> Result<T, E>,
    ) -> Result<(T, f64), BridgeError> {
        let client = Client::new(key, model.into());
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
fn failed(failure: Failure, cost: f64) -> BridgeError {
    match failure {
        Failure::Offline => BridgeError::ClaudeOffline,
        Failure::KeyRejected => BridgeError::ClaudeKeyRejected,
        Failure::NoCredit => BridgeError::ClaudeNoCredit,
        Failure::TooManyRequests => BridgeError::ClaudeTooManyRequests,
        Failure::ModelUnavailable => BridgeError::ClaudeModelUnavailable,
        Failure::NotAnswering => BridgeError::ClaudeNotAnswering,
        Failure::Unusable => BridgeError::ClaudeUnusable { cost },
        Failure::NothingFound => BridgeError::ClaudeNothingFound { cost },
    }
}

impl From<ClaudeModel> for Model {
    fn from(model: ClaudeModel) -> Self {
        match model {
            ClaudeModel::Sonnet => Self::Sonnet,
            ClaudeModel::Opus => Self::Opus,
            ClaudeModel::Haiku => Self::Haiku,
        }
    }
}

impl From<Model> for ClaudeModel {
    fn from(model: Model) -> Self {
        match model {
            Model::Sonnet => Self::Sonnet,
            Model::Opus => Self::Opus,
            Model::Haiku => Self::Haiku,
        }
    }
}
