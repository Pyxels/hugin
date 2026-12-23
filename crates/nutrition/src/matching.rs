//! The known food that Claude means. Stricter than the search: a wrong food is worse than none, as
//! the values of Claude are there to fall back on.

use std::collections::HashSet;

use hugin_store::Store;

use crate::bls::{self, Entry};
use crate::food::{self, Base, Food, FoodError, FoodId, Values};
use crate::search::{SYNONYMS, Word, words};
use crate::{log, product};

/// How a food is prepared. It is part of what was eaten, also if an everyday word means the food.
const PREPARED: [&str; 18] = [
    "roh",
    "gekocht",
    "gebraten",
    "gedunstet",
    "gedampft",
    "geschmort",
    "gebacken",
    "gegrillt",
    "gegart",
    "frittiert",
    "pochiert",
    "gerostet",
    "uberbacken",
    "gerauchert",
    "getrocknet",
    "paniert",
    "mariniert",
    "gebunden",
];

/// Words that do not make it another food. What they change shows in the values.
const FILLERS: [&str; 32] = [
    "mit",
    "ohne",
    "und",
    "in",
    "im",
    "i",
    "tr",
    "aus",
    "der",
    "dem",
    "von",
    "mind",
    "max",
    "fett",
    "fettgehalt",
    "haut",
    "geschalt",
    "ungeschalt",
    "frisch",
    "natur",
    "mild",
    "poliert",
    "reif",
    "suss",
    "einfach",
    "eifrei",
    "ungesusst",
    "abgetropft",
    "konserve",
    "dose",
    "trocken",
    "extra",
];

/// What the BLS adds to the name of a food that is clear without it.
const KINDS: [&str; 3] = ["speisequark", "magerstufe", "frischkase"];

/// How far the values can be from what Claude expects: by this much per 100 g, or by a part
/// of them.
const MOST_KCAL_APART: (f64, f64) = (15.0, 0.2);
const MOST_PROTEIN_OR_CARBS_APART: (f64, f64) = (3.0, 0.25);
const MOST_FAT_APART: (f64, f64) = (1.5, 0.25);

/// The food whose name says the same as `name` and `how`, with about the values in `expected`.
/// Among several, the one that says the least else comes first, then one of the user.
pub(crate) fn find(
    store: &Store,
    name: &str,
    how: Option<&str>,
    expected: &Values,
) -> Result<Option<Food>, FoodError> {
    let asked = Asked::new(name, how.unwrap_or_default());
    let mut own = food::all_own(store.conn())?;
    own.extend(product::all(store.conn())?);
    let logged = log::last_of_each(store.conn())?.into_iter();
    let logged: HashSet<_> = logged.map(|entry| entry.food.id).collect();
    let is_users = |id: &FoodId| !matches!(id, FoodId::Bls(_)) || logged.contains(id);

    let own = own.iter().map(|food| (food, None));
    let known = bls::all().iter().map(|entry| (&entry.food, Some(entry)));
    let near = own
        .chain(known)
        // Those per portion do not say what 1 g has. 1 ml counts as 1 g.
        .filter(|(food, _)| food.base != Base::Portion && is_near(&food.values, expected));
    let hits = near.filter_map(|(food, entry)| {
        let extra = asked.extra_words(&food.name, entry)?;
        Some(((extra, !is_users(&food.id)), food))
    });
    let best = hits.min_by_key(|(rank, _)| *rank);
    Ok(best.map(|(_, food)| food.clone()))
}

struct Asked {
    joined: Word,
    name: Vec<String>,
    how: Vec<String>,
}

impl Asked {
    fn new(name: &str, how: &str) -> Self {
        let name = words(name);
        let telling = |mut words: Vec<String>| {
            words.retain(|word| !is_filler(word));
            words
        };
        Self {
            joined: Word::new(name.concat()),
            name: telling(name),
            how: telling(words(how)),
        }
    }

    /// None if the food is another one, else how many words its name has that change nothing.
    /// Every word that was asked for has to be in the name, and every other word of it asked for.
    /// An everyday word stands for the whole name, except for the preparation. The words that
    /// change nothing are not counted for own foods and products, which say brands. Those need not
    /// say that they are raw: their values tell.
    fn extra_words(&self, name: &str, entry: Option<&Entry>) -> Option<usize> {
        let (named, fillers) = named(name, entry.is_some());
        let place = entry.and_then(|entry| entry.terms.place(&self.joined));
        let is_meant = place.is_some();
        let is_eaten_raw = entry.is_some_and(Entry::is_eaten_raw);
        let asked = || self.name.iter().chain(&self.how);
        // "Hähnchenbrust" is "Hähnchen" and "Brust".
        let pairs: Vec<_> = asked()
            .filter_map(|word| Some((word, pair(word, &named)?)))
            .collect();

        let is_unprepared = || !named.iter().any(|word| is_preparation(word));
        let is_named = |word: &String| {
            named.iter().any(|named| is_same(named, word))
                || pairs.iter().any(|(whole, _)| *whole == word)
                || word == "roh" && (entry.is_none() || is_eaten_raw) && is_unprepared()
        };
        let is_asked = |(at, word): (usize, &Vec<String>)| {
            asked().any(|asked| is_same(word, asked))
                || pairs.iter().any(|(_, (a, b))| *a == at || *b == at)
                || is_meant && !is_preparation(word)
                || entry.is_some() && KINDS.contains(&word[0].as_str())
                || word[0] == "roh" && self.how.is_empty() && is_eaten_raw
        };
        let is_right = (is_meant || !self.name.is_empty() && self.name.iter().all(is_named))
            && self.how.iter().all(is_named)
            && named.iter().enumerate().all(is_asked);
        let fillers = if entry.is_some() { fillers } else { 0 };
        is_right.then_some(place.unwrap_or(fillers))
    }
}

/// The telling words of a name, each with its other words, and the number of fillers. In the BLS a
/// slash is an "or", and brackets only explain. In other names they hold a brand or another kind
/// of the food, which has a word that the BLS knows.
fn named(name: &str, is_bls: bool) -> (Vec<Vec<String>>, usize) {
    let mut named = Vec::new();
    let mut fillers = 0;
    let mut is_explained = false;
    for group in name.split_whitespace() {
        is_explained |= group.starts_with('(');
        let is_last = group.contains(')');
        let is_in_brackets = is_explained;
        is_explained &= !is_last;
        if is_in_brackets && is_bls {
            fillers += 1;
            continue;
        }
        let groups = if is_bls && group.contains('/') {
            vec![group.split('/').map(|word| words(word).concat()).collect()]
        } else {
            words(group).into_iter().map(|word| vec![word]).collect()
        };
        for mut group in groups {
            let is_brand = is_in_brackets && !group.iter().any(|word| bls::is_word(word));
            if is_brand || group.iter().any(|word| is_filler(word)) {
                fillers += 1;
                continue;
            }
            for at in 0..group.len() {
                let word = group[at].clone();
                let others = SYNONYMS.iter().filter(|(part, _)| word.contains(part));
                group.extend(others.map(|(part, other)| word.replace(part, other)));
            }
            named.push(group);
        }
    }
    (named, fillers)
}

fn is_filler(word: &str) -> bool {
    FILLERS.contains(&word) || word.chars().all(|c| c.is_ascii_digit())
}

fn is_preparation(word: &[String]) -> bool {
    word.iter().any(|word| PREPARED.contains(&word.as_str()))
}

fn is_same(named: &[String], asked: &str) -> bool {
    let asked = Word::new(asked.to_owned());
    named.iter().any(|word| asked.is(word))
}

/// The places of the two words that `whole` is made of.
fn pair(whole: &str, named: &[Vec<String>]) -> Option<(usize, usize)> {
    let all = || {
        let named = named.iter().enumerate();
        named.flat_map(|(at, words)| words.iter().map(move |word| (at, word)))
    };
    all().find_map(|(first, word)| {
        let rest = whole.strip_prefix(word.as_str())?;
        let joints = ["", "n", "er", "e", "s"].iter();
        let mut ends = joints.filter_map(|joint| rest.strip_prefix(joint));
        ends.find_map(|end| {
            let end = Word::new(end.to_owned());
            let second = all().find(|(at, word)| *at != first && end.is(word));
            second.map(|(second, _)| (first, second))
        })
    })
}

fn is_near(values: &Values, expected: &Values) -> bool {
    let is_near = |value: f64, expected: f64, (most, part): (f64, f64)| {
        (value - expected).abs() <= most.max(part * expected)
    };
    is_near(values.kcal, expected.kcal, MOST_KCAL_APART)
        && is_near(
            values.protein,
            expected.protein,
            MOST_PROTEIN_OR_CARBS_APART,
        )
        && is_near(values.carbs, expected.carbs, MOST_PROTEIN_OR_CARBS_APART)
        && is_near(values.fat, expected.fat, MOST_FAT_APART)
}
