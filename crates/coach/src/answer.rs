//! What an answer has to look like, and reading what Claude sends back. Nothing in it is trusted.

use serde_json::{Value, json};

use crate::about::Line;

/// The JSON of an answer. What the user sees comes in one piece, for what Claude writes before it
/// calls a tool can get lost. An answer that lacks a part of it is read all the same: a
/// conversation keeps the schema it began with.
pub(crate) fn schema() -> Value {
    let object = |properties: Value| {
        let names = properties.as_object().into_iter().flatten();
        let names: Vec<_> = names.map(|(name, _)| name).collect();
        json!({
            "type": "object",
            "required": names,
            "additionalProperties": false,
            "properties": properties,
        })
    };
    let line = object(json!({
        "line": {"type": "string", "description": "The new line, one short sentence."},
        "replaces": {
            "type": ["string", "null"],
            "description": "The line of the page it replaces, word for word. null to add the line.",
        },
    }));
    // Sent and answered in the order of the alphabet, so that the answer comes first.
    object(json!({
        "answer": {
            "type": "string",
            "description": "What the person reads: the whole answer to their question.",
        },
        "page_lines": {
            "type": "array",
            "description": "Proposals for the page about the person, mostly none.",
            "items": line,
        },
    }))
}

/// How a message ended.
#[derive(Debug, PartialEq)]
pub(crate) enum Reply {
    /// The whole answer.
    Whole {
        text: String,
        lines: Vec<Line>,
    },
    /// It wants to know something first.
    Calls(Vec<ToolCall>),
    /// Not by the schema, or without a text. The same request can bring a good one.
    Malformed,
    Refused,
    /// It ran out of tokens.
    CutOff,
    Unusable,
}

#[derive(Debug, PartialEq)]
pub(crate) struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

pub(crate) fn read(message: &Value) -> Reply {
    let blocks = || message["content"].as_array().into_iter().flatten();
    match message["stop_reason"].as_str() {
        Some("end_turn") => {
            let texts = blocks().filter(|block| block["type"] == "text");
            let last = texts.filter_map(|block| block["text"].as_str()).next_back();
            last.and_then(whole).unwrap_or(Reply::Malformed)
        }
        Some("tool_use") => {
            let calls = blocks().filter(|block| block["type"] == "tool_use");
            let calls = calls.map(|block| {
                Some(ToolCall {
                    id: block["id"].as_str()?.to_owned(),
                    name: block["name"].as_str()?.to_owned(),
                    input: block["input"].clone(),
                })
            });
            match calls.collect::<Option<Vec<_>>>() {
                Some(calls) if !calls.is_empty() => Reply::Calls(calls),
                _ => Reply::Unusable,
            }
        }
        Some("schema_enforcement_failed") => Reply::Malformed,
        Some("refusal") => Reply::Refused,
        Some("max_tokens" | "model_context_window_exceeded") => Reply::CutOff,
        _ => Reply::Unusable,
    }
}

/// None without a text.
fn whole(json: &str) -> Option<Reply> {
    let answer: Value = serde_json::from_str(json).ok()?;
    let text = answer["answer"].as_str()?.trim();
    let lines = answer["page_lines"].as_array().into_iter().flatten();
    let lines = lines.map(|line| Line {
        line: line["line"].as_str().unwrap_or_default().to_owned(),
        replaces: line["replaces"].as_str().map(str::to_owned),
    });
    (!text.is_empty()).then(|| Reply::Whole {
        text: text.to_owned(),
        lines: lines.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_message_is_an_answer() {
        let read = |stop_reason: &str, content: Value| {
            read(&json!({"type": "message", "stop_reason": stop_reason, "content": content}))
        };
        let thinking = json!({"type": "thinking", "thinking": "", "signature": "x"});
        let says = |text: &str| json!([thinking, {"type": "text", "text": text}]);
        let answer = |text: &str, line: Value| {
            says(&json!({"answer": text, "page_lines": [line]}).to_string())
        };
        let good = answer(
            " Rest today.\n",
            json!({"line": "Runs early", "replaces": null}),
        );
        let line = Line {
            line: "Runs early".to_owned(),
            replaces: None,
        };
        assert_eq!(
            read("end_turn", good.clone()),
            Reply::Whole {
                text: "Rest today.".to_owned(),
                lines: vec![line],
            }
        );
        // As from a conversation of an older version.
        assert!(matches!(
            read("end_turn", says(r#"{"answer": "Rest."}"#)),
            Reply::Whole { lines, .. } if lines.is_empty()
        ));
        for malformed in [
            json!([thinking]),
            says("Rest today."),
            says(r#"{"answer": "Re"#),
            says(r#"{"page_lines": []}"#),
            answer(" ", json!({})),
        ] {
            assert_eq!(read("end_turn", malformed), Reply::Malformed);
        }
        assert_eq!(
            read("schema_enforcement_failed", good.clone()),
            Reply::Malformed
        );
        assert_eq!(read("refusal", good.clone()), Reply::Refused);
        assert_eq!(read("max_tokens", good.clone()), Reply::CutOff);
        assert_eq!(read("something_new", good.clone()), Reply::Unusable);
        assert_eq!(read("tool_use", good), Reply::Unusable);
        let call = json!({"type": "tool_use", "id": "a", "name": "look", "input": {"from": 1}});
        assert_eq!(
            read("tool_use", json!([thinking, call])),
            Reply::Calls(vec![ToolCall {
                id: "a".to_owned(),
                name: "look".to_owned(),
                input: json!({"from": 1}),
            }])
        );
        // One that is cut off is never run.
        assert_eq!(read("max_tokens", json!([call])), Reply::CutOff);
        assert_eq!(super::read(&json!("<html>")), Reply::Unusable);
    }
}
