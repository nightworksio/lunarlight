//! A model a host runs beside its caller, asked through the host's binding
//! rather than a URL: Cloudflare Workers AI's `env.AI.run` and Spin's `llm`
//! interface.
//!
//! A binding is not an HTTP request: it has no URL, no header and no
//! status, and what it answers comes back as a value or a thrown error. So
//! an [`Inference`] holds what the binding is handed, and reads what it
//! handed back, as bytes, and what it threw, as words; the caller makes the
//! call in its host, as it sends a [`Call`](crate::Call)'s request through
//! its own client.

use std::fmt;

use lunarlight_http::TooLong;
use serde_json::Value;

use crate::answer::{Answer, Said, Usage, json, quoted};
use crate::api::{Api, ChatFormat, Limits, Provider};
use crate::ask::Ask;
use crate::error::{InferError, Kind};
use crate::schema::Schema;
use crate::{chat, spin, workers};

impl Api {
    /// The inference asking `ask` of a model this API's host runs: what its
    /// binding is handed, and the reading of what it hands back.
    ///
    /// ```
    /// use lunarlight_llm::{Api, Ask, Message, Schema};
    /// use serde_json::json;
    ///
    /// let schema = Schema::new(json!({
    ///     "type": "object",
    ///     "properties": { "title": { "type": "string" } },
    ///     "required": ["title"],
    ///     "additionalProperties": false
    /// }))?;
    /// let ask = Ask::new("@cf/openai/gpt-oss-120b", schema, 256)
    ///     .message(Message::user("A long text."));
    /// let inference = Api::workers_ai().infer(&ask)?;
    /// // `env.AI.run(inference.model(), inference.inputs())` in the Worker,
    /// // and what it resolves to, as JSON, handed to `inference.read`.
    /// let answer = inference.read(
    ///     br#"{"choices":[{"message":{"content":"{\"title\":\"A text\"}"},"finish_reason":"stop"}]}"#,
    /// )?;
    /// assert_eq!(answer.value(), &json!({ "title": "A text" }));
    /// # Ok::<(), lunarlight_llm::InferError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadModel`], [`Kind::BadMessages`] and [`Kind::BadSetting`]
    /// where the ask is not one every provider takes; and
    /// [`Kind::Unsupported`] where this API's host runs no model, or the
    /// ask holds what its binding cannot carry: for Spin, which takes one
    /// prompt of text, more than one message or an image.
    pub fn infer(&self, ask: &Ask) -> Result<Inference, InferError> {
        ask.checked()?;
        let inputs = match self.provider() {
            Provider::WorkersAi => Inputs::Json(Value::Object(chat::inputs(self, ask))),
            Provider::Spin => Inputs::Prompt(spin::prompt(self, ask)?),
            Provider::Anthropic
            | Provider::OpenAi
            | Provider::Chat
            | Provider::Gemini
            | Provider::Bedrock
            | Provider::TypeSafe => return Err(InferError::new(Kind::Unsupported)),
        };
        Ok(Inference {
            model: ask.model().to_owned(),
            inputs,
            longest: ask.most_tokens(),
            temperature: ask.at_temperature(),
            format: self.format(),
            limits: self.read_within(),
            schema: ask.schema().clone(),
        })
    }
}

/// What a host's binding is handed beside the model.
#[derive(Clone, PartialEq)]
enum Inputs {
    /// Workers AI's inputs, a JSON object.
    Json(Value),
    /// Spin's prompt.
    Prompt(String),
}

/// One question to a model a host runs, held as values: what its binding is
/// handed, and the reading of what it hands back or throws.
///
/// Its `Debug` shows the provider, the model and the settings, and the
/// inputs by their length alone: they hold the prompt.
#[derive(Clone, PartialEq)]
pub struct Inference {
    model: String,
    inputs: Inputs,
    longest: u32,
    temperature: Option<f64>,
    format: ChatFormat,
    limits: Limits,
    schema: Schema,
}

impl fmt::Debug for Inference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inputs = match &self.inputs {
            Inputs::Json(inputs) => inputs.to_string().chars().count(),
            Inputs::Prompt(prompt) => prompt.chars().count(),
        };
        f.debug_struct("Inference")
            .field("provider", &self.provider())
            .field("model", &self.model)
            .field("inputs", &inputs)
            .field("most_tokens", &self.longest)
            .field("temperature", &self.temperature)
            .field("format", &self.format)
            .field("limits", &self.limits)
            .field("schema", &self.schema.name())
            .finish()
    }
}

impl Inference {
    /// The host whose model it asks: Workers AI or Spin.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        match self.inputs {
            Inputs::Json(_) => Provider::WorkersAi,
            Inputs::Prompt(_) => Provider::Spin,
        }
    }

    /// The model's id, as its host names it, which the binding is handed
    /// first: such as `@cf/meta/llama-3.3-70b-instruct-fp8-fast` on Workers
    /// AI and `llama2-chat` on Spin.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The inputs Workers AI's `env.AI.run(model, inputs)` is handed: the
    /// messages, the instructions first, `max_tokens`, `temperature` where
    /// the ask set one, and `response_format` as the API's
    /// [`ChatFormat`] says. `None` for Spin.
    #[must_use]
    pub const fn inputs(&self) -> Option<&Value> {
        match &self.inputs {
            Inputs::Json(inputs) => Some(inputs),
            Inputs::Prompt(_) => None,
        }
    }

    /// The prompt Spin's `infer(model, prompt, params)` is handed: the
    /// instructions, the schema told, and the user's message, each apart
    /// from the next by a blank line. `None` for Workers AI.
    #[must_use]
    pub fn prompt(&self) -> Option<&str> {
        match &self.inputs {
            Inputs::Prompt(prompt) => Some(prompt),
            Inputs::Json(_) => None,
        }
    }

    /// The most tokens the model may answer with, which Spin's
    /// `inferencing-params` carry as `max-tokens`.
    #[must_use]
    pub const fn most_tokens(&self) -> u32 {
        self.longest
    }

    /// The temperature the ask set, which Spin's `inferencing-params` carry
    /// as `temperature`; where none is set, the host's own default holds.
    #[must_use]
    pub const fn temperature(&self) -> Option<f64> {
        self.temperature
    }

    /// The limits what the binding hands back is read within: a host reads
    /// at most [`Limits::most_answer`] bytes of it before handing it over.
    #[must_use]
    pub const fn read_within(&self) -> Limits {
        self.limits
    }

    /// The answer `answered` holds: what Workers AI's binding resolved to,
    /// written as JSON, or the text Spin's model generated, the `text` of
    /// its `inferencing-result`.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLong`] where it is longer than is read; for Workers AI,
    /// [`Kind::Malformed`] where it is not the JSON its models answer with,
    /// [`Kind::TooDeep`] where it nests deeper than is read, and
    /// [`Kind::Refused`] and [`Kind::CutOff`] where a model that answers in
    /// `OpenAI`'s shape says so; and where the model wrote what is not JSON
    /// or does not meet the schema.
    pub fn read(&self, answered: &[u8]) -> Result<Answer, InferError> {
        self.said(answered)?.answer(&self.schema, &self.limits)
    }

    /// The answer `answered` holds, as [`read`](Self::read) reads it, its
    /// cost `usage` as the host counted it apart from it, as Spin's
    /// `inferencing-usage` counts the tokens of the prompt and those
    /// generated. The count handed over is kept over one the answer holds.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) says.
    pub fn read_counted(&self, answered: &[u8], usage: Usage) -> Result<Answer, InferError> {
        let said = Said {
            usage: Some(usage),
            ..self.said(answered)?
        };
        said.answer(&self.schema, &self.limits)
    }

    /// What `answered` says, read as its host writes it.
    fn said(&self, answered: &[u8]) -> Result<Said, InferError> {
        if answered.len() > self.limits.most_answer() {
            return Err(TooLong::new(self.limits.most_answer()).into());
        }
        let text = std::str::from_utf8(answered).map_err(|_| InferError::new(Kind::Malformed))?;
        match self.inputs {
            Inputs::Json(_) => {
                let envelope = json(text, &self.limits)
                    .map_err(|kind| InferError::read(kind, &self.limits))?;
                workers::said(envelope, self.format, &self.limits)
            }
            Inputs::Prompt(_) => Ok(spin::said(text)),
        }
    }

    /// The error `said` is, the words the host's binding threw: Workers
    /// AI's, which name an error by a number of its own, as `3040: Capacity
    /// temporarily exceeded` names a model that is out of capacity, after
    /// the name of the error where it is given; and Spin's, which name one
    /// of `model-not-supported`, `runtime-error` and `invalid-input`, as
    /// the interface writes them or as the Rust SDK names them. What it
    /// says is quoted, withheld and cut to the [`Limits`].
    ///
    /// <https://developers.cloudflare.com/workers-ai/platform/errors/> and
    /// the `llm` interface of `fermyon:spin@2.0.0`.
    #[must_use]
    pub fn failed(&self, said: &str) -> InferError {
        let kind = match self.inputs {
            Inputs::Json(_) => workers::failed(said),
            Inputs::Prompt(_) => spin::failed(said),
        };
        InferError::new(kind).saying(quoted(said, &self.limits))
    }
}

#[cfg(test)]
mod tests;
