//! Layer 2, engines: requests to language models that answer within a JSON
//! schema, for Anthropic, `OpenAI`, chat-completions servers, Gemini,
//! Bedrock, and the models Workers AI and Spin run beside their caller;
//! questions to `TypeSafe`'s decision models; and each answer read as one
//! answer or a refusal of a known kind.
//!
//! Nothing here sends a request. A [`Call`] is the request a provider's API
//! reads and the reading of what it answers, so the same code runs on any
//! client, in any runtime and against a recording.
//!
//! `lunarlight-http`'s [`run`](lunarlight_http::run) sends it through an
//! [`Http`](lunarlight_http::Http), and a caller that sends in its own way,
//! or signs a Bedrock request first, takes its [`request`](Call::request)
//! and hands the answer to [`read`](Call::read).
//!
//! ```
//! use lunarlight_llm::{Api, Ask, Message, Schema};
//! use lunarlight_secret::Secret;
//! use serde_json::json;
//!
//! let schema = Schema::new(json!({
//!     "type": "object",
//!     "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
//!     "required": ["priority"],
//!     "additionalProperties": false
//! }))?;
//! let ask = Ask::new("claude-opus-5-5", schema, 256)
//!     .system("Say how urgent the issue the user sends is.")
//!     .message(Message::user("The site is down."));
//! let call = Api::anthropic()
//!     .key(Secret::new("test-key".to_owned()))?
//!     .call(&ask)?;
//! assert_eq!(
//!     call.request().url.expose().as_str(),
//!     "https://api.anthropic.com/v1/messages"
//! );
//! // `lunarlight_http::run(call, &client).await?.value()` is the answer.
//! # Ok::<(), lunarlight_llm::InferError>(())
//! ```
//!
//! A model a host runs beside its caller, Workers AI's through a Worker's
//! binding and Spin's through its `llm` interface, is reached with no URL:
//! [`Api::infer`] writes an [`Inference`], what the binding is handed, and
//! the caller hands what it gave back to [`read`](Inference::read), and
//! what it threw to [`failed`](Inference::failed).
//!
//! [`Infer`] is the port a host is asked through, which an adapter of its
//! binding carries out, so the code that asks is written once for every
//! host.
//!
//! What is here:
//!
//! - [`Api`], a [`Provider`]'s API at its base, with the key its requests
//!   carry, each provider's own way, as a [`Secret`](lunarlight_secret::Secret),
//!   and the [`Limits`] its answers are read within, or a model Workers AI
//!   or Spin runs, with neither base nor key. A model is never a default,
//!   and neither is a chat server's or Bedrock's base.
//! - [`Ask`], what a model is asked: the model's id, the instructions, the
//!   [`Message`]s, which carry texts and [`Image`]s, the [`Schema`], the most
//!   tokens, and a temperature where the caller sets one.
//! - [`Schema`], a JSON Schema within the subset every provider holds an
//!   answer to in its strict mode, refused by its place and keyword where
//!   it is not, and the check of an answer against it.
//! - [`Answer`], the JSON value the model wrote, which meets the schema,
//!   with the [`Usage`] the provider counted, its word for why the model
//!   stopped, and the model it says answered.
//! - [`Questions`], what a decision model is asked: a state and named
//!   [`Question`]s, each a yes-or-no question, a choice, a score or a box
//!   to find in an image, which [`Api::decide`] asks of `TypeSafe`'s System
//!   One API and whose [`Decision`] holds a [`Judgement`] of each, with
//!   the probability of every option.
//! - [`InferError`], whose [`Kind`] tells a refused key, a rate limit with the
//!   wait the provider asked for, a spent budget, an overloaded provider, a
//!   prompt longer than the model's context, a refusal by the model or its
//!   safety layer, an answer cut off, an answer that is not JSON or does
//!   not meet the schema, and a failure on the provider's side apart.
//!
//! Each provider holds the answer to the schema its own way:
//!
//! | Provider | How |
//! |---|---|
//! | Anthropic | `output_config.format` |
//! | `OpenAI`'s Responses API | `text.format` |
//! | A chat-completions server | `response_format`, or by telling the model the schema where it holds none ([`ChatFormat`]) |
//! | Gemini | `responseJsonSchema` |
//! | Bedrock's Converse API | `outputConfig.textFormat` |
//! | Workers AI | `response_format`, the schema alone in it as its JSON Mode writes it ([`ChatFormat`]) |
//! | Spin | not at all: its model is told the schema in the prompt |
//!
//! None needs a stream to do so, so none is read as one. Whatever the
//! provider promises, every answer is checked against the schema here, so a
//! server that holds it less strictly is held to it all the same.
//!
//! An answer is read within bounds: its bytes, how deep its JSON nests, the
//! provider's and the model's alike, and how much of what was said an
//! error quotes, which is withheld as another system's words are, since a
//! provider or a model may repeat the prompt. Prompts, batching and what
//! the answer means stay with the caller.
//!
//! A Bedrock request without a key is signed by its caller, with
//! `lunarlight_aws`, for the service [`BEDROCK_SERVICE`]; this crate reads
//! no clock and holds no AWS keys.
//!
//! With the `problem` feature, which is off by default, an [`InferError`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in `vectors/llm/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod answer;
mod anthropic;
mod api;
mod ask;
mod bedrock;
mod bound;
mod call;
mod chat;
mod error;
mod gemini;
mod infer;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod openai;
#[cfg(feature = "problem")]
mod problem;
mod questions;
mod refusal;
mod schema;
mod spin;
#[cfg(test)]
mod testing;
mod typesafe;
mod workers;
mod write;

pub use answer::{Answer, MOST_STOP, Usage};
pub use api::{
    ANSWER_BYTES, ANTHROPIC_API, ANTHROPIC_VERSION, Api, BEDROCK_ENDPOINT, BEDROCK_SERVICE,
    ChatFormat, DEPTH, EXCERPT, GEMINI_API, Limits, MOST_DEPTH_SET, OPENAI_API, Provider,
    SCHEMA_TOLD, TYPESAFE_API,
};
pub use ask::{Ask, Image, ImageType, MOST_MODEL, MOST_TEMPERATURE, Message, Part, Role};
pub use bound::{DynInfer, Infer};
pub use call::Call;
pub use error::{InferError, Kind};
pub use infer::Inference;
pub use questions::{
    MOST_LEVELS, MOST_OPTIONS, MOST_REFERENCE, MOST_REFERENCES, MOST_STATE_DEPTH, Question,
    QuestionType, Questions,
};
pub use schema::{
    DEFAULT_NAME, MOST_ENUM, MOST_NAME, MOST_NESTING, MOST_PROPERTIES, MOST_SCHEMA_DEPTH,
    MOST_TRIALS, MOST_UNIONS, STEPS, Schema,
};
pub use typesafe::{Chosen, Decide, Decision, Judgement};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_http::{Flow, Step};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// language model was not asked, or its answer is no answer, into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
