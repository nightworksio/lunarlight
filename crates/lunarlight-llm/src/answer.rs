//! What a model answered: the JSON value it wrote, checked against the
//! schema, the tokens it cost, and why it stopped.

use lunarlight_secret::withheld::Quoted;
use serde_json::Value;

use crate::api::Limits;
use crate::error::{Error, Kind};
use crate::schema::Schema;

/// The longest word for why a model stopped that is kept, in bytes: every
/// provider's is a word of a few letters, such as `end_turn` or
/// `MAX_TOKENS`.
pub const MOST_STOP: usize = 64;

/// `stop`, where it is a word a provider writes: at most [`MOST_STOP`]
/// ASCII letters, digits, `_`, `-` and `.`. Anything else a server wrote
/// there is not kept, so that an error, which shows the word, never shows
/// what a server may have put in its place, of any length.
pub(crate) fn word(stop: Option<String>) -> Option<String> {
    stop.filter(|stop| {
        (1..=MOST_STOP).contains(&stop.len())
            && stop
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    })
}

/// The tokens a provider counted for one answer.
///
/// `input` is every token of the prompt, those read from a cache included:
/// Anthropic's `input_tokens` with its cache's reads and writes, `OpenAI`'s
/// `input_tokens`, a chat server's `prompt_tokens`, Gemini's
/// `promptTokenCount`, and Bedrock's `inputTokens` with its cache's reads
/// and writes. `output` is every token written, a model's thinking
/// included, as each provider bills it: Gemini's `candidatesTokenCount`
/// with its `thoughtsTokenCount`, and the others' output tokens as they
/// count them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Usage {
    /// The tokens of the prompt.
    pub input: u64,
    /// The tokens written.
    pub output: u64,
}

/// One answer: the JSON value the model wrote, which meets the schema, the
/// tokens it cost where the provider counted them, the provider's word for
/// why the model stopped, and the model the provider says answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    value: Value,
    usage: Option<Usage>,
    stop: Option<String>,
    model: Option<String>,
}

impl Answer {
    /// The JSON value the model wrote.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// The JSON value the model wrote, taken.
    #[must_use]
    pub fn into_value(self) -> Value {
        self.value
    }

    /// The tokens it cost, where the provider counted them.
    #[must_use]
    pub const fn usage(&self) -> Option<Usage> {
        self.usage
    }

    /// The provider's own word for why the model stopped, such as
    /// `end_turn`, `completed`, `stop` or `STOP`, where it gave one that is
    /// a word of at most [`MOST_STOP`] bytes.
    #[must_use]
    pub fn stop(&self) -> Option<&str> {
        self.stop.as_deref()
    }

    /// The model the provider says answered, where it named one: the
    /// version Gemini names, the model a Bedrock prompt router chose, and
    /// the model the others say they ran, which may be a dated version of
    /// the id asked for. Where it names none, the model asked for answered.
    #[must_use]
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
}

/// What a provider's answer holds, read from its own shape: the model's
/// text, why it stopped, what it cost and which model wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Said {
    pub(crate) text: Option<String>,
    pub(crate) stop: Option<String>,
    pub(crate) usage: Option<Usage>,
    pub(crate) model: Option<String>,
}

impl Said {
    /// The refusal of `kind` this answer is, quoting `words`, the model's
    /// own, where it gave any.
    pub(crate) fn refusal(&self, kind: Kind, words: Option<&str>, limits: &Limits) -> Error {
        Error::new(kind)
            .saying(words.and_then(|words| excerpt(words, limits)))
            .stopped(self.stop.clone(), self.usage)
    }

    /// The answer its text is, read within `limits` and checked against
    /// `schema`.
    ///
    /// # Errors
    ///
    /// [`Kind::TooDeep`] where the JSON nests deeper than is read,
    /// [`Kind::NotJson`] where the text is not one JSON value or holds a key
    /// twice, [`Kind::OffSchema`] where it does not meet the schema, and
    /// [`Kind::TooCostly`] where checking it takes more steps than the
    /// limits take, each quoting the start of the text and keeping the
    /// usage.
    pub(crate) fn answer(self, schema: &Schema, limits: &Limits) -> Result<Answer, Error> {
        let text = self.text.as_deref().unwrap_or_default();
        let refused = |kind| {
            Error::new(kind)
                .saying(excerpt(text, limits))
                .stopped(self.stop.clone(), self.usage)
        };
        let value = json(text, limits).map_err(|kind| {
            refused(match kind {
                Kind::TooDeep => Kind::TooDeep,
                _ => Kind::NotJson,
            })
        })?;
        if let Err(off) = schema.check_within(&value, limits.check_steps()) {
            let refusal = refused(off.reason());
            return Err(match (off.at(), off.keyword()) {
                (Some(at), Some(keyword)) => refusal.placed(at.to_owned(), keyword),
                _ => refusal,
            });
        }
        Ok(Answer {
            value,
            usage: self.usage,
            stop: word(self.stop),
            model: self.model,
        })
    }
}

/// `text` read as one JSON value within `limits`: first by the bounded
/// reader, which no depth or length makes recurse, then as a value.
///
/// # Errors
///
/// [`Kind::TooLong`] past the most bytes, [`Kind::TooDeep`] past the
/// depth, and [`Kind::Malformed`] where it is no JSON or holds a key twice:
/// two readers of such an object could each keep another value.
pub(crate) fn json(text: &str, limits: &Limits) -> Result<Value, Kind> {
    if text.len() > limits.answer_bytes() {
        return Err(Kind::TooLong);
    }
    let options = lunarlight_json::Options::new().limits(lunarlight_json::Limits::new(
        limits.answer_bytes(),
        limits.depth_read(),
    ));
    let document =
        lunarlight_json::parse(text, &options).map_err(|error| match error.reason() {
            lunarlight_json::Kind::TooDeep { .. } => Kind::TooDeep,
            _ => Kind::Malformed,
        })?;
    if document.duplicates().next().is_some() {
        return Err(Kind::Malformed);
    }
    // The bounded reader took the text, and its depth is no more than the
    // most a caller may set, which is less than the 128 containers this
    // reader refuses.
    serde_json::from_str(text).map_err(|_| Kind::Malformed)
}

/// At most the characters `limits` quote of `said`, with every credential
/// in it withheld before it is cut, so that one the excerpt holds part of
/// is withheld whole. Nothing where nothing is quoted or nothing was said.
pub(crate) fn excerpt(said: &str, limits: &Limits) -> Option<Quoted> {
    let most = limits.excerpt_characters();
    if most == 0 || said.trim().is_empty() {
        return None;
    }
    // A credential that starts inside the excerpt ends within a few hundred
    // characters of it, so four times as much is read before it is cut.
    let read: String = said
        .chars()
        .take(most.saturating_mul(4).max(1024))
        .collect();
    let withheld = Quoted::new(read);
    let cut: String = withheld.as_str().chars().take(most).collect();
    // Withholding what is already withheld leaves it as it is.
    Some(Quoted::new(cut))
}

#[cfg(test)]
mod tests;
