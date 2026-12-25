//! One question: what is sent for it, and the rounds until the answer is there.

use hugin_store::{Store, day};
use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::about::{self, Line};
use crate::answer::{self, Reply};
use crate::card::{self, Change, Checked, Draft, MOST_CARDS, New, Verdict};
use crate::facts::{Facts, Past, Watch};
use crate::text::{self, Section};
use crate::tool::{self, Period};
use crate::{Attempt, CoachError, conversation};

pub(crate) const INSTRUCTIONS: &str = include_str!("instructions.txt");

/// Thinking counts too. Only what is used is paid for.
const MOST_TOKENS: u32 = 16_000;

/// How many periods Claude may look up for one question.
const MOST_LOOK_UPS: usize = 4;

/// How many requests one question takes at most: one for each look-up, the answer, one more for one
/// that is malformed, and one to correct it.
const MOST_REQUESTS: usize = MOST_LOOK_UPS + 3;

const LAST_LOOK_UP: &str = "That was the last look-up for this question. Answer it now.";

/// How many lines for the page come with one answer. More are left out.
const MOST_LINES: usize = 2;

const WEEKS_BEFORE: i32 = 4;

/// The Monday from which on a question comes with the days and weeks.
pub fn first_day(today: Date) -> Date {
    let monday = i32::from(today.weekday().to_monday_zero_offset());
    today.saturating_sub((monday + 7 * WEEKS_BEFORE).days())
}

/// A question that is ready to be sent.
#[derive(Debug)]
pub struct Asked {
    pub(crate) attempt: Attempt,
    pub(crate) instructions: String,
    pub(crate) tools: Value,
    pub(crate) schema: Value,
    /// The conversation so far, exactly as it was sent and answered.
    history: Vec<Value>,
    /// The new turn.
    turn: Value,
    /// The last block of `turn` with facts.
    facts_end: Option<usize>,
    today: Date,
    about: String,
}

/// A whole answer with all it took.
#[derive(Debug)]
pub struct Answer {
    pub(crate) text: String,
    /// What it adds to the conversation.
    pub(crate) messages: Vec<Value>,
    pub(crate) looked_up: Vec<Period>,
    pub(crate) lines: Vec<Line>,
    pub(crate) cards: Vec<New>,
}

/// Why there is no answer. `Other` is what a parameter of [`ask`] failed with.
#[derive(Debug, PartialEq)]
pub enum Failure<E> {
    Refused,
    CutOff,
    Unusable,
    /// The user no longer waits for it.
    Cancelled,
    Other(E),
}

/// Puts together what is sent for the question of `attempt`. `outdated` are the ids of open cards
/// that no longer fit. None if nobody waits for it any more.
pub fn prepare(
    store: &Store,
    attempt: &Attempt,
    facts: &Facts,
    outdated: &[String],
) -> Result<Option<Asked>, CoachError> {
    let Some(open) = conversation::open(store, attempt)? else {
        return Ok(None);
    };
    let about = about::about(store)?;
    let watch = Watch::of(store, &facts.past.days)?;
    let mut sections = text::sections(facts, &about, &watch);
    let answered = conversation::answered(store, &attempt.conversation)?;
    sections.extend(decided_lines(store, &answered)?);
    sections.extend(decided_cards(store, &answered, outdated)?);
    let history = open.history;
    let is_new = |section: &&Section| latest(&history, section.heading) != Some(section.text());
    let changed = sections.iter().filter(is_new).map(Section::text);
    let mut blocks: Vec<_> = changed.collect();
    // What is new with every question comes last, so that all before it can be read from the cache.
    let facts_end = blocks.len().checked_sub(1);
    blocks.push(Section::new("Now", vec![text::time(facts.now)]).text());
    blocks.push(Section::new("Question", vec![open.text]).text());
    let blocks = blocks
        .iter()
        .map(|text| json!({"type": "text", "text": text}));
    Ok(Some(Asked {
        attempt: attempt.clone(),
        instructions: open.instructions,
        tools: open.tools,
        schema: open.schema,
        turn: json!({"role": "user", "content": blocks.collect::<Vec<_>>()}),
        facts_end,
        history,
        today: day::of(facts.now),
        about,
    }))
}

/// The section with this heading as Claude last got it.
fn latest(history: &[Value], heading: &str) -> Option<String> {
    let start = format!("# {heading}\n");
    let blocks = history
        .iter()
        .rev()
        .filter(|message| message["role"] == "user")
        .flat_map(|message| message["content"].as_array().into_iter().flatten());
    let mut texts = blocks.filter_map(|block| block["text"].as_str());
    let text = texts.find(|text| text.starts_with(&start));
    text.map(str::to_owned)
}

/// What became of the lines proposed in this conversation.
fn decided_lines(store: &Store, answered: &[String]) -> Result<Option<Section>, CoachError> {
    let mut lines = Vec::new();
    for question in answered {
        for proposal in about::of_question(store, question)? {
            let decision = match proposal.decision {
                about::Decision::Accepted => "accepted",
                about::Decision::Declined => "declined, do not propose it again",
                about::Decision::Open | about::Decision::Outdated => "not decided",
            };
            lines.push(format!("- \"{}\": {decision}", proposal.line));
        }
    }
    let section = Section::new("Your proposals for the page about the person", lines);
    Ok((!section.is_empty()).then_some(section))
}

/// What became of the cards of this conversation.
fn decided_cards(
    store: &Store,
    answered: &[String],
    outdated: &[String],
) -> Result<Option<Section>, CoachError> {
    let mut lines = Vec::new();
    for question in answered {
        for card in card::of_question(store, question)? {
            let verdict = match card.verdict {
                Verdict::Accepted { .. } => "accepted, the changes are made",
                Verdict::Declined => "declined, do not propose it again",
                Verdict::TakenBack => {
                    "accepted and then taken back, the plan is as before; do not propose it again"
                }
                Verdict::Open if outdated.contains(&card.id) => {
                    "not decided, and no longer possible, for something was changed since"
                }
                Verdict::Open => "not decided, the person can still accept it",
            };
            lines.push(format!("- \"{}\": {verdict}", card.reason));
        }
    }
    if lines.is_empty() {
        return Ok(None);
    }
    lines.push("The person never saw any other card.".to_owned());
    Ok(Some(Section::new("Your cards, by their reason", lines)))
}

impl Asked {
    /// Without the model, which whoever sends it knows.
    fn request(&self, added: &[Value]) -> Value {
        let mut messages = self.history.clone();
        messages.extend_from_slice(added);
        let turn = messages.get_mut(self.history.len());
        // Read from the cache when the question is asked again or another conversation follows.
        if let Some((turn, facts_end)) = turn.zip(self.facts_end) {
            turn["content"][facts_end]["cache_control"] = json!({"type": "ephemeral"});
        }
        json!({
            "max_tokens": MOST_TOKENS,
            "system": self.instructions,
            "tools": self.tools,
            "messages": messages,
            "output_config": {
                "effort": "medium",
                "format": {"type": "json_schema", "schema": self.schema},
            },
            // Up to the last block, for the next round and a question soon after.
            "cache_control": {"type": "ephemeral"},
        })
    }

    /// The new lines that fit the page, each once, and what is wrong with the others.
    fn checked(&self, proposed: Vec<Line>) -> (Vec<Line>, Vec<String>) {
        let (mut lines, mut wrong): (Vec<Line>, _) = (Vec::new(), Vec::new());
        for line in proposed {
            let name = format!("\"{}\"", line.line);
            match line.checked(&self.about) {
                Ok(Some(line)) if lines.iter().all(|other| other.line != line.line) => {
                    lines.push(line);
                }
                Ok(_) => {}
                Err(problem) => wrong.push(format!("- {name}: {problem}")),
            }
        }
        lines.truncate(MOST_LINES);
        (lines, wrong)
    }
}

/// The cards that keep the rules, and what is wrong with the others.
fn checked_cards<E>(
    drafts: Vec<Draft>,
    check: &mut impl FnMut(&[Change]) -> Result<Result<Checked, String>, E>,
) -> Result<(Vec<New>, Vec<String>), E> {
    let (mut cards, mut wrong) = (Vec::new(), Vec::new());
    for draft in drafts {
        let result = match draft.problem() {
            Some(problem) => Err(problem),
            None if cards.len() == MOST_CARDS => {
                Err(format!("an answer has at most {MOST_CARDS} cards"))
            }
            None => check(&draft.changes)?,
        };
        match result {
            Ok(checked) => cards.push(New { draft, checked }),
            Err(problem) => wrong.push(format!("- \"{}\": {problem}", draft.reason.trim())),
        }
    }
    Ok((cards, wrong))
}

/// Sent back for the parts of an answer that do not fit.
fn correction(wrong_lines: &[String], wrong_cards: &[String]) -> String {
    let mut parts = Vec::new();
    for (name, wrong) in [("page_lines", wrong_lines), ("cards", wrong_cards)] {
        if !wrong.is_empty() {
            parts.push(format!("These {name} are wrong:\n{}", wrong.join("\n")));
        }
    }
    format!(
        "Hugin has not shown this answer.\n{}\nSend the whole answer again with everything that was \
         right, and the wrong ones corrected or left out. Its text has to fit the cards it then has. \
         The person sees only that one, so do not mention this.",
        parts.join("\n")
    )
}

/// Asks until there is an answer. `send` returns Claude's message to a request, `look_up` what
/// Hugin has of a period in words, as [`look_up`] makes them, `check` what the changes of a card lead
/// to or what is wrong with them, and `is_wanted` whether to go on.
pub fn ask<E>(
    asked: &Asked,
    mut send: impl FnMut(Value) -> Result<Value, E>,
    mut look_up: impl FnMut(Period) -> Result<String, E>,
    mut check: impl FnMut(&[Change]) -> Result<Result<Checked, String>, E>,
    mut is_wanted: impl FnMut() -> Result<bool, E>,
) -> Result<Answer, Failure<E>> {
    let mut messages = vec![asked.turn.clone()];
    let mut looked_up = Vec::new();
    let mut was_malformed = false;
    // A good answer with a wrong part, which holds if Claude cannot correct it.
    let mut fallback: Option<Answer> = None;
    for _ in 0..MOST_REQUESTS {
        if !is_wanted().map_err(Failure::Other)? {
            return Err(Failure::Cancelled);
        }
        let message = match send(asked.request(&messages)) {
            Ok(message) => message,
            Err(error) => return fallback.ok_or(Failure::Other(error)),
        };
        let reply = answer::read(&message);
        // Unchanged: a thinking block is only valid as it came.
        let turn = json!({"role": "assistant", "content": message["content"]});
        let failure = match reply {
            Reply::Whole { text, lines, cards } => {
                messages.push(turn);
                let (lines, wrong_lines) = asked.checked(lines);
                let (cards, wrong_cards) =
                    checked_cards(cards, &mut check).map_err(Failure::Other)?;
                let answer = Answer {
                    text,
                    messages: messages.clone(),
                    looked_up: looked_up.clone(),
                    lines,
                    cards,
                };
                let is_right = wrong_lines.is_empty() && wrong_cards.is_empty();
                if is_right || fallback.is_some() {
                    return Ok(answer);
                }
                fallback = Some(answer);
                let problem = correction(&wrong_lines, &wrong_cards);
                messages.push(json!({
                    "role": "user",
                    "content": [{"type": "text", "text": problem}],
                }));
                continue;
            }
            Reply::Calls(calls) => {
                messages.push(turn);
                let mut results = Vec::new();
                for call in calls {
                    let period = tool::read(&call.name, &call.input, asked.today);
                    let is_over = looked_up.len() == MOST_LOOK_UPS;
                    let result = match period {
                        Ok(_) if is_over => Err(LAST_LOOK_UP.to_owned()),
                        Ok(period) => {
                            looked_up.push(period);
                            let mut text = look_up(period).map_err(Failure::Other)?;
                            if looked_up.len() == MOST_LOOK_UPS {
                                text = format!("{text}\n\n{LAST_LOOK_UP}");
                            }
                            Ok(text)
                        }
                        Err(problem) => Err(problem),
                    };
                    results.push(json!({
                        "type": "tool_result",
                        "tool_use_id": call.id,
                        "is_error": result.is_err(),
                        "content": result.unwrap_or_else(|problem| problem),
                    }));
                }
                messages.push(json!({"role": "user", "content": results}));
                continue;
            }
            // Asked again as it was, for a malformed message is no part of the conversation.
            Reply::Malformed if !was_malformed => {
                was_malformed = true;
                continue;
            }
            Reply::Refused => Failure::Refused,
            Reply::CutOff => Failure::CutOff,
            Reply::Malformed | Reply::Unusable => Failure::Unusable,
        };
        return fallback.ok_or(failure);
    }
    fallback.ok_or(Failure::Unusable)
}

/// What Hugin has of a period, in words for Claude.
pub fn look_up(store: &Store, past: &Past, today: Date) -> Result<String, CoachError> {
    let watch = Watch::of(store, &past.days)?;
    Ok(text::past(past, &watch, today))
}
