//! Finding foods: by what is typed, else the ones logged last.

use std::collections::{HashMap, HashSet};

use hugin_store::Store;
use rusqlite::Connection;

use crate::bls;
use crate::food::{self, Amount, Food, FoodError, FoodId, Portions};
use crate::{log, product, recipe};

/// More than anyone scrolls through. Logged foods are listed beyond it.
const RESULTS: usize = 50;

/// A food in the list of the Add food screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub food: Food,
    /// What Plus puts on the plate. None if it has to ask for the amount.
    pub last: Option<Amount>,
}

impl Found {
    /// What the last amount holds with the values of the food as they are now.
    pub fn last_kcal(&self) -> Option<f64> {
        let last = self.last.as_ref()?;
        Some(self.food.values_of(last).kcal)
    }
}

/// The foods that match `text`, the best first; without a text, the ones logged last.
pub fn search(store: &Store, text: &str) -> Result<Vec<Found>, FoodError> {
    find(store, text, recipe::all(store.conn())?)
}

/// Like [`search`], but only what a recipe can hold: any food except recipes.
pub fn search_ingredients(store: &Store, text: &str) -> Result<Vec<Found>, FoodError> {
    find(store, text, Vec::new())
}

/// The own foods and recipes that match `text`, the best first; without a text, all by name.
pub fn search_mine(store: &Store, text: &str) -> Result<Vec<Found>, FoodError> {
    let conn = store.conn();
    let mut foods = food::all_own(conn)?;
    foods.extend(recipe::all(conn)?);
    foods.sort_by_cached_key(|food| fold(&food.name));
    let query = Query::new(text);
    if !query.words.is_empty() {
        let rank = |food: &Food| query.rank(&Terms::new(&food.name, &[]), Group::Own);
        let hits = foods.into_iter();
        let mut hits: Vec<_> = hits.filter_map(|food| Some((rank(&food)?, food))).collect();
        hits.sort_by_key(|(rank, _)| *rank);
        foods = hits.into_iter().map(|(_, food)| food).collect();
    }
    let portions = Portions::all(conn)?;
    let found = foods.into_iter().map(|food| {
        let last = food::last_amount(conn, &food, portions.of(&food))?;
        Ok(Found { food, last })
    });
    found.collect()
}

fn find(store: &Store, text: &str, recipes: Vec<Food>) -> Result<Vec<Found>, FoodError> {
    let logged = logged(store.conn(), &recipes)?;
    let query = Query::new(text);
    if query.words.is_empty() {
        return Ok(logged.into_iter().take(RESULTS).collect());
    }

    let mut own = food::all_own(store.conn())?;
    own.extend(product::all(store.conn())?);
    own.extend(recipes);
    let ids: HashSet<_> = logged.iter().map(|found| &found.food.id).collect();
    let mut hits: Vec<(Rank, &Food, Option<&Amount>)> = Vec::new();
    for found in &logged {
        // A logged food of the BLS is also found by its everyday words.
        let rank = match bls::entry(&found.food.id) {
            Some(entry) => query.rank(&entry.terms, Group::Logged),
            None => query.rank(&Terms::new(&found.food.name, &[]), Group::Logged),
        };
        hits.extend(rank.map(|rank| (rank, &found.food, found.last.as_ref())));
    }
    for food in own.iter().filter(|food| !ids.contains(&food.id)) {
        let rank = query.rank(&Terms::new(&food.name, &[]), Group::Own);
        hits.extend(rank.map(|rank| (rank, food, None)));
    }
    for entry in bls::all() {
        let group = if entry.is_dish {
            Group::Dish
        } else {
            Group::Basic
        };
        let rank = query.rank(&entry.terms, group);
        let rank = rank.filter(|_| !ids.contains(&entry.food.id));
        hits.extend(rank.map(|rank| (rank, &entry.food, None)));
    }
    // Equal hits stay in the order they came in: the latest logged first.
    hits.sort_by_key(|(rank, ..)| *rank);
    let best = hits.into_iter().enumerate();
    let best = best.filter(|(at, (rank, ..))| *at < RESULTS || rank.group == Group::Logged);
    Ok(best
        .map(|(_, (_, food, last))| Found {
            food: food.clone(),
            last: last.cloned(),
        })
        .collect())
}

/// Every food logged before, the latest first, of the recipes only those given. One that was
/// deleted since cannot be logged again.
fn logged(conn: &Connection, recipes: &[Food]) -> Result<Vec<Found>, FoodError> {
    let recipes: HashMap<_, _> = recipes.iter().map(|food| (&food.id, food)).collect();
    let portions = Portions::all(conn)?;
    let mut logged = Vec::new();
    // Every estimate is a food of its own, also when Claude is told the same again.
    let mut estimates = HashSet::new();
    for entry in log::last_of_each(conn)? {
        let id = &entry.food.id;
        if matches!(id, FoodId::Estimate(_)) && !estimates.insert(fold(&entry.food.name)) {
            continue;
        }
        let food = match id {
            FoodId::Recipe(_) => recipes.get(id).copied().cloned(),
            _ => food::find(conn, id)?,
        };
        if let Some(food) = food {
            let last = food::again(&entry, &food, portions.of(&food));
            logged.push(Found { food, last });
        }
    }
    Ok(logged)
}

/// Where a hit comes in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    tier: Tier,
    group: Group,
    distance: Distance,
    /// The plainest food has the shortest name.
    length: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    /// Logged foods with the text as a word, at the start of one or as the end of a compound.
    Logged,
    /// Real matches, but not the many dishes that name an ingredient.
    Real,
    /// Logged foods that only have the text inside a word.
    LoggedInside,
    Rest,
    /// Foods never logged that only have the text inside a word.
    Inside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Logged,
    /// Own foods, recipes, and products that were scanned.
    Own,
    Basic,
    Dish,
}

/// How a word of the text is found in a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// As a word, or as the end of a compound: "Eis" in "Vanilleeis".
    Real,
    Start,
    /// "Eis" in "Fleisch" or "Reis".
    Inside,
}

/// How far the text is from a name, the least first. The place of a food among those of an
/// everyday word is added, so there is room in between.
type Distance = (Fit, usize);

const EVERYDAY: Distance = (Fit::Real, 0);
const FIRST_WORD: Distance = (Fit::Real, 10);
const WORD: Distance = (Fit::Real, 20);
const WORD_END: Distance = (Fit::Real, 30);
const EVERYDAY_START: Distance = (Fit::Start, 30);
/// For every letter still to type of an everyday word: the shortest word comes first.
const LETTER: usize = 10;
const FIRST_WORD_START: Distance = (Fit::Start, 500);
const WORD_START: Distance = (Fit::Start, 510);
const INSIDE: Distance = (Fit::Inside, 520);

/// Other words for a part of a word in the BLS.
pub(crate) const SYNONYMS: [(&str, &str); 14] = [
    ("teigwaren", "nudeln"),
    ("teigwaren", "pasta"),
    ("huhnerei", "ei"),
    ("eiklar", "eiweiss"),
    ("hahnchen", "huhnchen"),
    ("hahnchen", "huhn"),
    ("pute", "truthahn"),
    ("drink", "milch"),
    ("heidelbeer", "blaubeer"),
    ("konfiture", "marmelade"),
    ("garnele", "shrimps"),
    ("broccoli", "brokkoli"),
    ("tsatsiki", "tzatziki"),
    ("tsatsiki", "zaziki"),
];

/// What the name of a food is found by.
pub(crate) struct Terms {
    /// The words of the name and their synonyms.
    words: Vec<Term>,
    /// Everyday words, and the place of the food among those that are meant by them.
    everyday: Vec<(String, usize)>,
    length: usize,
}

struct Term {
    word: String,
    /// Whether the name starts with it, or with an alternative to it as in "Karotte/Möhre".
    is_first: bool,
    /// Whether it only describes the word after it, as "Möhren" in "Möhren-Nuss-Kuchen".
    is_part: bool,
}

impl Terms {
    pub fn new(name: &str, everyday: &[(&str, usize)]) -> Self {
        let mut terms = Vec::new();
        for (index, group) in name.split_whitespace().enumerate() {
            for alternative in group.split('/') {
                let words = words(alternative);
                let last = words.len().saturating_sub(1);
                terms.extend(words.into_iter().enumerate().map(|(at, word)| Term {
                    word,
                    is_first: index == 0 && at == 0,
                    is_part: at < last,
                }));
            }
        }
        // A dried pulse is as plain as the BLS calls it, or its cooked one would be shorter.
        let is_dried_pulse = name.ends_with("reif, getrocknet");
        let added = if is_dried_pulse { "getrocknet" } else { "" };
        let length = terms.iter().map(|term| term.word.len()).sum::<usize>() - added.len();
        for index in 0..terms.len() {
            for (part, synonym) in SYNONYMS {
                if terms[index].word.contains(part) {
                    let word = terms[index].word.replace(part, synonym);
                    terms.push(Term {
                        word,
                        ..terms[index]
                    });
                }
            }
        }
        let everyday = everyday.iter();
        Self {
            words: terms,
            everyday: everyday
                .map(|(word, at)| (words(word).concat(), *at))
                .collect(),
            length,
        }
    }

    /// The place of the food among those that an everyday word means.
    pub fn place(&self, word: &Word) -> Option<usize> {
        let meant = self.everyday.iter().find(|(meant, _)| word.is(meant));
        meant.map(|(_, place)| *place)
    }

    /// The words of the name and the everyday words.
    pub fn all_words(&self) -> impl Iterator<Item = &str> {
        let words = self.words.iter().map(|term| term.word.as_str());
        words.chain(self.everyday.iter().map(|(word, _)| word.as_str()))
    }
}

pub(crate) struct Query {
    words: Vec<Word>,
    joined: Word,
}

/// A typed word, also without the ending of a plural.
pub(crate) struct Word {
    typed: String,
    singular: Option<String>,
}

impl Word {
    pub fn new(typed: String) -> Self {
        let stem = ["n", "e", "s"]
            .iter()
            .find_map(|end| typed.strip_suffix(end));
        Self {
            singular: stem.filter(|stem| stem.len() > 2).map(str::to_owned),
            typed,
        }
    }

    pub fn is(&self, word: &str) -> bool {
        self.typed == word || self.singular.as_deref() == Some(word)
    }

    /// Whether `word` is a compound of this one, such as "Vollkornbrot" of "Brot". An end that is
    /// no word, such as "rei" of "glutenfrei", does not count.
    fn ends(&self, word: &str) -> bool {
        let ends = [Some(&self.typed), self.singular.as_ref()];
        let ends = ends.into_iter().flatten();
        ends.filter(|end| end.len() > 2 && bls::is_word(end))
            .filter_map(|end| word.strip_suffix(end.as_str()))
            .any(|rest| rest.len() > 2)
    }

    /// None if the food has no such word.
    fn distance(&self, terms: &[Term]) -> Option<Distance> {
        let typed = self.typed.as_str();
        let single = terms.iter().filter_map(|term| {
            let (whole, start) = if term.is_first {
                (FIRST_WORD, FIRST_WORD_START)
            } else {
                (WORD, WORD_START)
            };
            if self.is(&term.word) {
                Some(if term.is_part { start } else { whole })
            } else if self.ends(&term.word) {
                Some(WORD_END)
            } else if term.word.starts_with(typed) {
                Some(start)
            } else if typed.len() > 2 && term.word.contains(typed) {
                Some(INSIDE)
            } else {
                None
            }
        });
        single.chain(self.distance_as_compound(terms)).min()
    }

    /// "Hähnchenbrust" for a food with the words "Hähnchen" and "Brust".
    fn distance_as_compound(&self, terms: &[Term]) -> Option<Distance> {
        let words = || terms.iter().map(|term| term.word.as_str());
        let first = words().filter(|word| word.len() > 2);
        let distances = first.flat_map(|first| {
            let rest = self.typed.strip_prefix(first).unwrap_or("");
            let joints = ["", "n", "er", "e", "s"].iter();
            let seconds = joints.filter_map(move |joint| rest.strip_prefix(joint));
            seconds
                .filter(|second| !second.is_empty())
                .filter_map(|second| {
                    let second = Word::new(second.to_owned());
                    if words().any(|word| second.is(word)) {
                        Some(FIRST_WORD)
                    } else if words().any(|word| word.starts_with(&second.typed)) {
                        Some(FIRST_WORD_START)
                    } else {
                        None
                    }
                })
        });
        distances.min()
    }
}

impl Query {
    pub fn new(text: &str) -> Self {
        let words = words(text);
        Self {
            joined: Word::new(words.concat()),
            words: words.into_iter().map(Word::new).collect(),
        }
    }

    /// Whether every word is in one of the names, but not only inside a word of it.
    pub fn is_in_all<'a>(&self, names: impl Iterator<Item = &'a str>) -> bool {
        let names: Vec<Terms> = names.map(|name| Terms::new(name, &[])).collect();
        let is_in = |word: &Word| {
            let mut fits = names.iter().filter_map(|name| word.distance(&name.words));
            fits.any(|(fit, _)| fit != Fit::Inside)
        };
        !self.words.is_empty() && self.words.iter().all(is_in)
    }

    /// None if the food does not match.
    fn rank(&self, terms: &Terms, group: Group) -> Option<Rank> {
        let everyday = terms.everyday.iter().filter_map(|(word, place)| {
            if self.joined.is(word) {
                Some((EVERYDAY.0, EVERYDAY.1 + place))
            } else {
                let rest = word.strip_prefix(self.joined.typed.as_str())?;
                let steps = EVERYDAY_START.1 + LETTER * rest.len() + place;
                Some((EVERYDAY_START.0, steps))
            }
        });
        let everyday = everyday.min();
        let by_name = self.words.iter().try_fold((Fit::Real, 0), |sum, word| {
            let (fit, steps) = word.distance(&terms.words)?;
            Some((sum.0.max(fit), sum.1 + steps))
        });
        let distance = [everyday, by_name].into_iter().flatten().min()?;
        // A dish meant by an everyday word, such as "Pfannkuchen", comes among the basic foods.
        let is_meant = everyday == Some(distance);
        let group = if is_meant {
            group.min(Group::Basic)
        } else {
            group
        };
        let tier = match (distance.0, group) {
            (Fit::Inside, Group::Logged) => Tier::LoggedInside,
            (_, Group::Logged) => Tier::Logged,
            (Fit::Real, Group::Own | Group::Basic) => Tier::Real,
            (Fit::Inside, _) => Tier::Inside,
            _ => Tier::Rest,
        };
        Some(Rank {
            tier,
            group,
            distance,
            length: terms.length,
        })
    }
}

pub(crate) fn words(text: &str) -> Vec<String> {
    let folded = fold(text);
    let words = folded.split(|c: char| !c.is_alphanumeric());
    words.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// Lower case and without umlauts, in any of their spellings.
pub(crate) fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'á' | 'à' | 'â' => folded.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' => folded.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => folded.push('u'),
            'é' | 'è' | 'ê' => folded.push('e'),
            'í' | 'ì' | 'î' | 'ï' => folded.push('i'),
            'ç' => folded.push('c'),
            'ñ' => folded.push('n'),
            'ß' => folded.push_str("ss"),
            // "ae", "oe" and "ue" are written for umlauts.
            'e' if folded.ends_with(['a', 'o', 'u']) => {}
            c => folded.push(c),
        }
    }
    folded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::{Base, Draft, Portion, Values};
    use crate::log::{Meal, New};
    use jiff::civil::date;
    use uuid::Uuid;

    /// What a person means by a word: the start of the name that has to come first.
    const EXPECTED: &[(&str, &str)] = &[
        ("Haferflocken", "Hafer Flocken"),
        ("Hafer Flocken", "Hafer Flocken"),
        ("Haf", "Hafer Flocken"),
        ("Hafer", "Hafer Flocken"),
        ("Haferbrei", "Porridge ungesüßt, mit Milch 3,5 % Fett"),
        ("Müsli", "Müslimischung mit Trockenfrüchten, ungesüßt"),
        ("Muesli", "Müslimischung mit Trockenfrüchten, ungesüßt"),
        ("Cornflakes", "Cornflakes"),
        ("Porridge", "Porridge ungesüßt, mit Milch 3,5 % Fett"),
        ("Reis", "Reis poliert, roh"),
        ("Reis gekocht", "Reis poliert, gekocht"),
        ("Nudeln", "Teigwaren eifrei, roh"),
        ("Nudeln gekocht", "Teigwaren eifrei, gekocht"),
        ("Vollkornnudeln", "Vollkornteigwaren eifrei, roh"),
        ("Spaghetti", "Teigwaren eifrei, roh"),
        ("Couscous", "Couscous (Hartweizen) roh"),
        ("Brot", "Weizenmischbrot"),
        ("Vollkornbrot", "Vollkornbrot"),
        ("Vollkorn Brot", "Vollkornbrot"),
        ("Toast", "Weizentoastbrot"),
        ("Brötchen", "Weizenbrötchen"),
        ("Broetchen", "Weizenbrötchen"),
        ("Brezel", "Laugengebäck mit Hagelsalz"),
        ("Croissant", "Croissant"),
        ("Kartoffeln", "Kartoffel geschält, roh"),
        ("Pommes", "Pommes frites"),
        ("Kartoffelsalat", "Kartoffelsalat"),
        ("Bratkartoffeln", "Bratkartoffeln aus"),
        ("Süßkartoffel", "Batate/Süßkartoffel, roh"),
        ("Suesskartoffel", "Batate/Süßkartoffel, roh"),
        ("Ei", "Hühnerei roh"),
        ("Eier", "Hühnerei roh"),
        ("Rührei", "Rührei gebraten"),
        ("Milch", "Vollmilch frisch, 3,5 % Fett"),
        ("Vollmilch", "Vollmilch frisch, 3,5 % Fett"),
        ("fettarme Milch", "Milch fettarm, frisch, 1,5 % Fett"),
        ("Hafermilch", "Haferdrink ungesüßt"),
        ("Buttermilch", "Buttermilch"),
        ("Joghurt", "Joghurt mild, mind. 3,5 % Fett"),
        ("Magerquark", "Speisequark Magerstufe, Magerquark"),
        ("Quark", "Speisequark Magerstufe, Magerquark"),
        ("Skyr", "Skyr"),
        ("Hüttenkäse", "Körniger Frischkäse < 10 %"),
        ("Käse", "Gouda"),
        ("Kaese", "Gouda"),
        ("Kase", "Gouda"),
        ("Gouda", "Gouda"),
        ("Mozzarella", "Mozzarella mind. 45 %"),
        ("Feta", "Feta"),
        ("Parmesan", "Parmesan"),
        ("Butter", "Süßrahmbutter"),
        ("Olivenöl", "Olivenöl"),
        ("Oel", "Olivenöl"),
        ("Apfel", "Apfel roh"),
        ("Äpfel", "Apfel roh"),
        ("Banane", "Banane roh"),
        ("Bananen", "Banane roh"),
        ("Birne", "Birne roh"),
        ("Orangen", "Orange roh"),
        ("Erdbeeren", "Erdbeere roh"),
        ("Blaubeeren", "Heidelbeere roh"),
        ("Weintrauben", "Weintraube roh"),
        ("Trauben", "Weintraube roh"),
        ("Avocado", "Avocado roh"),
        ("Wassermelone", "Wassermelone roh"),
        ("Tomaten", "Tomate roh"),
        ("Gurke", "Gurke roh"),
        ("Paprika", "Gemüsepaprika rot, roh"),
        ("Möhren", "Karotte/Möhre, roh"),
        ("Karotten", "Karotte/Möhre, roh"),
        ("Zwiebeln", "Speisezwiebel roh"),
        ("Brokkoli", "Broccoli roh"),
        ("Spinat", "Spinat roh"),
        ("Champignons", "Champignon roh"),
        ("Feldsalat", "Feldsalat/Rapunzel, roh"),
        ("Linsen", "Linse reif, getrocknet"),
        ("Kichererbsen", "Kichererbse reif, getrocknet"),
        ("Hähnchenbrust", "Hähnchen Brust"),
        ("Hähnchen Brust", "Hähnchen Brust"),
        ("Haehnchenbrustfilet", "Hähnchen Brustfilet, roh"),
        ("Putenbrust", "Pute Brust, ohne Haut, roh"),
        ("Hackfleisch", "Schwein/Rind, Hackfleisch gemischt, roh"),
        ("Rinderhackfleisch", "Rind Hackfleisch, roh"),
        ("Rindersteak", "Rind Steak (Rücken) roh"),
        ("Schnitzel", "Schweineschnitzel paniert, gebraten"),
        ("Salami", "Salami"),
        ("Schinken", "Schwein Kochschinken"),
        ("Leberwurst", "Leberwurst einfach"),
        ("Lachs", "Lachs roh"),
        ("Thunfisch", "Thunfisch im eigenen Saft"),
        ("Fischstäbchen", "Fischstäbchen"),
        ("Tofu", "Tofu"),
        ("Walnüsse", "Walnuss"),
        ("Mandeln", "Mandel süß"),
        ("Erdnüsse", "Erdnuss geröstet"),
        ("Erdnussbutter", "Erdnussbutter/Erdnusscreme"),
        ("Nutella", "Nuss-Nougat-Creme"),
        ("Nuss-Nougat-Creme", "Nuss-Nougat-Creme"),
        ("Lachsfilet", "Lachs roh"),
        ("Cherrytomaten", "Tomate roh"),
        ("Laugenbrezel", "Laugengebäck mit Hagelsalz"),
        ("Griechischer Joghurt", "Sahnejoghurt mind. 10 %"),
        ("Honig", "Honig"),
        ("Marmelade", "Konfitüre extra"),
        ("Zucker", "Zucker weiß"),
        ("Basmatireis", "Reis poliert, roh"),
        ("Naturreis", "Reis unpoliert, roh"),
        ("Rote Linsen", "Linse rot reif, getrocknet"),
        ("Weiße Bohnen", "Gartenbohne reif, getrocknet"),
        ("Gekochtes Ei", "Hühnerei gekocht"),
        ("Joghurt natur", "Joghurt mild, mind. 3,5 % Fett"),
        ("Salatgurke", "Gurke roh"),
        ("Majo", "Mayonnaise (Fertigprodukt)"),
        ("Nuß", "Walnuss"),
        ("Bacon", "Schwein Frühstücksspeck"),
        ("Schokolade", "Milchschokolade"),
        ("Chips", "Kartoffelchips"),
        ("Eis", "Vanilleeis"),
        ("Pizza", "Pizza Margherita"),
        ("Lasagne", "Lasagne al forno"),
        ("Pfannkuchen", "Pfannkuchen/Eierkuchen"),
        ("Döner", "Döner Kebab, Fladenbrot"),
        ("Hamburger", "Hamburger"),
        ("Milchreis", "Milchreis gesüßt, mit Milch 3,5 % Fett"),
        ("Gulasch", "Rindergulasch"),
        ("Tomatensoße", "Tomatensauce aus"),
        (
            "Speck",
            "Schwein Speck (Rückenspeck) Rohpökelware, geräuchert",
        ),
        ("Schafskäse", "Feta"),
        ("Grüne Bohnen", "Bohne grün"),
        ("Rote Bete", "Rote Rübe/Rote Bete, roh"),
        ("Sauerkraut", "Sauerkraut"),
        ("Zitrone", "Zitrone roh"),
        ("Datteln", "Dattel"),
        ("Zaziki", "Tsatsiki"),
        ("Currywurst", "Currywurst mit Curryketchup"),
        ("Wasser", "Trinkwasser"),
        ("Mineralwasser", "Natürliches Mineralwasser"),
        ("Kaffee", "Kaffee (Getränk)"),
        ("Cappuccino", "Cappuccino (Getränk) mit Milch"),
        ("Cola", "Colagetränk koffeinhaltig"),
        (
            "Cola light",
            "Colagetränk koffeinhaltig, mit Süßungsmitteln",
        ),
        ("Spaghetti Bolognese", "Eierteigwaren mit Bologneser Sauce"),
        ("Apfelsaft", "Apfelsaft"),
        ("Orangensaft", "Orangensaft"),
        ("Bier", "Pilsner Bier"),
        ("Rotwein", "Rotwein trocken"),
    ];

    #[test]
    fn everyday_words_find_the_food_that_is_meant_first() {
        let store = store();
        let wrong: Vec<_> = EXPECTED
            .iter()
            .filter_map(|(text, expected)| {
                let first = names(&store, text).into_iter().next();
                let right = first
                    .as_ref()
                    .is_some_and(|name| name.starts_with(expected));
                (!right).then_some((text, expected, first))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn dried_pulses_come_before_cooked_ones() {
        let store = store();
        let foods = || bls::all().iter().map(|entry| entry.food.name.as_str());
        let mut pairs = 0;
        for dried in foods().filter(|name| name.ends_with(" reif, getrocknet")) {
            let pulse = dried.strip_suffix(" reif, getrocknet").unwrap();
            let pair = words(&format!("{pulse} reif, gekocht"));
            let cooked = foods().find(|name| words(name) == pair).unwrap();
            let word = pulse.split(" (").next().unwrap();
            for text in [word.to_owned(), format!("{word}n"), format!("{word} reif")] {
                let found = names(&store, &text);
                let place = |name| found.iter().position(|n| n == name);
                let (dried, cooked) = (place(dried).unwrap(), place(cooked).unwrap());
                assert!(dried < cooked, "{text}: {found:#?}");
            }
            pairs += 1;
        }
        assert_eq!(pairs, 11);
    }

    fn store() -> Store {
        Store::open_in_memory(&[hugin_store::setting::MIGRATIONS, crate::MIGRATIONS]).unwrap()
    }

    fn names(store: &Store, text: &str) -> Vec<String> {
        let found = search(store, text).unwrap().into_iter();
        found.map(|found| found.food.name).collect()
    }

    fn own(store: &Store, name: &str) -> FoodId {
        let values = Values {
            kcal: 100.0,
            protein: 1.0,
            carbs: 2.0,
            fat: 3.0,
            fibre: None,
            sugar: None,
            salt: None,
        };
        let draft = Draft {
            name: name.to_owned(),
            base: Base::Gram,
            values,
        };
        food::create(store, Uuid::now_v7(), 1, &draft).unwrap()
    }

    fn log(store: &Store, food: &FoodId, amount: Amount) -> String {
        let id = Uuid::now_v7();
        let today = date(2026, 3, 1);
        let new = New {
            day: today,
            meal: Meal::Lunch,
            food: food.clone(),
            amount,
        };
        log::add(store, id, 1, today, &new).unwrap();
        id.to_string()
    }

    fn grams(quantity: f64) -> Amount {
        Amount {
            quantity,
            portion: None,
        }
    }

    fn bls(code: &str) -> FoodId {
        FoodId::Bls(code.to_owned())
    }

    #[test]
    fn logged_foods_come_first_then_own_then_basic_ones_then_dishes() {
        let store = store();
        own(&store, "Reis von Oma");
        // A dish, and a food that only has the text inside a word.
        log(&store, &bls("X820162"), grams(200.0));
        log(&store, &bls("F401100"), grams(50.0));

        let found = names(&store, "reis");
        let first = ["Reis gekocht", "Reis von Oma", "Reis poliert, roh"];
        assert_eq!(found[..3], first);
        assert_eq!(found.iter().filter(|n| *n == "Reis gekocht").count(), 1);
        assert!(found.iter().any(|n| n == "Preiselbeere roh"));
        assert_eq!(names(&store, "eiselb")[0], "Preiselbeere roh");

        // Basic foods fill the list, and what was logged is still in it.
        log(&store, &own(&store, "Vollmilchpulver"), grams(50.0));
        let found = names(&store, "milch");
        assert_eq!(found.len(), RESULTS + 1);
        assert_eq!(found[RESULTS], "Vollmilchpulver");

        let found = names(&store, "pizza");
        let dough = found.iter().position(|n| n == "Pizzateig (mit Hefe) roh");
        let dish = found.iter().position(|n| n.starts_with("Pizza siciliana"));
        assert!(dough.unwrap() < dish.unwrap());
    }

    #[test]
    fn the_shortest_everyday_word_wins_while_typing() {
        let first = |text| names(&store(), text).swap_remove(0);
        assert_eq!(first("sal"), "Speisesalz/Siedesalz/Tafelsalz");
        assert_eq!(first("sala"), "Gemischter Salat mit Essigmarinade");
        assert_eq!(first("salatg"), "Gurke roh");
    }

    #[test]
    fn a_real_match_comes_before_logged_foods_with_the_text_inside_a_word() {
        let store = store();
        let logged = ["Fleisch", "Mein Reis", "Speisequark"];
        for name in logged {
            log(&store, &own(&store, name), grams(100.0));
        }
        let found = names(&store, "eis");
        let place = |name: &str| found.iter().position(|n| n == name).unwrap();
        for name in logged {
            assert!(place("Vanilleeis") < place(name));
            assert!(place("Rahmeis/Sahneeis") < place(name));
        }

        // One that starts with the text is what is being typed.
        log(&store, &own(&store, "Omas Zitroneneis"), grams(100.0));
        log(&store, &bls("G103100"), grams(100.0));
        let first = ["Omas Zitroneneis", "Eisbergsalat roh", "Vanilleeis"];
        assert_eq!(names(&store, "eis")[..3], first);
    }

    #[test]
    fn a_logged_food_is_found_first_while_its_last_part_is_typed() {
        let store = store();
        for (name, typed) in [
            ("Rewe Bio Kirschjoghurt", ["jog", "joghu", "joghurt"]),
            ("Lieblingsbrot", ["bro", "brot", "brote"]),
            ("Proteinriegel", ["rieg", "riege", "riegel"]),
            ("Reis", ["rei", "reis", "Reis"]),
        ] {
            log(&store, &own(&store, name), grams(100.0));
            for text in typed {
                assert_eq!(names(&store, text)[0], name, "{text}");
            }
        }
    }

    #[test]
    fn without_a_text_the_last_foods_come_with_their_last_amount() {
        let store = store();
        assert!(search(&store, " ").unwrap().is_empty());

        let (apple, bread) = (bls("F110100"), own(&store, "Brot"));
        let medium = |size| Portion {
            name: "medium".to_owned(),
            size,
        };
        let one = |size| Amount {
            quantity: 1.0,
            portion: Some(medium(size)),
        };
        food::save_portion(&store, Uuid::now_v7(), 1, &apple, &medium(150.0)).unwrap();
        log(&store, &apple, one(150.0));
        log(&store, &bread, grams(50.0));
        let latest = log(&store, &apple, grams(80.0));
        let recent = || -> Vec<_> {
            let found = search(&store, "").unwrap().into_iter();
            found.map(|f| (f.food.id, f.last)).collect()
        };
        assert_eq!(
            recent(),
            [
                (apple.clone(), Some(grams(80.0))),
                (bread.clone(), Some(grams(50.0)))
            ]
        );

        // Undone, the amount before counts, with the size the portion has now.
        log::delete(&store, 2, &latest).unwrap();
        food::save_portion(&store, Uuid::now_v7(), 2, &apple, &medium(160.0)).unwrap();
        assert_eq!(
            recent(),
            [
                (bread.clone(), Some(grams(50.0))),
                (apple.clone(), Some(one(160.0)))
            ]
        );

        food::delete_portion(&store, 3, &apple, "medium").unwrap();
        food::delete(&store, 3, &bread).unwrap();
        assert_eq!(recent(), [(apple, Some(grams(150.0)))]);
    }
}
