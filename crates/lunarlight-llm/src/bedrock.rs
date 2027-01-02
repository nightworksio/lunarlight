//! Amazon Bedrock's Converse API: `POST <base>/model/<model>/converse`, the
//! instructions in `system`, and the answer held to the schema by
//! `outputConfig.textFormat`, which writes the schema as a string.
//!
//! The model's id is percent-encoded in the path, each byte but an
//! unreserved one, as an inference profile's ARN holds `:` and `/`. A
//! signature's canonical path encodes it once more, which
//! `lunarlight_aws::Signer` does under its standard rules.
//!
//! <https://docs.aws.amazon.com/bedrock/latest/APIReference/API_runtime_Converse.html>
//! and <https://docs.aws.amazon.com/bedrock/latest/userguide/structured-output.html>.

use lunarlight_http::{Request, encode_segment};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{Said, Usage};
use crate::api::{Api, Limits};
use crate::ask::{Ask, Part, Role};
use crate::error::{InferError, Kind};
use crate::write::{KeyIn, base64, post, shape, total};

/// The request asking `ask` of Bedrock's runtime, left unsigned where the
/// API has no key.
pub(crate) fn request(api: &Api, ask: &Ask) -> Request {
    let messages: Vec<Value> = ask
        .messages()
        .iter()
        .map(|message| {
            let content: Vec<Value> = message
                .parts()
                .iter()
                .map(|part| match part {
                    Part::Text(text) => json!({ "text": text }),
                    Part::Image(image) => json!({ "image": {
                        "format": image.kind().name(),
                        "source": { "bytes": base64(image) },
                    } }),
                })
                .collect();
            let role = match message.role() {
                Role::User => "user",
                Role::Model => "assistant",
            };
            json!({ "role": role, "content": content })
        })
        .collect();
    let mut inference = json!({ "maxTokens": ask.most_tokens() });
    if let (Some(temperature), Some(fields)) = (ask.at_temperature(), inference.as_object_mut()) {
        fields.insert("temperature".to_owned(), Value::from(temperature));
    }
    let schema = ask.schema();
    let mut body = json!({
        "messages": messages,
        "inferenceConfig": inference,
        "outputConfig": { "textFormat": {
            "type": "json_schema",
            "structure": { "jsonSchema": {
                "name": schema.name(),
                "schema": schema.canonical(),
            } },
        } },
    });
    if let (Some(system), Some(fields)) = (ask.instructions(), body.as_object_mut()) {
        fields.insert("system".to_owned(), json!([{ "text": system }]));
    }
    let path = format!("/model/{}/converse", encode_segment(ask.model()));
    post(api, &path, &body, &[], KeyIn::Bearer)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conversed {
    output: Option<Output>,
    stop_reason: Option<String>,
    usage: Option<Counted>,
    trace: Option<Trace>,
}

#[derive(Deserialize)]
struct Output {
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    text: Option<String>,
}

#[derive(Deserialize)]
struct Counted {
    #[serde(rename = "inputTokens")]
    input: Option<u64>,
    #[serde(rename = "outputTokens")]
    output: Option<u64>,
    #[serde(rename = "cacheReadInputTokens")]
    cache_read: Option<u64>,
    #[serde(rename = "cacheWriteInputTokens")]
    cache_written: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    prompt_router: Option<Routed>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Routed {
    invoked_model_id: Option<String>,
}

/// What Bedrock's answer holds: the first text block, after any reasoning,
/// answered by the model a prompt router chose where one chose.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not a conversation's answer;
/// [`Kind::Refused`] where a content filter or a guardrail stopped it,
/// quoting what the model said; [`Kind::CutOff`] at the most tokens;
/// [`Kind::ContextTooLong`] where the model's context filled; and
/// [`Kind::NotJson`] where Bedrock says the model's output is malformed.
pub(crate) fn said(envelope: Value, limits: &Limits) -> Result<Said, InferError> {
    let conversed: Conversed = shape(envelope)?;
    let text = conversed
        .output
        .and_then(|output| output.message)
        .and_then(|message| message.content.into_iter().find_map(|block| block.text));
    let said = Said {
        text,
        stop: conversed.stop_reason,
        usage: conversed.usage.map(|counted| Usage {
            input: total(&[counted.input, counted.cache_read, counted.cache_written]),
            output: total(&[counted.output]),
        }),
        model: conversed
            .trace
            .and_then(|trace| trace.prompt_router)
            .and_then(|routed| routed.invoked_model_id),
    };
    let kind = match said.stop.as_deref() {
        Some("content_filtered" | "guardrail_intervened") => Kind::Refused,
        Some("max_tokens") => Kind::CutOff,
        Some("model_context_window_exceeded") => Kind::ContextTooLong,
        Some("malformed_model_output") => Kind::NotJson,
        _ => return Ok(said),
    };
    let words = matches!(kind, Kind::Refused | Kind::NotJson)
        .then_some(said.text.as_deref())
        .flatten();
    Err(said.refusal(kind, words, limits))
}
