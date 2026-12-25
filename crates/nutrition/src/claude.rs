//! The HTTP client of the Claude API. A request holds the photo or text of the user and what is
//! asked about it, nothing else, or what the bridge passes on of another module. Neither the key
//! nor what was sent is ever stored or part of an error.

use std::cell::Cell;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hugin_store::{Store, StoreError, setting};
use jiff::civil::Date;
use serde_json::{Value, json};
use ureq::http::Response;
use ureq::{Agent, Body, Error};

use crate::net;

const HOST: &str = match TEST_HOST {
    Some(host) => host,
    None => "https://api.anthropic.com/v1",
};
/// `tools/fake-claude.py`, for a debug build with `HUGIN_CLAUDE_HOST` set. A release build ignores it.
const TEST_HOST: Option<&str> = if cfg!(debug_assertions) {
    option_env!("HUGIN_CLAUDE_HOST")
} else {
    None
};
const VERSION: &str = "2026-10-21";

/// Thinking counts too. Only what is used is paid for.
const MOST_TOKENS: u32 = 16_000;

/// How the message starts once a limit is reached that the user set in the Claude Console.
const OWN_LIMIT: [&str; 2] = [
    "You have reached your specified API usage limits",
    "You have reached your specified workspace API usage limits",
];

/// How a message goes on after its start if the workspace may not use the model, because it does not
/// let Anthropic keep data for 30 days. Its type is that of any bad request.
const RETENTION: &str = "must have data retention enabled";

/// Why there is no answer. None of it holds the key, the photo, the text or an answer.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Failure {
    #[error("no connection")]
    Offline,
    #[error("Claude rejects the key")]
    KeyRejected,
    /// The credit is used up, or as much is spent as the account may in a month.
    #[error("no credit")]
    NoCredit,
    #[error("too many requests")]
    TooManyRequests,
    #[error("the key cannot use this model")]
    ModelUnavailable,
    /// The model is only for workspaces that let Anthropic keep data for 30 days.
    #[error("the workspace keeps no data")]
    RetentionNeeded,
    #[error("Claude does not answer as expected")]
    NotAnswering,
    /// Claude refused, was cut off, or its answer makes no sense. Asking again can help.
    #[error("the answer is unusable")]
    Unusable,
    /// No nutrition table on the photo, or no food in the photo and text.
    #[error("nothing was found")]
    NothingFound,
    #[error("the user did not agree to send this")]
    NotAgreed,
}

/// What a request sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// The photo and text of a label or meal.
    Food,
    /// Health data, the training and what the user wrote, with a question to the coach.
    Health,
}

/// What the user agreed to send. One never includes the other: who agreed to only one is asked
/// again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreed {
    pub food: bool,
    pub health: bool,
}

impl Agreed {
    /// To be asked before anything is put together or sent.
    pub fn check(self, sent: Sent) -> Result<(), Failure> {
        let is_agreed = match sent {
            Sent::Food => self.food,
            Sent::Health => self.health,
        };
        is_agreed.then_some(()).ok_or(Failure::NotAgreed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Model {
    #[default]
    Sonnet,
    Opus,
    Haiku,
}

impl Model {
    const ALL: [Self; 3] = [Self::Sonnet, Self::Opus, Self::Haiku];

    /// How it is stored: the choice outlives the version behind it.
    fn name(self) -> &'static str {
        match self {
            Self::Sonnet => "sonnet",
            Self::Opus => "opus",
            Self::Haiku => "haiku",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Sonnet => "claude-sonnet-5-6",
            Self::Opus => "claude-opus-5-6",
            Self::Haiku => "claude-haiku-5-5",
        }
    }

    /// For a request of `tokens`: only Haiku costs more for a long one.
    fn prices(self, tokens: f64) -> Prices {
        let (input, cached, output) = match self {
            Self::Sonnet => (2.0, 0.1, 10.0),
            Self::Opus => (4.0, 0.2, 20.0),
            Self::Haiku if tokens > 100_000.0 => (0.5, 0.05, 2.5),
            Self::Haiku => (0.1, 0.01, 0.5),
        };
        Prices {
            input,
            cached,
            output,
        }
    }
}

/// In dollars for a million tokens.
struct Prices {
    input: f64,
    /// Read from the cache.
    cached: f64,
    output: f64,
}

/// What a token costs that is also kept for the next five minutes.
const CACHE_WRITE: f64 = 1.25;

/// How long an answer to one photo or text may take.
pub const READING: Duration = Duration::from_secs(180);

const MODEL: &str = "claude_model";

/// The one that is asked.
pub fn model(store: &Store) -> Result<Model, StoreError> {
    let model = setting::read(store.conn(), MODEL, |name| {
        Model::ALL.into_iter().find(|model| model.name() == name)
    })?;
    Ok(model.unwrap_or_default())
}

pub fn set_model(store: &Store, model: Model) -> Result<(), StoreError> {
    setting::write(store.conn(), MODEL, model.name())
}

/// One key's access to Claude. It has no `Debug`, for it holds the key.
pub struct Client {
    agent: Agent,
    key: String,
    model: Model,
    spent: Cell<f64>,
}

/// What Claude is asked.
pub(crate) struct Question<'a> {
    pub instructions: &'static str,
    /// The JSON schema of the answer.
    pub schema: Value,
    /// A JPEG.
    pub photo: Option<&'a [u8]>,
    pub text: Option<&'a str>,
}

impl Client {
    /// `patience` is how long one request may take in all.
    pub fn new(key: &str, model: Model, patience: Duration) -> Self {
        let config = Agent::config_builder()
            .https_only(TEST_HOST.is_none())
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent("Hugin")
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_send_body(Some(Duration::from_secs(60)))
            .timeout_global(Some(patience));
        Self {
            agent: config.build().new_agent(),
            key: key.trim().to_owned(),
            model,
            spent: Cell::new(0.0),
        }
    }

    /// Whether the key works and can use the model. This is free, and says nothing about credit.
    pub fn check(&self) -> Result<(), Failure> {
        let url = format!("{HOST}/models/{}", self.model.id());
        let request = self.agent.get(url).header("x-api-key", self.key()?);
        let (status, body) = read(request.header("anthropic-version", VERSION).call())?;
        let model = answer(status, &body)?;
        let is_model = model["type"] == "model";
        is_model.then_some(()).ok_or(Failure::NotAnswering)
    }

    /// The answer by the schema of the question.
    pub(crate) fn ask(&self, question: &Question) -> Result<Value, Failure> {
        content(&self.send(message(question))?)
    }

    /// The message that answers `request`, which names no model, however it ended.
    pub fn send(&self, mut request: Value) -> Result<Value, Failure> {
        request["model"] = self.model.id().into();
        let http = self
            .agent
            .post(format!("{HOST}/messages"))
            .header("x-api-key", self.key()?)
            .header("anthropic-version", VERSION)
            .header("Content-Type", "application/json");
        let (status, body) = read(http.send(request.to_string()))?;
        let message = answer(status, &body)?;
        self.spent
            .update(|spent| spent + cost(self.model, &message));
        Ok(message)
    }

    /// About how many dollars the answers so far cost, by the list prices. Those that failed cost
    /// too. For [`add_cost`], which takes each dollar once.
    pub fn spent(&self) -> f64 {
        self.spent.get()
    }

    /// What cannot be sent in a header cannot be a key.
    fn key(&self) -> Result<&str, Failure> {
        let is_key = !self.key.is_empty() && self.key.bytes().all(|b| b.is_ascii_graphic());
        is_key.then_some(&*self.key).ok_or(Failure::KeyRejected)
    }
}

/// The schema of an object with every property required. They are sent and answered in the order of
/// the alphabet, which for a meal has a food named before its values.
pub(crate) fn object(properties: Value) -> Value {
    let names = properties.as_object().into_iter().flatten();
    let names: Vec<_> = names.map(|(name, _)| name).collect();
    json!({
        "type": "object",
        "required": names,
        "additionalProperties": false,
        "properties": properties,
    })
}

fn message(question: &Question) -> Value {
    let photo = question.photo.map(|jpeg| {
        json!({
            "type": "image",
            "source": {
                "type": "base64", "media_type": "image/jpeg", "data": STANDARD.encode(jpeg),
            },
        })
    });
    let text = question
        .text
        .map(|text| json!({"type": "text", "text": text}));
    let content: Vec<_> = photo.into_iter().chain(text).collect();
    json!({
        "max_tokens": MOST_TOKENS,
        "system": question.instructions,
        "messages": [{"role": "user", "content": content}],
        "output_config": {
            "effort": "medium",
            "format": {"type": "json_schema", "schema": question.schema},
        },
    })
}

fn read(response: Result<Response<Body>, Error>) -> Result<(u16, String), Failure> {
    let of_transport = |error: &Error| {
        if net::is_offline(error) {
            Failure::Offline
        } else {
            Failure::NotAnswering
        }
    };
    let mut response = response.map_err(|e| of_transport(&e))?;
    let body = response.body_mut().with_config().limit(5 << 20);
    let text = body.read_to_string().map_err(|e| of_transport(&e))?;
    Ok((response.status().as_u16(), text))
}

fn answer(status: u16, body: &str) -> Result<Value, Failure> {
    // Not JSON: the sign-in page of a hotel's network, or a server in front of the API.
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    if status == 200 && body.is_object() {
        return Ok(body);
    }
    let error = &body["error"];
    // The only failures that their message alone tells apart.
    let message = error["message"].as_str().unwrap_or_default();
    let is_over_own_limit = OWN_LIMIT.iter().any(|start| message.starts_with(start));
    let needs_retention = message.contains(RETENTION);
    Err(
        match (
            error["type"].as_str(),
            error["details"]["error_code"].as_str(),
        ) {
            (Some("billing_error"), _)
            | (_, Some("enforced_spend_limit_reached" | "contract_spend_limit_reached")) => {
                Failure::NoCredit
            }
            (Some("invalid_request_error"), _) if is_over_own_limit => Failure::NoCredit,
            (Some("invalid_request_error"), _) if needs_retention => Failure::RetentionNeeded,
            (Some("authentication_error" | "permission_error"), _) => Failure::KeyRejected,
            (Some("not_found_error"), _) => Failure::ModelUnavailable,
            _ if status == 429 => Failure::TooManyRequests,
            _ => Failure::NotAnswering,
        },
    )
}

/// The JSON in a message, once it is whole. Any other end can leave JSON that only looks right.
fn content(message: &Value) -> Result<Value, Failure> {
    if message["type"] != "message" {
        return Err(Failure::NotAnswering);
    }
    if message["stop_reason"] != "end_turn" {
        return Err(Failure::Unusable);
    }
    let blocks = message["content"].as_array().into_iter().flatten();
    let text = blocks
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .next_back();
    text.and_then(|text| serde_json::from_str(text).ok())
        .ok_or(Failure::Unusable)
}

fn cost(model: Model, message: &Value) -> f64 {
    let tokens = |name: &str| message["usage"][name].as_f64().unwrap_or_default();
    let (new, kept) = (
        tokens("input_tokens"),
        tokens("cache_creation_input_tokens"),
    );
    let cached = tokens("cache_read_input_tokens");
    let prices = model.prices(new + kept + cached);
    let read = (new + kept * CACHE_WRITE) * prices.input + cached * prices.cached;
    (read + tokens("output_tokens") * prices.output) / 1e6
}

/// What Claude cost, in dollars.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Costs {
    pub month: f64,
    pub total: f64,
}

pub fn add_cost(store: &Store, today: Date, dollars: f64) -> Result<(), rusqlite::Error> {
    if dollars > 0.0 {
        store.conn().execute(
            "INSERT INTO claude_cost (month, dollars) VALUES (?1, ?2)
             ON CONFLICT (month) DO UPDATE SET dollars = dollars + excluded.dollars",
            (month(today), dollars),
        )?;
    }
    Ok(())
}

pub fn costs(store: &Store, today: Date) -> Result<Costs, rusqlite::Error> {
    store.conn().query_row(
        "SELECT total(dollars) FILTER (WHERE month = ?1), total(dollars) FROM claude_cost",
        [month(today)],
        |row| {
            Ok(Costs {
                month: row.get(0)?,
                total: row.get(1)?,
            })
        },
    )
}

fn month(day: Date) -> String {
    day.strftime("%Y-%m").to_string()
}

/// A message as the API sends it, for the tests of what reads the JSON in it.
#[cfg(test)]
pub(crate) fn answered(stop_reason: &str, text: &str) -> Result<Value, Failure> {
    let message = json!({
        "type": "message", "role": "assistant", "stop_reason": stop_reason,
        "content": [
            {"type": "thinking", "thinking": "", "signature": "x"},
            {"type": "text", "text": text},
        ],
    });
    content(&answer(200, &message.to_string())?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::fixture::Fixture;

    #[test]
    fn the_chosen_model_comes_back() {
        let store = Store::open_in_memory(&[setting::MIGRATIONS]).unwrap();
        assert_eq!(model(&store).unwrap(), Model::Sonnet);
        for chosen in Model::ALL {
            set_model(&store, chosen).unwrap();
            assert_eq!(model(&store).unwrap(), chosen);
        }
    }

    #[test]
    fn agreeing_to_one_part_never_covers_the_other() {
        let food = Agreed {
            food: true,
            health: false,
        };
        assert_eq!(food.check(Sent::Food), Ok(()));
        assert_eq!(food.check(Sent::Health), Err(Failure::NotAgreed));
        let health = Agreed {
            food: false,
            health: true,
        };
        assert_eq!(health.check(Sent::Health), Ok(()));
        assert_eq!(health.check(Sent::Food), Err(Failure::NotAgreed));
    }

    #[test]
    fn only_a_whole_answer_counts() {
        assert_eq!(answered("end_turn", r#"{"a": 1}"#), Ok(json!({"a": 1})));
        // Whole JSON too, for a cut-off list can look complete.
        for stop_reason in ["refusal", "max_tokens", "schema_enforcement_failed", "new"] {
            assert_eq!(answered(stop_reason, "{}"), Err(Failure::Unusable));
        }
        for text in ["", r#"{"a": "#, "I cannot read this."] {
            assert_eq!(answered("end_turn", text), Err(Failure::Unusable));
        }
        let empty = json!({"type": "message", "stop_reason": "end_turn", "content": []});
        assert_eq!(content(&empty), Err(Failure::Unusable));
        assert_eq!(content(&json!({})), Err(Failure::NotAnswering));
    }

    #[test]
    fn errors_are_told_apart() {
        let failure = |status, kind: &str, code: Option<&str>| {
            let error = json!({"type": kind, "message": "", "details": {"error_code": code}});
            answer(
                status,
                &json!({"type": "error", "error": error}).to_string(),
            )
            .unwrap_err()
        };
        let rate = "rate_limit_error";
        let compiling = Some("schema_compilation_rate_limit_exceeded");
        for (status, kind, code, expected) in [
            (401, "authentication_error", None, Failure::KeyRejected),
            (403, "permission_error", None, Failure::KeyRejected),
            (402, "billing_error", None, Failure::NoCredit),
            (
                429,
                rate,
                Some("enforced_spend_limit_reached"),
                Failure::NoCredit,
            ),
            (429, rate, None, Failure::TooManyRequests),
            (429, rate, compiling, Failure::TooManyRequests),
            (404, "not_found_error", None, Failure::ModelUnavailable),
            (400, "invalid_request_error", None, Failure::NotAnswering),
            (529, "overloaded_error", None, Failure::NotAnswering),
        ] {
            assert_eq!(failure(status, kind, code), expected, "{status} {kind}");
        }
        for (message, expected) in [
            (
                "You have reached your specified API usage limits. You will",
                Failure::NoCredit,
            ),
            (
                "You have reached your specified workspace API usage limits.",
                Failure::NoCredit,
            ),
            (
                "messages: You have reached your specified API usage limits",
                Failure::NotAnswering,
            ),
            (
                "In order to access this model, your organization or workspace must have data \
                 retention enabled.",
                Failure::RetentionNeeded,
            ),
        ] {
            let error = json!({"type": "invalid_request_error", "message": message});
            let answer = answer(400, &json!({"error": error}).to_string());
            assert_eq!(answer, Err(expected), "{message}");
        }
        for (status, page) in [(200, "<html>"), (403, "<html>"), (200, "null")] {
            assert_eq!(answer(status, page), Err(Failure::NotAnswering));
        }
        assert_eq!(answer(429, ""), Err(Failure::TooManyRequests));
    }

    #[test]
    fn costs_add_up_by_month() {
        let message = json!({"usage": {"input_tokens": 3000, "output_tokens": 500}});
        let dollars = |model| (cost(model, &message) * 1e6).round();
        assert_eq!(dollars(Model::Sonnet), 11_000.0);
        assert_eq!(dollars(Model::Opus), 22_000.0);
        assert_eq!(dollars(Model::Haiku), 550.0);
        assert_eq!(cost(Model::Sonnet, &json!({})), 0.0);

        let message = |cached: u32| {
            json!({"usage": {
                "input_tokens": 1000, "cache_creation_input_tokens": 4000,
                "cache_read_input_tokens": cached, "output_tokens": 500,
            }})
        };
        let dollars = |model, cached| (cost(model, &message(cached)) * 1e6).round();
        assert_eq!(dollars(Model::Sonnet, 10_000), 18_000.0);
        assert_eq!(dollars(Model::Opus, 10_000), 36_000.0);
        assert_eq!(dollars(Model::Haiku, 95_000), 1_800.0);
        assert_eq!(dollars(Model::Haiku, 96_000), 9_050.0);

        let store = Fixture::empty_store().store;
        let (december, january) = (date(2026, 12, 31), date(2027, 1, 1));
        let costs = |day| costs(&store, day).unwrap();
        let (month, total) = (0.0, 0.0);
        assert_eq!(costs(january), Costs { month, total });
        for (day, dollars) in [(december, 0.25), (december, 0.5), (january, 1.0)] {
            add_cost(&store, day, dollars).unwrap();
        }
        let total = 1.75;
        assert_eq!(costs(december), Costs { month: 0.75, total });
        assert_eq!(costs(january), Costs { month: 1.0, total });
    }

    #[test]
    fn a_request_holds_nothing_but_the_question() {
        let question = Question {
            instructions: "Read it.",
            schema: json!({"type": "object"}),
            photo: Some(&[0xff, 0xd8, 0xff]),
            text: Some("Brot"),
        };
        let expected = json!({
            "max_tokens": 16000,
            "system": "Read it.",
            "messages": [{"role": "user", "content": [
                {"type": "image", "source": {
                    "type": "base64", "media_type": "image/jpeg", "data": "/9j/",
                }},
                {"type": "text", "text": "Brot"},
            ]}],
            "output_config": {
                "effort": "medium",
                "format": {"type": "json_schema", "schema": {"type": "object"}},
            },
        });
        assert_eq!(message(&question), expected);
    }
}
