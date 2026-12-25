//! The chat with the coach. What the other modules know is put together for it in
//! `coach_facts.rs`.

use std::time::Duration;

use hugin_coach::{self as coach, CoachError, Failure};
use hugin_nutrition::claude::{self, Client, Sent};
use hugin_nutrition::food::FoodError;
use hugin_store::{Store, day};
use jiff::civil::{Date, DateTime};
use serde_json::Value;
use uuid::Uuid;

use crate::claude::{ClaudeAgreed, ClaudeModel, failed};
use crate::coach_cards::{self, CoachCard};
use crate::{BridgeError, Hugin, coach_facts, now};

/// How long one request may take in all, for Claude thinks before it answers and sends nothing
/// meanwhile. A question can take several.
const THINKING: Duration = Duration::from_secs(300);

/// What a ready question is about, for the app to word it.
#[derive(uniffi::Enum)]
pub enum CoachReady {
    /// To start with `is_review`.
    ReviewWeek,
    /// This morning's check-in names noticeable pain.
    Pain,
    /// This and the next three: the first value out of its normal range in this morning's signal,
    /// amber or red.
    BadNight,
    LowHrv,
    HighHeartRate,
    LowBattery,
    HardTomorrow,
    /// The load rises too fast.
    TooMuch,
    LessTime,
    NextRace,
    /// There is no plan.
    Start,
    /// How the training is going.
    Progress,
}

/// A conversation in the list.
#[derive(uniffi::Record)]
pub struct CoachRow {
    pub id: String,
    /// Its first question.
    pub title: String,
    /// When something was last asked or answered, in UTC milliseconds.
    pub at: i64,
    /// About what it cost, in dollars.
    pub cost: f64,
    /// Whether an answer came, or failed to, since it was last seen.
    pub is_new: bool,
}

#[derive(uniffi::Record)]
pub struct CoachConversation {
    pub id: String,
    /// About, in dollars.
    pub cost: f64,
    /// Whether the next question costs clearly more than in a new one.
    pub is_long: bool,
    /// Only the last one can be open.
    pub exchanges: Vec<CoachExchange>,
    /// As in [`CoachRow`].
    pub is_new: bool,
}

#[derive(uniffi::Record)]
pub struct CoachExchange {
    pub id: String,
    pub question: String,
    /// In UTC milliseconds.
    pub at: i64,
    pub state: CoachExchangeState,
}

#[derive(uniffi::Enum)]
pub enum CoachExchangeState {
    /// It can be asked again unless an answer is on its way. `is_asked` without a running
    /// `answer_coach_question` means that the app was closed meanwhile.
    Open { is_asked: bool },
    /// `text` has no Markdown.
    Answered {
        text: String,
        looked_up: Vec<CoachPeriod>,
        proposals: Vec<CoachAboutProposal>,
        cards: Vec<CoachCard>,
    },
}

/// Older days that Claude looked at for an answer, both ends included.
#[derive(uniffi::Record)]
pub struct CoachPeriod {
    pub from: Date,
    pub to: Date,
}

/// A line for the page about the user.
#[derive(uniffi::Record)]
pub struct CoachAboutProposal {
    pub id: String,
    pub line: String,
    /// The line it stands for. None if it is added.
    pub replaces: Option<String>,
    pub decision: CoachDecision,
}

#[derive(uniffi::Enum)]
pub enum CoachDecision {
    Open,
    /// The page has changed, so that it can no longer be accepted.
    Outdated,
    Accepted,
    Declined,
}

/// The most characters of the page about the user.
#[uniffi::export]
pub fn most_coach_about() -> u32 {
    coach::MOST_ABOUT
}

/// How many of them a page takes.
#[uniffi::export]
pub fn coach_about_length(text: String) -> u32 {
    coach::about_length(&text)
}

/// A question is `start_coach_question`, which stores it, then `answer_coach_question`, which asks
/// Claude. The second alone asks again.
#[uniffi::export]
impl Hugin {
    pub fn coach_model(&self) -> Result<ClaudeModel, BridgeError> {
        Ok(coach::model(&self.store())?.into())
    }

    pub fn set_coach_model(&self, model: ClaudeModel) -> Result<(), BridgeError> {
        Ok(coach::set_model(&self.store(), model.into())?)
    }

    /// The questions to offer above the field, the most fitting first.
    pub fn coach_ready(&self, now: DateTime) -> Result<Vec<CoachReady>, BridgeError> {
        let store = self.adapted(day::of(now))?;
        let moment = coach_facts::moment(&store, now)?;
        Ok(coach::ready(&moment).into_iter().map(Into::into).collect())
    }

    /// The question that the result of today's morning check-in leads to. None unless its signal is
    /// amber or red.
    pub fn coach_morning_question(&self, today: Date) -> Result<Option<CoachReady>, BridgeError> {
        let (flag, pain) = coach_facts::morning(&self.store(), today)?;
        Ok(coach::morning_question(flag, pain).map(Into::into))
    }

    /// Whether the plan card asks to review the week.
    pub fn is_coach_review_due(&self, now: DateTime) -> Result<bool, BridgeError> {
        Ok(coach::is_review_due(&self.store(), now)?)
    }

    pub fn dismiss_coach_review(&self, now: DateTime) -> Result<(), BridgeError> {
        Ok(coach::dismiss_review(&self.store(), now)?)
    }

    /// The latest first.
    pub fn coach_conversations(&self) -> Result<Vec<CoachRow>, BridgeError> {
        let rows = coach::conversations(&self.store())?.into_iter();
        Ok(rows
            .map(|row| CoachRow {
                id: row.id,
                title: row.title,
                at: row.at,
                cost: row.dollars,
                is_new: row.is_new,
            })
            .collect())
    }

    /// The conversation to open the chat with, None for a new one. `is_review` says that the plan
    /// card asked to review the week.
    pub fn coach_conversation_to_open(
        &self,
        is_review: bool,
        now: DateTime,
    ) -> Result<Option<String>, BridgeError> {
        let review = is_review.then_some(now);
        Ok(coach::to_open(&self.store(), crate::now(), review)?)
    }

    /// With its cards as they fit the plan at `now`. None once it is deleted.
    pub fn coach_conversation(
        &self,
        id: String,
        now: DateTime,
    ) -> Result<Option<CoachConversation>, BridgeError> {
        let today = day::of(now);
        let store = self.adapted(today)?;
        let conversation = coach::conversation(&store, &id)?;
        conversation
            .map(|conversation| of_conversation(&store, today, conversation))
            .transpose()
    }

    /// Whether a conversation has something new, for a mark at the way to the coach.
    pub fn has_new_coach_answer(&self) -> Result<bool, BridgeError> {
        Ok(coach::has_new(&self.store())?)
    }

    /// Notes that all of the conversation is on screen.
    pub fn see_coach_conversation(&self, id: String) -> Result<(), BridgeError> {
        Ok(coach::see(&self.store(), &id)?)
    }

    pub fn delete_coach_conversation(&self, id: String) -> Result<(), BridgeError> {
        Ok(coach::delete(&self.store(), now(), &id)?)
    }

    /// Stores a question, in place of one without an answer, and returns its conversation. None
    /// begins a new one. `is_review` says that it began as [`CoachReady::ReviewWeek`].
    pub fn start_coach_question(
        &self,
        conversation: Option<String>,
        text: String,
        is_review: bool,
        now: DateTime,
    ) -> Result<String, BridgeError> {
        let new = coach::New {
            conversation: conversation.as_deref(),
            text: &text,
            is_review,
            now,
        };
        Ok(coach::start(
            &self.store(),
            Uuid::now_v7,
            crate::now(),
            new,
        )?)
    }

    /// Has Claude answer the open question of a conversation, and returns once the answer is stored
    /// or was cancelled. Can take minutes; the database is free meanwhile. After an error the
    /// question stays open.
    pub fn answer_coach_question(
        &self,
        key: String,
        agreed: ClaudeAgreed,
        conversation: String,
        now: DateTime,
    ) -> Result<(), BridgeError> {
        agreed.check(Sent::Health)?;
        self.answer(&key, &conversation, now, |_| ())
    }

    /// Gives up waiting for an answer at once. The question stays open, and `answer_coach_question`
    /// returns without an error when its request ends.
    pub fn cancel_coach_question(&self, conversation: String) -> Result<(), BridgeError> {
        Ok(coach::cancel(&self.store(), &conversation)?)
    }

    /// The page about the user.
    pub fn coach_about(&self) -> Result<String, BridgeError> {
        Ok(coach::about(&self.store())?)
    }

    pub fn set_coach_about(&self, text: String) -> Result<(), BridgeError> {
        Ok(coach::set_about(&self.store(), &text)?)
    }

    pub fn accept_coach_about(&self, proposal: String) -> Result<(), BridgeError> {
        Ok(coach::accept(&self.store(), now(), &proposal)?)
    }

    pub fn decline_coach_about(&self, proposal: String) -> Result<(), BridgeError> {
        Ok(coach::decline(&self.store(), now(), &proposal)?)
    }
}

impl Hugin {
    /// `heard` gets each message of Claude as it comes.
    fn answer(
        &self,
        key: &str,
        conversation: &str,
        now: DateTime,
        mut heard: impl FnMut(&Value),
    ) -> Result<(), BridgeError> {
        let attempt = {
            let store = self.store();
            coach::begin(&store, Uuid::now_v7(), crate::now(), conversation)?
        };
        let Some(attempt) = attempt else {
            return Ok(());
        };
        let result = self.attempt(key, conversation, &attempt, now, &mut heard);
        let store = self.store();
        match result {
            Ok(()) => Ok(()),
            // What became of it no longer matters to anyone.
            Err(_) if !attempt.is_wanted(&store)? => Ok(()),
            Err(error) => {
                coach::give_up(&store, &attempt)?;
                Err(error)
            }
        }
    }

    fn attempt(
        &self,
        key: &str,
        conversation: &str,
        attempt: &coach::Attempt,
        now: DateTime,
        heard: &mut impl FnMut(&Value),
    ) -> Result<(), BridgeError> {
        let today = day::of(now);
        let facts = coach_facts::facts(self, now)?;
        let (model, asked) = {
            let store = self.adapted(today)?;
            let outdated = coach_cards::outdated(&store, today, conversation)?;
            let asked = coach::prepare(&store, attempt, &facts, &outdated)?;
            (ClaudeModel::from(coach::model(&store)?), asked)
        };
        let Some(asked) = asked else {
            return Ok(());
        };
        let client = Client::new(key, model.into(), THINKING);
        let answer = coach::ask(
            &asked,
            |request| {
                let before = client.spent();
                let reply = client.send(request);
                // At once, for the app can be closed before the next one is answered.
                note_cost(&self.store(), today, conversation, client.spent() - before)?;
                reply
                    .inspect(&mut *heard)
                    .map_err(|failure| failed(failure, 0.0))
            },
            |period| {
                let past = coach_facts::past(self, period.from, period.to, None, today)?;
                Ok(coach::look_up(&self.store(), &past, today)?)
            },
            |changes| coach_cards::check(&*self.adapted(today)?, today, changes),
            || Ok(attempt.is_wanted(&self.store())?),
        );
        match answer {
            Ok(answer) => {
                let id = Uuid::now_v7;
                let store = self.store();
                Ok(coach::finish(&store, id, crate::now(), &asked, &answer)?)
            }
            Err(Failure::Refused) => Err(BridgeError::CoachRefused),
            Err(Failure::CutOff) => Err(BridgeError::CoachCutOff),
            Err(Failure::Unusable) => Err(BridgeError::ClaudeUnusable {
                cost: client.spent(),
            }),
            Err(Failure::Cancelled) => Ok(()),
            Err(Failure::Other(error)) => Err(error),
        }
    }
}

fn note_cost(store: &Store, today: Date, conversation: &str, cost: f64) -> Result<(), BridgeError> {
    claude::add_cost(store, today, cost).map_err(FoodError::from)?;
    Ok(coach::add_cost(store, conversation, cost)?)
}

impl From<CoachError> for BridgeError {
    fn from(e: CoachError) -> Self {
        match e {
            CoachError::Sqlite(e) => Self::Store(e.to_string()),
            CoachError::Store(e) => e.into(),
            // Its text could hold some of the conversation.
            CoachError::Json(_) => Self::DataDamaged,
            CoachError::QuestionEmpty => Self::CoachQuestionEmpty,
            CoachError::Deleted => Self::CoachConversationDeleted,
            CoachError::AboutTooLong { high } => Self::CoachAboutTooLong { high },
            CoachError::ProposalOutdated => Self::CoachProposalOutdated,
        }
    }
}

same_variants!(ClaudeModel => coach::Model: Sonnet Opus Haiku);
same_variants!(coach::Model => ClaudeModel: Sonnet Opus Haiku);
same_variants!(coach::Decision => CoachDecision: Open Outdated Accepted Declined);
same_variants!(coach::Ready => CoachReady: ReviewWeek Pain BadNight LowHrv HighHeartRate LowBattery
    HardTomorrow TooMuch LessTime NextRace Start Progress);

fn of_conversation(
    store: &Store,
    today: Date,
    conversation: coach::Conversation,
) -> Result<CoachConversation, BridgeError> {
    let exchanges = conversation.exchanges.into_iter();
    let exchanges = exchanges.map(|exchange| {
        Ok(CoachExchange {
            id: exchange.id,
            question: exchange.question,
            at: exchange.at,
            state: state(store, today, exchange.state)?,
        })
    });
    Ok(CoachConversation {
        id: conversation.id,
        cost: conversation.dollars,
        is_new: conversation.is_new,
        is_long: conversation.is_long,
        exchanges: exchanges.collect::<Result<_, BridgeError>>()?,
    })
}

fn state(
    store: &Store,
    today: Date,
    state: coach::State,
) -> Result<CoachExchangeState, BridgeError> {
    Ok(match state {
        coach::State::Open { is_asked } => CoachExchangeState::Open { is_asked },
        coach::State::Answered {
            text,
            looked_up,
            proposals,
            cards,
        } => CoachExchangeState::Answered {
            text,
            looked_up: looked_up
                .into_iter()
                .map(|period| CoachPeriod {
                    from: period.from,
                    to: period.to,
                })
                .collect(),
            proposals: proposals
                .into_iter()
                .map(|proposal| CoachAboutProposal {
                    id: proposal.id,
                    line: proposal.line,
                    replaces: proposal.replaces,
                    decision: proposal.decision.into(),
                })
                .collect(),
            cards: cards
                .into_iter()
                .map(|card| coach_cards::card(store, today, card))
                .collect::<Result<_, _>>()?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::default_settings;

    /// Decides the cards of the last conversation, and returns it to go on with.
    fn last(hugin: &Hugin, after: &str, now: DateTime) -> String {
        let last = hugin.coach_conversations().unwrap().swap_remove(0).id;
        for card in cards(hugin, &last, now) {
            let done = match after {
                "accept" => hugin.accept_coach_card(card.id, card.seen, now),
                "decline" => hugin.decline_coach_card(card.id),
                "take-back" => hugin.take_back_coach_card(card.id, now),
                "go-on" => continue,
                other => panic!("cannot go on with {other}"),
            };
            println!("{after}: {} {done:?}", card.reason);
        }
        last
    }

    fn cards(hugin: &Hugin, conversation: &str, now: DateTime) -> Vec<CoachCard> {
        let conversation = hugin.coach_conversation(conversation.to_owned(), now);
        let exchanges = conversation.unwrap().unwrap().exchanges.into_iter();
        let cards = exchanges.flat_map(|exchange| match exchange.state {
            CoachExchangeState::Answered { cards, .. } => cards,
            CoachExchangeState::Open { .. } => Vec::new(),
        });
        cards.collect()
    }

    /// For `just ask`: shows each message of Claude, with everything it proposes, and then what
    /// became of all cards.
    #[test]
    #[ignore = "asks Claude, which costs money"]
    fn ask_claude() {
        let env = |name: &str| std::env::var(name).unwrap();
        let now: DateTime = env("HUGIN_NOW").parse().unwrap();
        let hugin = Hugin::open(env("HUGIN_DB"), day::of(now), default_settings()).unwrap();
        hugin
            .set_coach_model(match &*env("HUGIN_MODEL") {
                "opus" => ClaudeModel::Opus,
                "sonnet" => ClaudeModel::Sonnet,
                "haiku" => ClaudeModel::Haiku,
                other => panic!("no such model: {other}"),
            })
            .unwrap();
        let key = std::fs::read_to_string(env("HUGIN_CLAUDE_KEY")).unwrap();
        let after = env("HUGIN_AFTER");
        let go_on = (!after.is_empty()).then(|| last(&hugin, &after, now));
        let conversation = hugin
            .start_coach_question(go_on, env("HUGIN_QUESTION"), false, now)
            .unwrap();
        let answer = hugin.answer(&key, &conversation, now, |message| {
            for block in message["content"].as_array().into_iter().flatten() {
                let input = &block["input"];
                match block["type"].as_str() {
                    Some("text") => println!("{}", readable(&block["text"])),
                    Some("tool_use") => println!("{} {input}", block["name"]),
                    _ => {}
                }
            }
            println!("{} {}\n", message["stop_reason"], message["usage"]);
        });
        for card in cards(&hugin, &conversation, now) {
            println!("{:?}: {}\n{}\n", card.state, card.reason, card.seen);
        }
        let conversation = hugin.coach_conversation(conversation, now);
        let conversation = conversation.unwrap().unwrap();
        println!("{answer:?}, ${:.4}", conversation.cost);
    }

    /// The parts of an answer, whatever its schema has.
    fn readable(text: &Value) -> String {
        let text = text.as_str().unwrap_or_default();
        let Ok(Value::Object(parts)) = serde_json::from_str(text) else {
            return text.to_owned();
        };
        let parts = parts.iter().map(|(name, part)| match part {
            Value::String(text) => format!("{name}: {text}"),
            part => format!("{name}: {part:#}"),
        });
        parts.collect::<Vec<_>>().join("\n")
    }
}
