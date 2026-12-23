//! Reading the answers of Open Food Facts, whose data is entered by hand and often incomplete.

use serde_json::Value;

use crate::code::Code;
use crate::food::{Base, Values};

pub(crate) const KJ_PER_KCAL: f64 = 4.184;

/// The names polyols go by in a list of additives.
const POLYOLS: [&str; 9] = [
    "en:e420", "en:e421", "en:e422", "en:e953", "en:e964", "en:e965", "en:e966", "en:e967",
    "en:e968",
];

/// What Open Food Facts takes to be labelled per 100 ml, and milk.
const LIQUIDS: [&str; 5] = [
    "en:beverages",
    "en:milks",
    "en:sauces",
    "en:vegetable-oils",
    "en:vinegars",
];

/// The largest serving believed, in g or ml.
pub(crate) const LARGEST_SERVING: f64 = 1000.0;

/// Below this, in g or ml, the rounding on a label is too coarse to scale the values to 100.
const SMALLEST_SCALED: f64 = 5.0;

/// A product in the results of a search.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub code: Code,
    pub name: String,
    pub brand: Option<String>,
    /// Of the pack, as printed: "500 g".
    pub quantity: Option<String>,
}

/// What is known of the values, for the form. As in [`Values`], but any can be unknown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Known {
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fibre: Option<f64>,
    pub sugar: Option<f64>,
    pub salt: Option<f64>,
}

impl Known {
    pub(crate) const NOTHING: Self = Self {
        kcal: None,
        protein: None,
        carbs: None,
        fat: None,
        fibre: None,
        sugar: None,
        salt: None,
    };

    /// None without the kcal or a macro.
    pub(crate) fn complete(&self) -> Option<Values> {
        Some(Values {
            kcal: self.kcal?,
            protein: self.protein?,
            carbs: self.carbs?,
            fat: self.fat?,
            fibre: self.fibre,
            sugar: self.sugar,
            salt: self.salt,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Record {
    /// With the brand: "Magerquark (Milsani)".
    pub name: Option<String>,
    pub base: Base,
    pub values: Known,
    /// In g or ml, by the base.
    pub serving: Option<f64>,
    pub is_doubtful: bool,
}

/// None if the answer is not one of the search.
pub(crate) fn hits(answer: &Value) -> Option<Vec<Hit>> {
    let hits = answer["hits"].as_array()?.iter();
    let hits = hits.filter_map(|hit| {
        Some(Hit {
            code: text(&hit["code"])?.parse().ok()?,
            name: product_name(hit)?,
            brand: brand(hit),
            quantity: text(&hit["quantity"]),
        })
    });
    Some(hits.collect())
}

pub(crate) fn record(product: &Value) -> Record {
    let sets = Sets::of(product);
    let values = sets.values();
    let is_doubtful = values
        .complete()
        .is_some_and(|values| contradicts(&values, sets.base, Extras::of(product)));
    let serving = serving(product, sets.base);
    Record {
        name: product_name(product).map(|name| with_brand(name, brand(product))),
        base: sets.base,
        values,
        serving,
        is_doubtful,
    }
}

/// In g or ml, by the base. Some products only have it with the values per serving.
fn serving(product: &Value, base: Base) -> Option<f64> {
    let size = |size: &Value, unit: &Value| {
        number(size)
            .filter(|size| *size > 0.0 && *size <= LARGEST_SERVING)
            .filter(|_| unit_base(unit) == Some(base))
    };
    let sets = product["nutrition"]["input_sets"].as_array();
    let mut per_serving = sets
        .into_iter()
        .flatten()
        .filter(|set| set["per"] == "serving" && set["preparation"] != "prepared");
    size(
        &product["serving_quantity"],
        &product["serving_quantity_unit"],
    )
    .or_else(|| per_serving.find_map(|set| size(&set["per_quantity"], &set["per_unit"])))
}

/// What printed values are for, and the way from there to the base.
#[derive(Clone, Copy)]
pub(crate) struct Scale {
    pub base: Base,
    factor: f64,
}

impl Scale {
    /// Values that are already for the base.
    pub fn one(base: Base) -> Self {
        Self { base, factor: 1.0 }
    }

    /// Values for a serving, given in g or ml. They stay for one portion if its size is not known
    /// or too small.
    pub fn serving(size: Option<(f64, Base)>) -> Self {
        match size.filter(|(size, _)| *size >= SMALLEST_SCALED) {
            Some((size, base)) => Self {
                base,
                factor: 100.0 / size,
            },
            None => Self::one(Base::Portion),
        }
    }

    /// For the base, None if it cannot hold that much.
    pub fn kcal(&self, kcal: f64) -> Option<f64> {
        self.scaled(kcal, self.most().0)
    }

    /// Like [`Self::kcal`].
    pub fn grams(&self, grams: f64) -> Option<f64> {
        self.scaled(grams, self.most().1)
    }

    fn scaled(&self, value: f64, most: f64) -> Option<f64> {
        let value = (value * self.factor * 100.0).round() / 100.0;
        (0.0..=most).contains(&value).then_some(value)
    }

    /// The most kcal and g that the base can hold.
    fn most(&self) -> (f64, f64) {
        match self.base {
            Base::Gram => (900.0, 100.0),
            // Syrup is heavier than water.
            Base::Millilitre => (900.0, 150.0),
            Base::Portion => (3000.0, 1000.0),
        }
    }
}

/// The tables on a pack: per 100 g, per 100 ml, per serving. The answer also has one merged from
/// all of them, but it mixes g with ml, estimates with labels, and prefers the prepared product.
struct Sets<'a> {
    base: Base,
    /// Those for the base, the best first.
    sets: Vec<Set<'a>>,
}

struct Set<'a> {
    nutrients: &'a Value,
    scale: Scale,
    /// The least is the best.
    rank: (bool, bool, Per, bool),
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Per {
    Hundred,
    /// Said to be per 100 g, but of a liquid sold in ml.
    MeantAsMillilitre,
    Serving,
}

impl<'a> Sets<'a> {
    fn of(product: &'a Value) -> Self {
        // Not the unit of a serving: that of a powder can be a cup of the drink.
        let pack = unit_base(&product["product_quantity_unit"]);
        let is_liquid = pack == Some(Base::Millilitre)
            && tags(product, "categories_tags").any(|tag| LIQUIDS.contains(&tag));
        let sets = product["nutrition"]["input_sets"].as_array();
        let mut sets: Vec<_> = sets
            .into_iter()
            .flatten()
            .filter(|set| set["source"] != "estimate" && set["preparation"] != "prepared")
            .map(|set| Set::of(set, pack, is_liquid))
            .collect();
        sets.sort_by(|a, b| a.rank.cmp(&b.rank));
        let base = sets.first().map(|set| set.scale.base);
        let base = base.or(pack).unwrap_or(Base::Gram);
        sets.retain(|set| set.scale.base == base);
        // Two servings without a size can be different ones.
        if base == Base::Portion {
            sets.truncate(1);
        }
        Self { base, sets }
    }

    fn values(&self) -> Known {
        let first = |read: &dyn Fn(&Set) -> Option<f64>| self.sets.iter().find_map(read);
        let mass = |id| first(&|set| set.mass(id));
        let carbs_without_fibre =
            |set: &Set| Some((set.mass("carbohydrates-total")? - set.mass("fiber")?).max(0.0));
        Known {
            kcal: first(&|set| set.kcal()),
            protein: mass("proteins"),
            carbs: mass("carbohydrates").or_else(|| first(&carbs_without_fibre)),
            fat: mass("fat"),
            fibre: mass("fiber"),
            sugar: mass("sugars"),
            salt: mass("salt").or_else(|| first(&|set| set.salt_of_sodium())),
        }
    }
}

impl<'a> Set<'a> {
    /// `pack` is what the product is sold by.
    fn of(set: &'a Value, pack: Option<Base>, is_liquid: bool) -> Self {
        let size = number(&set["per_quantity"]).zip(unit_base(&set["per_unit"]));
        let (scale, per) = match set["per"].as_str() {
            // Labels of liquids are per 100 ml, and Open Food Facts long only knew "100g". Others
            // sold in ml, such as ice cream, can weigh half as much.
            Some("100g") if is_liquid => (Scale::one(Base::Millilitre), Per::MeantAsMillilitre),
            Some("100g") => (Scale::one(Base::Gram), Per::Hundred),
            Some("100ml") => (Scale::one(Base::Millilitre), Per::Hundred),
            _ => (Scale::serving(size), Per::Serving),
        };
        let base = scale.base;
        let is_of_pack = pack.is_none_or(|pack| pack == base);
        let is_of_maker = set["source"] == "manufacturer";
        Self {
            nutrients: &set["nutrients"],
            scale,
            rank: (base == Base::Portion, !is_of_pack, per, !is_of_maker),
        }
    }

    fn kcal(&self) -> Option<f64> {
        let kcal = |id, unit: &str| {
            let (value, own_unit) = self.entered(id)?;
            match own_unit.as_deref().unwrap_or(unit) {
                "kcal" => self.scale.kcal(value),
                "kj" => self.scale.kcal(value / KJ_PER_KCAL),
                _ => None,
            }
        };
        kcal("energy-kcal", "kcal").or_else(|| kcal("energy-kj", "kj"))
    }

    fn mass(&self, id: &str) -> Option<f64> {
        self.scale.grams(self.grams(id)?)
    }

    fn salt_of_sodium(&self) -> Option<f64> {
        self.scale.grams(self.grams("sodium")? * 2.5)
    }

    fn grams(&self, id: &str) -> Option<f64> {
        let (value, unit) = self.entered(id)?;
        match unit.as_deref().unwrap_or("g") {
            "g" => Some(value),
            "mg" => Some(value / 1e3),
            // The micro sign and the Greek letter.
            "\u{b5}g" | "\u{3bc}g" | "mcg" => Some(value / 1e6),
            _ => None,
        }
    }

    /// A value and its unit as entered. `value_computed` is a guess of Open Food Facts.
    fn entered(&self, id: &str) -> Option<(f64, Option<String>)> {
        let nutrient = &self.nutrients[id];
        // The pack says nothing about it.
        if nutrient["modifier"] == "-" {
            return None;
        }
        let value = number(&nutrient["value"]).or_else(|| number(&nutrient["value_string"]))?;
        Some((value, text(&nutrient["unit"]).map(|u| u.to_lowercase())))
    }
}

/// Energy that the values do not show, or carbs with less of it than others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extras {
    pub has_alcohol: bool,
    pub has_polyols: bool,
}

impl Extras {
    fn of(product: &Value) -> Self {
        // An estimate is good enough here.
        let sets = product["nutrition"]["input_sets"].as_array();
        let holds = |id: &str| {
            let mut sets = sets.into_iter().flatten();
            sets.any(|set| number(&set["nutrients"][id]["value"]).is_some_and(|v| v > 0.0))
        };
        let is_polyol = |tag: &str| POLYOLS.iter().any(|polyol| tag.starts_with(polyol));
        Self {
            has_alcohol: holds("alcohol")
                || tags(product, "categories_tags").any(|tag| tag == "en:alcoholic-beverages"),
            has_polyols: holds("polyols") || tags(product, "additives_tags").any(is_polyol),
        }
    }
}

/// Whether the kcal are clearly higher or lower than the macros can explain.
pub(crate) fn contradicts(values: &Values, base: Base, extras: Extras) -> bool {
    let Values {
        protein,
        carbs,
        fat,
        ..
    } = *values;
    let macros = protein + carbs + fat;
    // Bran is half fibre, drinks hardly have any. 100 ml of syrup hold up to 120 g of sugar.
    let (most_macros, most_unknown_fibre) = match base {
        Base::Gram => (102.0, 50.0),
        Base::Millilitre => (125.0, 5.0),
        Base::Portion => (f64::INFINITY, 50.0),
    };
    if macros > most_macros {
        return true;
    }
    // Fibre has 2 kcal per g.
    let fibre = values.fibre;
    let most_fibre = fibre.unwrap_or((100.0 - macros).clamp(0.0, most_unknown_fibre));
    let most = 4.0 * (protein + carbs) + 9.0 * fat + 2.0 * most_fibre;
    // Some labels count fibre among the carbs, and polyols are carbs with 0 to 2.4 kcal per g.
    let least_carbs = if extras.has_polyols {
        0.0
    } else {
        (carbs - fibre.unwrap_or(0.0)).max(0.0)
    };
    let least = 4.0 * (protein + least_carbs) + 9.0 * fat;
    let margin = |kcal: f64| (0.2 * kcal).max(25.0);
    let is_too_high = values.kcal > most + margin(most) && !extras.has_alcohol;
    is_too_high || values.kcal < least - margin(least)
}

fn tags<'a>(product: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    let tags = product[field].as_array().into_iter().flatten();
    tags.filter_map(Value::as_str)
}

/// The base of a unit, None for units other than g and ml.
fn unit_base(unit: &Value) -> Option<Base> {
    match text(unit)?.to_lowercase().as_str() {
        "g" => Some(Base::Gram),
        "ml" => Some(Base::Millilitre),
        _ => None,
    }
}

/// A number, also one in a text and with a comma.
fn number(value: &Value) -> Option<f64> {
    let parse = |text: &str| text.trim().replace(',', ".").parse().ok();
    let number = value.as_f64().or_else(|| value.as_str().and_then(parse));
    number.filter(|n: &f64| n.is_finite())
}

/// A text with a single space between words, None if there are none.
pub(crate) fn text(value: &Value) -> Option<String> {
    let words: Vec<_> = value.as_str()?.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn product_name(product: &Value) -> Option<String> {
    text(&product["product_name_de"]).or_else(|| text(&product["product_name"]))
}

/// The first one. It is a list with commas in a product, an array in a hit.
fn brand(product: &Value) -> Option<String> {
    let brands = &product["brands"];
    let first = text(brands.get(0).unwrap_or(brands))?;
    let first = first.split(',').next()?.trim();
    // A hit marks a brand it does not know: "xx:Milsani".
    let first = first.strip_prefix("xx:").unwrap_or(first);
    (!first.is_empty()).then(|| first.to_owned())
}

/// With the brand to tell products apart, unless the name already says it.
pub(crate) fn with_brand(name: String, brand: Option<String>) -> String {
    let lower = name.to_lowercase();
    let new = brand.filter(|brand| {
        let brand = brand.to_lowercase();
        !lower.contains(&brand) && !brand.starts_with(&lower)
    });
    match new {
        Some(brand) => format!("{name} ({brand})"),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A set of a made-up product; nutrients are `[value, unit]`.
    fn set(per: &str, quantity: f64, unit: &str, nutrients: &[(&str, f64, &str)]) -> Value {
        let nutrients = nutrients.iter().map(|(id, value, unit)| {
            let nutrient = json!({"value": value, "value_string": value.to_string(), "unit": unit});
            ((*id).to_owned(), nutrient)
        });
        json!({
            "source": "packaging", "preparation": "as_sold", "per": per,
            "per_quantity": quantity, "per_unit": unit,
            "nutrients": nutrients.collect::<serde_json::Map<_, _>>(),
        })
    }

    fn per_100_g(nutrients: &[(&str, f64, &str)]) -> Value {
        set("100g", 100.0, "g", nutrients)
    }

    fn of(sets: &[Value], unit: &str) -> Record {
        record(&json!({
            "product_name": "Test", "product_quantity_unit": unit,
            "nutrition": {"input_sets": sets},
        }))
    }

    const MACROS: [(&str, f64, &str); 3] = [
        ("proteins", 10.0, "g"),
        ("carbohydrates", 20.0, "g"),
        ("fat", 5.0, "g"),
    ];

    #[test]
    fn kj_become_kcal_and_are_never_taken_for_them() {
        let kcal = |nutrients: &[_]| of(&[per_100_g(nutrients)], "g").values.kcal;
        assert_eq!(kcal(&[("energy-kj", 418.4, "kJ")]), Some(100.0));
        assert_eq!(kcal(&[("energy-kcal", 418.4, "kJ")]), Some(100.0));
        let both = [("energy-kj", 420.0, "kJ"), ("energy-kcal", 101.0, "kcal")];
        assert_eq!(kcal(&both), Some(101.0));
        // The kJ typed in as kcal, more than pure fat has.
        let slip = [("energy-kj", 2092.0, "kJ"), ("energy-kcal", 2092.0, "kcal")];
        assert_eq!(kcal(&slip), Some(500.0));
        assert_eq!(kcal(&[("energy", 418.4, "kJ")]), None);
    }

    #[test]
    fn what_the_pack_does_not_say_stays_unknown() {
        let mut estimate = per_100_g(&[("fat", 7.0, "g"), ("fiber", 3.0, "g")]);
        estimate["source"] = json!("estimate");
        let mut label = per_100_g(&[("proteins", 0.0, "g"), ("sugars", 1.0, "% DV")]);
        label["nutrients"]["energy-kcal"] = json!({"value_computed": 80.0, "unit": "kcal"});
        label["nutrients"]["carbohydrates"] = json!({"value": 4.0, "modifier": "-"});
        let known = Known {
            protein: Some(0.0),
            ..Known::NOTHING
        };
        assert_eq!(of(&[label, estimate], "g").values, known);
        assert_eq!(record(&json!({})).values, Known::NOTHING);
        assert_eq!(record(&json!({"nutrition": null, "brands": 3})).name, None);
    }

    #[test]
    fn numbers_are_read_with_commas_and_units_and_absurd_ones_are_dropped() {
        let mut label = per_100_g(&[
            ("sodium", 400.0, "mg"),
            ("sugars", 120.0, "g"),
            ("proteins", -1.0, "g"),
        ]);
        label["nutrients"]["fat"] = json!({"value_string": "3,5", "unit": "g"});
        label["nutrients"]["fiber"] = json!({"value": "nan"});
        let values = of(&[label], "g").values;
        assert_eq!(values.salt, Some(1.0));
        assert_eq!(values.fat, Some(3.5));
        assert_eq!(
            (values.sugar, values.protein, values.fibre),
            (None, None, None)
        );

        // Salt itself comes before what sodium says.
        let both = per_100_g(&[("sodium", 0.4, "g"), ("salt", 1.1, "g")]);
        assert_eq!(of(&[both], "g").values.salt, Some(1.1));
        let american = per_100_g(&[("carbohydrates-total", 30.0, "g"), ("fiber", 8.0, "g")]);
        assert_eq!(of(&[american], "g").values.carbs, Some(22.0));
        let american = per_100_g(&[("carbohydrates-total", 30.0, "g")]);
        assert_eq!(of(&[american], "g").values.carbs, None);
    }

    #[test]
    fn values_per_serving_are_scaled_if_the_serving_has_a_size() {
        let per = |quantity, unit| {
            let nutrients = [("fat", 3.0, "g"), ("energy-kcal", 60.0, "kcal")];
            let record = of(&[set("serving", quantity, unit, &nutrients)], "g");
            (record.base, record.values.fat, record.values.kcal)
        };
        assert_eq!(per(30.0, "g"), (Base::Gram, Some(10.0), Some(200.0)));
        assert_eq!(per(30.0, "ml"), (Base::Millilitre, Some(10.0), Some(200.0)));
        assert_eq!(per(1.0, "biscuit"), (Base::Portion, Some(3.0), Some(60.0)));
        // One sweet of 2 g: the label rounds too much to scale it.
        assert_eq!(per(2.0, "g"), (Base::Portion, Some(3.0), Some(60.0)));

        // The values per 100 g win, and the serving fills their gaps.
        let serving = set(
            "serving",
            50.0,
            "g",
            &[("fat", 9.0, "g"), ("salt", 1.0, "g")],
        );
        let values = of(&[serving, per_100_g(&MACROS)], "g").values;
        assert_eq!((values.fat, values.salt), (Some(5.0), Some(2.0)));
    }

    #[test]
    fn drinks_are_per_100_ml() {
        let said_g = per_100_g(&[("sugars", 10.9, "g")]);
        let said_ml = set("100ml", 100.0, "ml", &[("sugars", 10.6, "g")]);
        let read = |sets: &[&Value], unit, category| {
            let record = record(&json!({
                "product_quantity_unit": unit, "categories_tags": [category],
                "serving_quantity": 250, "serving_quantity_unit": "ml",
                "nutrition": {"input_sets": sets},
            }));
            (record.base, record.values.sugar)
        };
        let drink = "en:beverages";
        let both = [&said_g, &said_ml];
        assert_eq!(read(&both, "ml", drink), (Base::Millilitre, Some(10.6)));
        assert_eq!(read(&both, "g", drink), (Base::Gram, Some(10.9)));
        let ml = (Base::Millilitre, Some(10.9));
        assert_eq!(read(&[&said_g], "ml", drink), ml);
        assert_eq!(read(&[&said_g], "ml", "en:milks"), ml);
        assert_eq!(
            read(&[&said_ml], "g", drink),
            (Base::Millilitre, Some(10.6))
        );

        // Ice cream, a product without a category, and a powder whose serving is a cup.
        let g = (Base::Gram, Some(10.9));
        assert_eq!(read(&[&said_g], "ml", "en:ice-creams-and-sorbets"), g);
        assert_eq!(read(&[&said_g], "ml", ""), g);
        assert_eq!(read(&[&said_g], "", drink), g);
    }

    #[test]
    fn the_product_as_sold_counts_not_the_prepared_one() {
        let mut prepared = per_100_g(&MACROS);
        prepared["preparation"] = json!("prepared");
        let powder = per_100_g(&[("fat", 20.0, "g")]);
        let values = of(&[prepared.clone(), powder], "g").values;
        assert_eq!((values.fat, values.protein), (Some(20.0), None));
        assert_eq!(of(&[prepared], "g").values, Known::NOTHING);
    }

    #[test]
    fn a_serving_is_only_taken_in_the_unit_of_the_values() {
        let serving = |size: Value, unit| {
            record(&json!({
                "serving_quantity": size, "serving_quantity_unit": unit,
                "product_quantity_unit": "g",
                "nutrition": {"input_sets": [per_100_g(&MACROS)]},
            }))
            .serving
        };
        assert_eq!(serving(json!(30), "g"), Some(30.0));
        assert_eq!(serving(json!("12,5"), "g"), Some(12.5));
        assert_eq!(serving(json!(30), "ml"), None);
        assert_eq!(serving(json!(0), "g"), None);
        assert_eq!(serving(json!(30000), "g"), None);

        let only_in_a_set = [per_100_g(&MACROS), set("serving", 15.0, "g", &MACROS)];
        assert_eq!(of(&only_in_a_set, "g").serving, Some(15.0));
    }

    fn is_doubtful(kcal: f64, macros: [f64; 3], fibre: Option<f64>, product: Value) -> bool {
        is_doubtful_per(Base::Gram, kcal, macros, fibre, product)
    }

    fn is_doubtful_per(
        base: Base,
        kcal: f64,
        macros: [f64; 3],
        fibre: Option<f64>,
        product: Value,
    ) -> bool {
        let [protein, carbs, fat] = macros;
        let values = Values {
            kcal,
            protein,
            carbs,
            fat,
            fibre,
            sugar: None,
            salt: None,
        };
        contradicts(&values, base, Extras::of(&product))
    }

    #[test]
    fn kcal_that_the_macros_cannot_explain_are_doubtful() {
        let milk = [3.4, 4.8, 3.5];
        assert!(!is_doubtful(65.0, milk, None, json!({})));
        assert!(is_doubtful(272.0, milk, None, json!({})), "kJ as kcal");
        assert!(is_doubtful(15.5, milk, None, json!({})), "kcal as kJ");
        let oil = [0.0, 0.0, 91.6];
        assert!(!is_doubtful(828.0, oil, None, json!({})));
        assert!(is_doubtful(198.0, oil, None, json!({})));
        assert!(is_doubtful(800.0, [60.0, 60.0, 35.0], None, json!({})));

        let drink = |kcal, carbs| {
            is_doubtful_per(Base::Millilitre, kcal, [0.0, carbs, 0.0], None, json!({}))
        };
        assert!(!drink(25.0, 6.2));
        assert!(drink(105.0, 6.2), "kJ as kcal in a sports drink");
        assert!(!drink(460.0, 115.0), "syrup");
        assert!(drink(560.0, 140.0));
    }

    #[test]
    fn fibre_alcohol_and_polyols_are_no_contradiction() {
        // Wheat bran, with and without its fibre, and with the fibre among the carbs.
        for (carbs, fibre) in [(18.0, Some(45.0)), (18.0, None), (63.0, Some(45.0))] {
            assert!(!is_doubtful(250.0, [16.0, carbs, 4.5], fibre, json!({})));
        }

        let gin = [0.0, 0.0, 0.0];
        assert!(is_doubtful(230.0, gin, Some(0.0), json!({})));
        for product in [
            json!({"categories_tags": ["en:beverages", "en:alcoholic-beverages"]}),
            json!({"nutrition": {"input_sets": [{"nutrients": {"alcohol": {"value": 40}}}]}}),
        ] {
            assert!(!is_doubtful(230.0, gin, Some(0.0), product));
        }

        let xylitol = [0.0, 100.0, 0.0];
        assert!(is_doubtful(240.0, xylitol, Some(0.0), json!({})));
        for product in [
            json!({"additives_tags": ["en:e967"]}),
            json!({"additives_tags": ["en:e965ii"]}),
            json!({"nutrition": {"input_sets": [{"nutrients": {"polyols": {"value": 99}}}]}}),
        ] {
            assert!(!is_doubtful(240.0, xylitol, Some(0.0), product));
        }
    }

    #[test]
    fn the_brand_is_added_unless_the_name_says_it() {
        let name = |name: &str, brands: Value| {
            let product = json!({"product_name": name, "brands": brands});
            record(&product).name.unwrap()
        };
        assert_eq!(
            name(" Mager\n quark ", json!("Nordhof, Hof")),
            "Mager quark (Nordhof)"
        );
        assert_eq!(name("Nordhof Quark", json!("NORDHOF")), "Nordhof Quark");
        assert_eq!(name("Nordhof", json!("Nordhof Dairy Ltd")), "Nordhof");
        assert_eq!(name("Quark", json!("")), "Quark");
    }

    #[test]
    fn hits_without_a_name_or_a_code_that_works_are_left_out() {
        let answer = json!({"hits": [
            {"code": "4006381333931", "product_name": "Quark", "product_name_de": "Magerquark",
             "brands": ["xx:Nordhof"], "quantity": "500 g"},
            {"code": "4006381333932", "product_name": "Wrong digit"},
            {"code": "96385074", "product_name": " "},
        ]});
        let hit = Hit {
            code: "4006381333931".parse().unwrap(),
            name: "Magerquark".to_owned(),
            brand: Some("Nordhof".to_owned()),
            quantity: Some("500 g".to_owned()),
        };
        assert_eq!(hits(&answer), Some(vec![hit]));
        assert_eq!(hits(&json!({"errors": []})), None);
    }
}
