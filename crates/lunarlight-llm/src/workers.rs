//! The models Cloudflare Workers AI runs, through a Worker's binding:
//! `env.AI.run(model, inputs)`, the inputs a chat-completions server's
//! body but the model, and the answer held to the schema by
//! `response_format`.
//!
//! Its models answer in one of two shapes, as each model's output schema
//! says: `{ "response", "usage", "tool_calls" }`, where `response` is the
//! text written or, held to a schema, the JSON object itself; or `OpenAI`'s
//! chat completion, `{ "choices", "usage", "model" }`, read as a chat
//! server's.
//!
//! <https://developers.cloudflare.com/workers-ai/features/json-mode/>,
//! <https://developers.cloudflare.com/workers-ai/models/> and
//! <https://developers.cloudflare.com/workers-ai/platform/errors/>.

use serde::Deserialize;
use serde_json::Value;

use crate::answer::{Said, Usage};
use crate::api::{ChatFormat, Limits};
use crate::chat;
use crate::error::{InferError, Kind};
use crate::refusal::TOO_LONG_SAID;
use crate::write::{shape, total};

#[derive(Deserialize)]
struct Ran {
    response: Option<Value>,
    usage: Option<Counted>,
}

#[derive(Deserialize)]
struct Counted {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

/// What a Workers AI model's answer holds: a chat completion's first
/// choice, or its `response`, the text it wrote or the JSON value itself.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is neither shape; and as a chat server's
/// answer is refused, where it is a chat completion.
pub(crate) fn said(
    envelope: Value,
    format: ChatFormat,
    limits: &Limits,
) -> Result<Said, InferError> {
    if envelope.get("choices").is_some() {
        return chat::said(envelope, format, limits);
    }
    let ran: Ran = shape(envelope)?;
    let text = match ran.response {
        Some(Value::String(text)) => Some(chat::held(text, format)),
        // A model held to a schema hands back the value itself, which the
        // envelope's reader has already bounded.
        Some(value @ (Value::Object(_) | Value::Array(_))) => Some(value.to_string()),
        Some(_) | None => None,
    };
    Ok(Said {
        text,
        stop: None,
        usage: ran.usage.map(|counted| Usage {
            input: total(&[counted.prompt_tokens]),
            output: total(&[counted.completion_tokens]),
        }),
        model: None,
    })
}

/// Workers AI's numbers for an account or a model it may not use.
const UNAUTHORIZED: [&str; 5] = ["3023", "3041", "5016", "5018", "5035"];

/// Workers AI's numbers for a request it refused as it is written: a model
/// it does not know or no longer runs, inputs it cannot read.
const REJECTED: [&str; 8] = [
    "3003", "3039", "3042", "5004", "5005", "5007", "5019", "5028",
];

/// What Workers AI writes where a model could not hold its answer to the
/// schema, in lower case.
const UNHELD: &str = "json mode couldn't be met";

/// The kind of the error Workers AI's binding threw with `said`: by the
/// number it names the error with, after the error's name and before its
/// message, as `AiError: 3040: Capacity temporarily exceeded`; by what it
/// says where it names none it is known by.
pub(crate) fn failed(said: &str) -> Kind {
    let code = said
        .split(':')
        .map(str::trim)
        .find(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    let lower = said.to_lowercase();
    match code {
        Some("3040") => Kind::Overloaded,
        Some("3036") => Kind::Quota,
        Some("3006") => Kind::ContextTooLong,
        Some(code) if UNAUTHORIZED.contains(&code) => Kind::Unauthorized,
        Some(code) if REJECTED.contains(&code) => Kind::Rejected,
        _ if lower.contains(UNHELD) => Kind::NotJson,
        _ if TOO_LONG_SAID.iter().any(|said| lower.contains(said)) => Kind::ContextTooLong,
        _ => Kind::ServerError,
    }
}
