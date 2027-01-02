//! `OpenAI`'s Responses API: `POST <base>/responses`, the instructions in
//! `instructions`, and the answer held to the schema by `text.format`,
//! strictly. Nothing is stored on `OpenAI`'s side (`store: false`): a request
//! here is asked once and never continued.
//!
//! <https://developers.openai.com/api/docs/guides/structured-outputs> and
//! <https://developers.openai.com/api/reference/resources/responses/methods/create>.

use lunarlight_http::Request;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{Said, Usage};
use crate::api::{Api, Limits};
use crate::ask::{Ask, Part, Role};
use crate::error::{InferError, Kind};
use crate::write::{KeyIn, data_url, post, shape, total};

/// The request asking `ask` of `OpenAI`'s Responses API.
pub(crate) fn request(api: &Api, ask: &Ask) -> Request {
    let input: Vec<Value> = ask
        .messages()
        .iter()
        .map(|message| match message.role() {
            Role::User => {
                let content: Vec<Value> = message
                    .parts()
                    .iter()
                    .map(|part| match part {
                        Part::Text(text) => json!({ "type": "input_text", "text": text }),
                        Part::Image(image) => {
                            json!({ "type": "input_image", "image_url": data_url(image) })
                        }
                    })
                    .collect();
                json!({ "role": "user", "content": content })
            }
            Role::Model => json!({ "role": "assistant", "content": message.joined() }),
        })
        .collect();
    let schema = ask.schema();
    let mut body = json!({
        "model": ask.model(),
        "input": input,
        "max_output_tokens": ask.most_tokens(),
        "store": false,
        "text": { "format": {
            "type": "json_schema",
            "name": schema.name(),
            "strict": true,
            "schema": schema.value(),
        } },
    });
    if let (Some(system), Some(fields)) = (ask.instructions(), body.as_object_mut()) {
        fields.insert("instructions".to_owned(), Value::from(system));
    }
    if let (Some(temperature), Some(fields)) = (ask.at_temperature(), body.as_object_mut()) {
        fields.insert("temperature".to_owned(), Value::from(temperature));
    }
    post(api, "/responses", &body, &[], KeyIn::Bearer)
}

#[derive(Deserialize)]
struct Response {
    model: Option<String>,
    status: Option<String>,
    incomplete_details: Option<Incomplete>,
    error: Option<Failed>,
    #[serde(default)]
    output: Vec<Item>,
    usage: Option<Counted>,
}

#[derive(Deserialize)]
struct Incomplete {
    reason: Option<String>,
}

#[derive(Deserialize)]
struct Failed {
    code: Option<String>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    content: Vec<Content>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(rename = "type")]
    kind: Option<String>,
    text: Option<String>,
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct Counted {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

/// What `OpenAI`'s answer holds: the first text of its first message.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not a response; [`Kind::Refused`] where
/// the model declined, quoting it, or the content filter stopped it;
/// [`Kind::CutOff`] at the most tokens; and for a response that failed,
/// [`Kind::RateLimited`] or [`Kind::ServerError`] by its code, quoting its
/// message.
pub(crate) fn said(envelope: Value, limits: &Limits) -> Result<Said, InferError> {
    let response: Response = shape(envelope)?;
    let mut said = Said {
        text: None,
        stop: response.status.clone(),
        usage: response.usage.map(|counted| Usage {
            input: total(&[counted.input_tokens]),
            output: total(&[counted.output_tokens]),
        }),
        model: response.model,
    };
    match response.status.as_deref() {
        Some("failed") => {
            let failed = response.error;
            let code = failed.as_ref().and_then(|failed| failed.code.as_deref());
            let kind = match code {
                Some("rate_limit_exceeded") => Kind::RateLimited,
                Some("invalid_prompt") => Kind::Refused,
                _ => Kind::ServerError,
            };
            let message = failed.as_ref().and_then(|failed| failed.message.as_deref());
            return Err(said.refusal(kind, message, limits));
        }
        Some("incomplete") => {
            let reason = response
                .incomplete_details
                .and_then(|details| details.reason);
            let kind = match reason.as_deref() {
                Some("content_filter") => Kind::Refused,
                _ => Kind::CutOff,
            };
            said.stop = reason.or(said.stop);
            return Err(said.refusal(kind, None, limits));
        }
        _ => {}
    }
    let message = response
        .output
        .into_iter()
        .find(|item| item.kind.as_deref() == Some("message"));
    for content in message.into_iter().flat_map(|message| message.content) {
        if content.kind.as_deref() == Some("refusal") {
            said.stop = Some("refusal".to_owned());
            return Err(said.refusal(Kind::Refused, content.refusal.as_deref(), limits));
        }
        if content.kind.as_deref() == Some("output_text") {
            said.text = content.text;
            break;
        }
    }
    Ok(said)
}
