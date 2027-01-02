//! The models Spin runs, through its `llm` interface:
//! `infer(model, prompt, params)`, which takes one prompt of text and holds
//! the answer to no schema. So the model is told the schema in the prompt,
//! after the instructions and before the user's message, and the JSON is
//! taken from what it wrote: a small model often writes a sentence before
//! the object or after it.
//!
//! The prompt has no roles, so it carries one message of the user's, of
//! text alone; an earlier turn would have to be written as a transcript of
//! the caller's own making.
//!
//! <https://spinframework.dev/v3/serverless-ai-api-guide> and the `llm`
//! interface of `fermyon:spin@2.0.0`.

use crate::answer::Said;
use crate::api::Api;
use crate::ask::{Ask, Part};
use crate::error::{InferError, Kind};
use crate::refusal::TOO_LONG_SAID;

/// The prompt asking `ask` of a model Spin runs: the instructions, the
/// schema told as the API tells it, and the user's message, each apart from
/// the next by a blank line.
///
/// # Errors
///
/// [`Kind::Unsupported`] where the ask has more than one message, or an
/// image.
pub(crate) fn prompt(api: &Api, ask: &Ask) -> Result<String, InferError> {
    let [message] = ask.messages() else {
        return Err(InferError::new(Kind::Unsupported));
    };
    if message
        .parts()
        .iter()
        .any(|part| matches!(part, Part::Image(_)))
    {
        return Err(InferError::new(Kind::Unsupported));
    }
    let told = format!("{}\n{}", api.told(), ask.schema().canonical());
    let parts: Vec<String> = ask
        .instructions()
        .map(str::to_owned)
        .into_iter()
        .chain([told, message.joined()])
        .collect();
    Ok(parts.join("\n\n"))
}

/// What a Spin model's `text` holds: the JSON object from its first `{` to
/// its last `}`, since the schema's root is an object, or the text whole
/// where it has none, so that an error quotes what the model wrote.
pub(crate) fn said(text: &str) -> Said {
    let object = text
        .find('{')
        .zip(text.rfind('}'))
        .and_then(|(start, end)| text.get(start..=end))
        .unwrap_or(text);
    Said {
        text: Some(object.to_owned()),
        ..Said::default()
    }
}

/// The kind of the error Spin's `llm` interface returned with `said`: by
/// the name of its case, as the interface writes it (`model-not-supported`,
/// `runtime-error`, `invalid-input`) or as the Rust SDK names it
/// (`ModelNotSupported`, `RuntimeError`, `InvalidInput`). A prompt longer
/// than the model takes is an `invalid-input` that says so.
pub(crate) fn failed(said: &str) -> Kind {
    let lower = said.to_lowercase();
    let named = |kebab: &str| {
        let camel: String = kebab.split('-').collect();
        lower.contains(kebab) || lower.contains(&camel)
    };
    if TOO_LONG_SAID.iter().any(|said| lower.contains(said)) {
        Kind::ContextTooLong
    } else if named("model-not-supported") || named("invalid-input") {
        Kind::Rejected
    } else {
        Kind::ServerError
    }
}
