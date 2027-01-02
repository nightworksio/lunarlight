//! Gemini's `generateContent`: `POST <base>/models/<model>:generateContent`,
//! the instructions in `systemInstruction`, and the answer held to the
//! schema by `responseJsonSchema` with `responseMimeType` of JSON.
//!
//! `responseJsonSchema` takes JSON Schema as it is written. The older
//! `responseSchema` takes an `OpenAPI` subset that has no
//! `additionalProperties` and writes a value that may be `null` with
//! `nullable`, so a schema in the subset every other provider takes would
//! have to be rewritten for it; Gemini's reference marks it as the internal
//! one.
//!
//! <https://ai.google.dev/gemini-api/docs/structured-output> and
//! <https://ai.google.dev/api/generate-content>.

use lunarlight_http::{Request, encode_segment, is_segment_value, media};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{Said, Usage};
use crate::api::{Api, Limits};
use crate::ask::{Ask, Part, Role};
use crate::error::{InferError, Kind};
use crate::write::{KeyIn, base64, post, shape, total};

/// Why a candidate stopped where a filter stopped it, by Gemini's word.
const FILTERED: [&str; 10] = [
    "SAFETY",
    "RECITATION",
    "LANGUAGE",
    "BLOCKLIST",
    "PROHIBITED_CONTENT",
    "SPII",
    "IMAGE_SAFETY",
    "IMAGE_PROHIBITED_CONTENT",
    "ESCALATION",
    "PUP_LIMITED_DISABLED",
];

/// How Gemini names its models in its own list of them, `models/` before
/// the id, which a caller may copy from there.
const NAMED: &str = "models/";

/// The request asking `ask` of Gemini's API, the model in its path, without
/// the `models/` Gemini writes before it, since the path holds that once.
///
/// # Errors
///
/// [`Kind::BadModel`] where the id is nothing a path can hold once
/// `models/` is taken off it.
pub(crate) fn request(api: &Api, ask: &Ask) -> Result<Request, InferError> {
    let model = ask.model().strip_prefix(NAMED).unwrap_or(ask.model());
    if !is_segment_value(model) {
        return Err(InferError::new(Kind::BadModel));
    }
    let contents: Vec<Value> = ask
        .messages()
        .iter()
        .map(|message| {
            let parts: Vec<Value> = message
                .parts()
                .iter()
                .map(|part| match part {
                    Part::Text(text) => json!({ "text": text }),
                    Part::Image(image) => json!({ "inlineData": {
                        "mimeType": image.kind().media_type(),
                        "data": base64(image),
                    } }),
                })
                .collect();
            let role = match message.role() {
                Role::User => "user",
                Role::Model => "model",
            };
            json!({ "role": role, "parts": parts })
        })
        .collect();
    let mut config = json!({
        "responseMimeType": media::JSON,
        "responseJsonSchema": ask.schema().value(),
        "maxOutputTokens": ask.most_tokens(),
    });
    if let (Some(temperature), Some(fields)) = (ask.at_temperature(), config.as_object_mut()) {
        fields.insert("temperature".to_owned(), Value::from(temperature));
    }
    let mut body = json!({ "contents": contents, "generationConfig": config });
    if let (Some(system), Some(fields)) = (ask.instructions(), body.as_object_mut()) {
        fields.insert(
            "systemInstruction".to_owned(),
            json!({ "parts": [{ "text": system }] }),
        );
    }
    let path = format!("/models/{}:generateContent", encode_segment(model));
    Ok(post(
        api,
        &path,
        &body,
        &[],
        KeyIn::Header("x-goog-api-key"),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Generated {
    candidates: Option<Vec<Candidate>>,
    prompt_feedback: Option<Feedback>,
    usage_metadata: Option<Counted>,
    model_version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    content: Option<Content>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    parts: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    text: Option<String>,
    #[serde(default)]
    thought: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feedback {
    block_reason: Option<String>,
}

#[derive(Deserialize)]
struct Counted {
    #[serde(rename = "promptTokenCount")]
    prompt: Option<u64>,
    #[serde(rename = "candidatesTokenCount")]
    candidates: Option<u64>,
    #[serde(rename = "thoughtsTokenCount")]
    thoughts: Option<u64>,
}

/// What Gemini's answer holds: the text of its first candidate's parts,
/// its thoughts left out, joined.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not an answer with a candidate;
/// [`Kind::Refused`] where the prompt was blocked or a filter stopped the
/// candidate; [`Kind::CutOff`] at the most tokens.
pub(crate) fn said(envelope: Value, limits: &Limits) -> Result<Said, InferError> {
    let generated: Generated = shape(envelope)?;
    let mut said = Said {
        text: None,
        stop: None,
        usage: generated.usage_metadata.map(|counted| Usage {
            input: total(&[counted.prompt]),
            output: total(&[counted.candidates, counted.thoughts]),
        }),
        model: generated.model_version,
    };
    if let Some(blocked) = generated
        .prompt_feedback
        .and_then(|feedback| feedback.block_reason)
    {
        said.stop = Some(blocked);
        return Err(said.refusal(Kind::Refused, None, limits));
    }
    let Some(candidate) = generated
        .candidates
        .and_then(|candidates| candidates.into_iter().next())
    else {
        return Err(InferError::new(Kind::Malformed));
    };
    said.stop = candidate.finish_reason;
    let kind = match said.stop.as_deref() {
        Some("MAX_TOKENS" | "CONTINUATION") => Some(Kind::CutOff),
        Some(reason) if FILTERED.contains(&reason) => Some(Kind::Refused),
        _ => None,
    };
    if let Some(kind) = kind {
        return Err(said.refusal(kind, None, limits));
    }
    said.text = candidate.content.map(|content| {
        content
            .parts
            .into_iter()
            .filter(|piece| !piece.thought)
            .filter_map(|piece| piece.text)
            .collect()
    });
    Ok(said)
}
