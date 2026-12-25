//! The photo of a nutrition table, which fills in the own-food form.

use hugin_nutrition::label::{self, Extras};
use hugin_nutrition::product::Known;
use jiff::civil::Date;

use crate::claude::ClaudeAgreed;
use crate::food::FoodPortion;
use crate::product::FoodPrefill;
use crate::{BridgeError, Hugin};

/// What Claude read on a label.
#[derive(uniffi::Record)]
pub struct FoodLabel {
    pub prefill: FoodPrefill,
    /// To save with `save_portion` once the food is.
    pub serving: Option<FoodPortion>,
    pub extras: LabelExtras,
    /// About, in dollars.
    pub cost: f64,
}

/// What else on the label explains its energy.
#[derive(uniffi::Record)]
pub struct LabelExtras {
    pub has_alcohol: bool,
    pub has_polyols: bool,
}

/// Whether the kcal and the macros in the form of a label clearly contradict each other.
#[uniffi::export]
pub fn is_label_doubtful(values: FoodPrefill, extras: LabelExtras) -> bool {
    let known = Known {
        kcal: values.kcal,
        protein: values.protein,
        carbs: values.carbs,
        fat: values.fat,
        fibre: values.fibre,
        sugar: values.sugar,
        salt: values.salt,
    };
    let extras = Extras {
        has_alcohol: extras.has_alcohol,
        has_polyols: extras.has_polyols,
    };
    label::is_doubtful(&known, values.base.into(), extras)
}

#[uniffi::export]
impl Hugin {
    /// Has Claude read the label on a photo, an upright JPEG without metadata. Writes only what it
    /// cost.
    pub fn read_label(
        &self,
        key: String,
        agreed: ClaudeAgreed,
        photo: Vec<u8>,
        today: Date,
    ) -> Result<FoodLabel, BridgeError> {
        let (label, cost) =
            self.ask_claude(&key, agreed, today, |client| label::read(client, &photo))?;
        Ok(FoodLabel {
            prefill: label.form.into(),
            serving: label.serving.map(Into::into),
            extras: LabelExtras {
                has_alcohol: label.extras.has_alcohol,
                has_polyols: label.extras.has_polyols,
            },
            cost,
        })
    }
}
