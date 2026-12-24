//! Which Claude the coach asks.

use hugin_store::{Store, StoreError, setting};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Model {
    #[default]
    Opus,
    Sonnet,
    Haiku,
}

impl Model {
    const ALL: [Self; 3] = [Self::Opus, Self::Sonnet, Self::Haiku];

    fn name(self) -> &'static str {
        match self {
            Self::Opus => "opus",
            Self::Sonnet => "sonnet",
            Self::Haiku => "haiku",
        }
    }
}

const MODEL: &str = "coach_model";

pub fn model(store: &Store) -> Result<Model, StoreError> {
    let model = setting::read(store.conn(), MODEL, |name| {
        Model::ALL.into_iter().find(|model| model.name() == name)
    })?;
    Ok(model.unwrap_or_default())
}

pub fn set_model(store: &Store, model: Model) -> Result<(), StoreError> {
    setting::write(store.conn(), MODEL, model.name())
}
