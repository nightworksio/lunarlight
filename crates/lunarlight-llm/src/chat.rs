//! The chat completions compatible servers speak:
//! `POST <base>/chat/completions`, the instructions as the first message, of the
//! role `system`, and the answer held to the schema by `response_format`,
//! or told it where the server cannot hold it, as [`ChatFormat`] says.
//!
//! A server is written for the widest reading: a message of text alone is
//! sent as a text, which every server reads, and one with an image as
//! parts; the most tokens is `max_tokens`, which vLLM, Ollama, LM Studio,
//! `llama.cpp` and `OpenRouter` all read. `OpenAI`'s own chat completions read
//! these too, but `OpenAI` is asked through its Responses API.
//!
//! <https://platform.openai.com/docs/api-reference/chat/create> is the
//! shape the servers follow.

use lunarlight_http::Request;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::answer::{Said, Usage};
use crate::api::{Api, ChatFormat, Limits};
use crate::ask::{Ask, Part, Role};
use crate::error::{InferError, Kind};
use crate::write::{KeyIn, data_url, post, shape, total};

/// The request asking `ask` of a chat-completions server.
pub(crate) fn request(api: &Api, ask: &Ask) -> Request {
    let mut body = Map::new();
    body.insert("model".to_owned(), Value::from(ask.model()));
    body.extend(inputs(api, ask));
    post(
        api,
        "/chat/completions",
        &Value::Object(body),
        &[],
        KeyIn::Bearer,
    )
}

/// What a chat-completions server is asked but the model: the messages,
/// the instructions first, the most tokens, the temperature, and how the
/// answer is held to the schema. A model Workers AI runs is given the same,
/// the model named apart from it.
pub(crate) fn inputs(api: &Api, ask: &Ask) -> Map<String, Value> {
    let schema = ask.schema();
    let format = api.format();
    let told = (!format.holds()).then(|| format!("{}\n{}", api.told(), schema.canonical()));
    let system = match (ask.instructions(), told) {
        (Some(system), Some(told)) => Some(format!("{system}\n\n{told}")),
        (system, told) => system.map(str::to_owned).or(told),
    };
    let mut messages: Vec<Value> = system
        .map(|system| json!({ "role": "system", "content": system }))
        .into_iter()
        .collect();
    messages.extend(ask.messages().iter().map(|message| {
        let role = match message.role() {
            Role::User => "user",
            Role::Model => "assistant",
        };
        if message.plain() {
            return json!({ "role": role, "content": message.joined() });
        }
        let content: Vec<Value> = message
            .parts()
            .iter()
            .map(|part| match part {
                Part::Text(text) => json!({ "type": "text", "text": text }),
                Part::Image(image) => {
                    json!({ "type": "image_url", "image_url": { "url": data_url(image) } })
                }
            })
            .collect();
        json!({ "role": role, "content": content })
    }));
    let mut body = Map::new();
    body.insert("messages".to_owned(), Value::Array(messages));
    body.insert("max_tokens".to_owned(), Value::from(ask.most_tokens()));
    if let Some(temperature) = ask.at_temperature() {
        body.insert("temperature".to_owned(), Value::from(temperature));
    }
    let response_format = match format {
        ChatFormat::JsonSchema => Some(json!({
            "type": "json_schema",
            "json_schema": { "name": schema.name(), "strict": true, "schema": schema.value() },
        })),
        ChatFormat::SchemaAlone => Some(json!({
            "type": "json_schema",
            "json_schema": schema.value(),
        })),
        ChatFormat::JsonObject => Some(json!({ "type": "json_object" })),
        ChatFormat::Told => None,
    };
    if let Some(response_format) = response_format {
        body.insert("response_format".to_owned(), response_format);
    }
    body
}

#[derive(Deserialize)]
struct Completion {
    model: Option<String>,
    choices: Option<Vec<Choice>>,
    usage: Option<Counted>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    message: Option<Message>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct Counted {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

/// What a chat server's answer holds: its first choice's content.
///
/// Where the server was not asked to hold the answer to the schema, a model
/// told the schema often fences its JSON as Markdown does, so one fence
/// around the whole text is taken off.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not a completion with a choice;
/// [`Kind::ServerError`] where it is an error a server answered with a
/// success, quoting it; [`Kind::Refused`] where the model declined,
/// quoting it, or a content filter stopped it; [`Kind::CutOff`] at the
/// most tokens.
pub(crate) fn said(
    envelope: Value,
    format: ChatFormat,
    limits: &Limits,
) -> Result<Said, InferError> {
    let completion: Completion = shape(envelope)?;
    let mut said = Said {
        text: None,
        stop: None,
        usage: completion.usage.map(|counted| Usage {
            input: total(&[counted.prompt_tokens]),
            output: total(&[counted.completion_tokens]),
        }),
        model: completion.model,
    };
    let Some(choice) = completion
        .choices
        .and_then(|choices| choices.into_iter().next())
    else {
        let Some(error) = completion.error else {
            return Err(InferError::new(Kind::Malformed));
        };
        let message = error.get("message").and_then(Value::as_str);
        return Err(said.refusal(Kind::ServerError, message, limits));
    };
    said.stop = choice.finish_reason;
    let message = choice.message;
    let refusal = message
        .as_ref()
        .and_then(|message| message.refusal.as_deref())
        .filter(|refusal| !refusal.is_empty());
    if refusal.is_some() {
        return Err(said.refusal(Kind::Refused, refusal, limits));
    }
    match said.stop.as_deref() {
        Some("length") => return Err(said.refusal(Kind::CutOff, None, limits)),
        Some("content_filter") => return Err(said.refusal(Kind::Refused, None, limits)),
        _ => {}
    }
    said.text = message
        .and_then(|message| message.content)
        .map(|content| held(content, format));
    Ok(said)
}

/// What the model wrote, `content`, as JSON is read from it: as it is
/// where the server held it to the schema, and [`unfenced`] where it was
/// told the schema.
pub(crate) fn held(content: String, format: ChatFormat) -> String {
    if format.holds() {
        content
    } else {
        unfenced(&content).to_owned()
    }
}

/// `text` without one Markdown fence around it, such as ```` ```json ````
/// and ```` ``` ````; the text as it is where it has none.
fn unfenced(text: &str) -> &str {
    let trimmed = text.trim();
    let Some(inner) = trimmed
        .strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
    else {
        return text;
    };
    // The opening fence's line may name a language, which is not JSON.
    inner.split_once('\n').map_or(inner, |(_, body)| body)
}
