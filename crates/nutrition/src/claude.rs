//! The HTTP client of the Claude API. A request holds the photo or text of the user and what is
//! asked about it, nothing else. Neither the key nor the photo is ever stored or part of an error.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use ureq::http::Response;
use ureq::{Agent, Body, Error};

use crate::net;

const HOST: &str = "https://api.anthropic.com/v1";
const VERSION: &str = "2026-10-21";

/// Thinking counts too. Only what is used is paid for.
const MOST_TOKENS: u32 = 16_000;

/// How the message starts once a limit is reached that the user set in the Claude Console.
const OWN_LIMIT: [&str; 2] = [
    "You have reached your specified API usage limits",
    "You have reached your specified workspace API usage limits",
];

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
    #[error("Claude does not answer as expected")]
    NotAnswering,
    /// Claude refused, was cut off, or its answer makes no sense. Asking again can help.
    #[error("the answer is unusable")]
    Unusable,
    /// No nutrition table on the photo, or no food in the photo and text.
    #[error("nothing was found")]
    NothingFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Model {
    #[default]
    Sonnet,
    Opus,
    Haiku,
}

impl Model {
    fn id(self) -> &'static str {
        match self {
            Self::Sonnet => "claude-sonnet-5-6",
            Self::Opus => "claude-opus-5-6",
            Self::Haiku => "claude-haiku-5-5",
        }
    }
}

/// One key's access to Claude. It has no `Debug`, for it holds the key.
pub struct Client {
    agent: Agent,
    key: String,
    model: Model,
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
    pub fn new(key: &str, model: Model) -> Self {
        let config = Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent("Hugin")
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_send_body(Some(Duration::from_secs(60)))
            .timeout_global(Some(Duration::from_secs(180)));
        Self {
            agent: config.build().new_agent(),
            key: key.trim().to_owned(),
            model,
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
        let request = self
            .agent
            .post(format!("{HOST}/messages"))
            .header("x-api-key", self.key()?)
            .header("anthropic-version", VERSION)
            .header("Content-Type", "application/json");
        let (status, body) = read(request.send(message(self.model, question).to_string()))?;
        content(&answer(status, &body)?)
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

fn message(model: Model, question: &Question) -> Value {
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
        "model": model.id(),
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
    // The only failure that its message alone tells apart.
    let is_over_own_limit = error["message"]
        .as_str()
        .is_some_and(|message| OWN_LIMIT.iter().any(|start| message.starts_with(start)));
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
    use super::*;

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
    fn a_request_holds_nothing_but_the_question() {
        let question = Question {
            instructions: "Read it.",
            schema: json!({"type": "object"}),
            photo: Some(&[0xff, 0xd8, 0xff]),
            text: Some("Brot"),
        };
        let expected = json!({
            "model": "claude-sonnet-5-6",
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
        assert_eq!(message(Model::default(), &question), expected);
    }
}
