//! The BLS foods, part of the library: `data/bls.tsv`, read once on first use. A newer BLS
//! replaces the file, and foods keep their code.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::food::{Base, Food, FoodId, Values};
use crate::search::Terms;

const BLS: &str = include_str!("../data/bls.tsv");

/// Everyday words and the codes of the foods meant by them, the likeliest first.
const EVERYDAY: &str = include_str!("../data/everyday.tsv");

pub(crate) struct Entry {
    pub food: Food,
    pub terms: Terms,
    /// Prepared dishes have a code with X or Y.
    pub is_dish: bool,
}

impl Entry {
    /// Fruit, vegetables, nuts and flakes, which are also raw if nobody says so.
    pub fn is_eaten_raw(&self) -> bool {
        self.food.name.ends_with(" Flocken")
            || matches!(&self.food.id, FoodId::Bls(code) if code.starts_with(['F', 'G', 'H']))
    }
}

struct Bls {
    entries: Vec<Entry>,
    by_code: HashMap<&'static str, usize>,
    words: HashSet<String>,
}

static LOADED: LazyLock<Bls> = LazyLock::new(|| {
    let mut everyday: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
    for (word, codes) in EVERYDAY.lines().filter_map(|line| line.split_once('\t')) {
        for (place, code) in codes.split(' ').enumerate() {
            everyday.entry(code).or_default().push((word, place));
        }
    }
    let (codes, entries): (Vec<_>, Vec<_>) = BLS
        .lines()
        .filter_map(parse)
        .map(|(code, food)| {
            let everyday = everyday.get(code).map_or(&[][..], Vec::as_slice);
            let entry = Entry {
                terms: Terms::new(&food.name, everyday),
                is_dish: code.starts_with(['X', 'Y']),
                food,
            };
            (code, entry)
        })
        .unzip();
    let words = entries.iter().flat_map(|entry| entry.terms.all_words());
    Bls {
        words: words.map(str::to_owned).collect(),
        entries,
        by_code: codes.into_iter().zip(0..).collect(),
    }
});

pub(crate) fn all() -> &'static [Entry] {
    &LOADED.entries
}

/// Whether a folded text is a word of a name or an everyday word, and not only a part of one.
pub(crate) fn is_word(text: &str) -> bool {
    LOADED.words.contains(text)
}

/// None for a food from elsewhere and for a code this BLS does not have.
pub(crate) fn entry(id: &FoodId) -> Option<&'static Entry> {
    match id {
        FoodId::Bls(code) => LOADED
            .by_code
            .get(code.as_str())
            .map(|i| &LOADED.entries[*i]),
        FoodId::Own(_) | FoodId::Off(_) | FoodId::Recipe(_) | FoodId::Estimate(_) => None,
    }
}

/// Code, name, then kcal, protein, fat, carbs, fibre, sugar and salt, empty when unknown.
fn parse(line: &'static str) -> Option<(&'static str, Food)> {
    let mut cells = line.split('\t');
    let (code, name) = (cells.next()?, cells.next()?);
    let mut value = || cells.next().map(|cell| cell.parse().ok());
    let food = Food {
        id: FoodId::Bls(code.to_owned()),
        name: name.to_owned(),
        base: Base::Gram,
        values: Values {
            kcal: value()??,
            protein: value()??,
            fat: value()??,
            carbs: value()??,
            fibre: value()?,
            sugar: value()?,
            salt: value()?,
        },
    };
    Some((code, food))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn food(code: &str) -> Option<&'static Food> {
        entry(&FoodId::Bls(code.to_owned())).map(|entry| &entry.food)
    }

    #[test]
    fn every_line_is_a_food_and_an_unknown_value_is_not_zero() {
        assert_eq!(all().len(), BLS.lines().count());
        assert_eq!(LOADED.by_code.len(), all().len());

        let oats = food("C133000").unwrap();
        assert_eq!(oats.name, "Hafer Flocken");
        let expected = Values {
            kcal: 348.0,
            protein: 13.22,
            carbs: 53.3,
            fat: 6.65,
            fibre: Some(10.98),
            sugar: Some(0.74),
            salt: Some(0.0),
        };
        assert_eq!(oats.values, expected);
        // Coconut water, whose fibre the BLS does not know.
        assert_eq!(food("H151000").unwrap().values.fibre, None);
        assert!(food("nope").is_none());
    }

    #[test]
    fn everyday_words_mean_foods_the_bls_has() {
        for line in EVERYDAY.lines() {
            let (word, codes) = line.split_once('\t').unwrap();
            for code in codes.split(' ') {
                assert!(food(code).is_some(), "{word}: {code}");
            }
        }
    }
}
