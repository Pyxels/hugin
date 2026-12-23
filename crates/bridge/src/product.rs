//! Products of Open Food Facts: found by barcode or name, and corrected.

use hugin_nutrition::code::{Code, InvalidCode};
use hugin_nutrition::food::FoodId;
use hugin_nutrition::off::{self, Failure};
use hugin_nutrition::product::{self, Lookup, LookupError};
use uuid::Uuid;

use crate::food::{FoodBase, FoodDraft};
use crate::{BridgeError, Hugin, now};

// A `String` in Kotlin, always one that the core returned: typed text goes to `scan_code`.
uniffi::custom_type!(Code, String, {
    remote,
    lower: |code| code.to_string(),
    try_lift: |code| Ok(code.parse()?),
});

/// What to open for a product.
#[derive(uniffi::Enum)]
pub enum FoodLookup {
    /// The amount sheet of this food.
    Food { id: FoodId },
    /// The own-food form, to save with `code`.
    Form { code: Code, prefill: FoodPrefill },
}

/// What the form starts with. None is unknown. Energy in kcal, the rest in g.
#[derive(uniffi::Record)]
pub struct FoodPrefill {
    pub name: Option<String>,
    pub base: FoodBase,
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fibre: Option<f64>,
    pub sugar: Option<f64>,
    pub salt: Option<f64>,
}

/// A product that a search at Open Food Facts found.
#[derive(uniffi::Record)]
pub struct ProductHit {
    pub code: Code,
    pub name: String,
    pub brand: Option<String>,
    /// Of the pack, as printed: "500 g".
    pub quantity: Option<String>,
}

/// The code in a text that was scanned or typed, for the form when a lookup fails.
#[uniffi::export]
pub fn read_code(text: String) -> Option<Code> {
    Code::read(&text).ok()
}

#[uniffi::export]
impl Hugin {
    /// Finds the food of a scanned or typed code, on the phone or at Open Food Facts. `version` is
    /// the app's, here and below.
    pub fn scan_code(&self, version: String, text: String) -> Result<FoodLookup, BridgeError> {
        let code = Code::read(&text)?;
        let found = product::scan(&self.store, &version, &code, Uuid::now_v7(), now())?;
        Ok(lookup(code, found))
    }

    /// Loads a product that `search_products` found.
    pub fn pick_product(&self, version: String, code: Code) -> Result<FoodLookup, BridgeError> {
        let found = product::pick(&self.store, &version, &code, Uuid::now_v7(), now())?;
        Ok(lookup(code, found))
    }

    /// Asks Open Food Facts for products by name. Reads and writes nothing on the phone.
    pub fn search_products(
        &self,
        version: String,
        text: String,
    ) -> Result<Vec<ProductHit>, BridgeError> {
        let hits = off::search(&version, &text)?;
        Ok(hits.into_iter().map(Into::into).collect())
    }

    /// Corrects a product for good.
    pub fn correct_product(&self, id: FoodId, draft: FoodDraft) -> Result<(), BridgeError> {
        Ok(product::correct(
            &self.store(),
            Uuid::now_v7(),
            now(),
            &id,
            &draft.into(),
        )?)
    }
}

fn lookup(code: Code, found: Lookup) -> FoodLookup {
    match found {
        Lookup::Food(id) => FoodLookup::Food { id },
        Lookup::Form(prefill) => FoodLookup::Form {
            code,
            prefill: prefill.into(),
        },
    }
}

impl From<InvalidCode> for BridgeError {
    fn from(_: InvalidCode) -> Self {
        Self::BarcodeInvalid
    }
}

impl From<Failure> for BridgeError {
    fn from(e: Failure) -> Self {
        match e {
            Failure::Offline => Self::ProductsOffline,
            Failure::TooManyRequests => Self::ProductsTooManyRequests,
            Failure::Down => Self::ProductsNotAnswering,
        }
    }
}

impl From<LookupError> for BridgeError {
    fn from(e: LookupError) -> Self {
        match e {
            LookupError::Food(e) => e.into(),
            LookupError::Failed(e) => e.into(),
        }
    }
}

impl From<product::Prefill> for FoodPrefill {
    fn from(prefill: product::Prefill) -> Self {
        let values = prefill.values;
        Self {
            name: prefill.name,
            base: prefill.base.into(),
            kcal: values.kcal,
            protein: values.protein,
            carbs: values.carbs,
            fat: values.fat,
            fibre: values.fibre,
            sugar: values.sugar,
            salt: values.salt,
        }
    }
}

impl From<product::Hit> for ProductHit {
    fn from(hit: product::Hit) -> Self {
        Self {
            code: hit.code,
            name: hit.name,
            brand: hit.brand,
            quantity: hit.quantity,
        }
    }
}
