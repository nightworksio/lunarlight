//! Anthropic's Messages API: `POST <base>/messages`, the instructions in
//! `system`, and the answer held to the schema by `output_config.format`,
//! which every model takes, so no tool is forced to carry it.
//!
//! <https://platform.claude.com/docs/en/build-with-claude/structured-outputs>
//! and <https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons>.

use lunarlight_http::Request;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{Said, Usage};
use crate::api::{ANTHROPIC_VERSION, Api, Limits};
use crate::ask::{Ask, Part, Role};
use crate::error::{InferError, Kind};
use crate::write::{KeyIn, base64, post, shape, total};

/// The request asking `ask` of Anthropic's API.
///
/// # Errors
///
/// [`Kind::Unsupported`] where it sets a temperature, which the version
/// the requests are written for refuses on every model.
pub(crate) fn request(api: &Api, ask: &Ask) -> Result<Request, InferError> {
    if ask.at_temperature().is_some() {
        return Err(InferError::new(Kind::Unsupported));
    }
    let messages: Vec<Value> = ask
        .messages()
        .iter()
        .map(|message| {
            let content: Vec<Value> = message
                .parts()
                .iter()
                .map(|part| match part {
                    Part::Text(text) => json!({ "type": "text", "text": text }),
                    Part::Image(image) => json!({
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "media_type": image.kind().media_type(),
                            "data": base64(image),
                        },
                    }),
                })
                .collect();
            let role = match message.role() {
                Role::User => "user",
                Role::Model => "assistant",
            };
            json!({ "role": role, "content": content })
        })
        .collect();
    let mut body = json!({
        "model": ask.model(),
        "max_tokens": ask.most_tokens(),
        "messages": messages,
        "output_config": {
            "format": { "type": "json_schema", "schema": ask.schema().value() },
        },
    });
    if let (Some(system), Some(fields)) = (ask.instructions(), body.as_object_mut()) {
        fields.insert("system".to_owned(), Value::from(system));
    }
    Ok(post(
        api,
        "/messages",
        &body,
        &[("anthropic-version", ANTHROPIC_VERSION)],
        KeyIn::Header("x-api-key"),
    ))
}

#[derive(Deserialize)]
struct Message {
    model: Option<String>,
    #[serde(default)]
    content: Vec<Block>,
    stop_reason: Option<String>,
    usage: Option<Counted>,
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Counted {
    #[serde(rename = "input_tokens")]
    input: Option<u64>,
    #[serde(rename = "output_tokens")]
    output: Option<u64>,
    #[serde(rename = "cache_creation_input_tokens")]
    cache_written: Option<u64>,
    #[serde(rename = "cache_read_input_tokens")]
    cache_read: Option<u64>,
}

/// What Anthropic's answer holds: the first text block, after any thinking.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not a message; [`Kind::Refused`] where
/// the model declined, quoting what it said; [`Kind::CutOff`] at the most
/// tokens; [`Kind::ContextTooLong`] where the model's context filled.
pub(crate) fn said(envelope: Value, limits: &Limits) -> Result<Said, InferError> {
    let message: Message = shape(envelope)?;
    let text = message
        .content
        .into_iter()
        .find(|block| block.kind == "text")
        .and_then(|block| block.text);
    let said = Said {
        text,
        stop: message.stop_reason,
        usage: message.usage.map(|counted| Usage {
            input: total(&[counted.input, counted.cache_written, counted.cache_read]),
            output: total(&[counted.output]),
        }),
        model: message.model,
    };
    let kind = match said.stop.as_deref() {
        Some("refusal") => Kind::Refused,
        Some("max_tokens") => Kind::CutOff,
        Some("model_context_window_exceeded") => Kind::ContextTooLong,
        _ => return Ok(said),
    };
    let words = (kind == Kind::Refused)
        .then_some(said.text.as_deref())
        .flatten();
    Err(said.refusal(kind, words, limits))
}
