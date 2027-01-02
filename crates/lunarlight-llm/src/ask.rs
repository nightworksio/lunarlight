//! What a model is asked: the instructions, the messages, the schema the
//! answer is held to, the model, and the settings every provider takes.

use lunarlight_http::is_segment_value;

use crate::error::{InferError, Kind};
use crate::schema::Schema;

/// The longest model id taken, in bytes: far past any provider's, an
/// inference profile's ARN on Bedrock included.
pub const MOST_MODEL: usize = 512;

/// The highest temperature taken: no provider takes more.
pub const MOST_TEMPERATURE: f64 = 2.0;

/// Whether `model` is an id every provider names a model by.
///
/// # Errors
///
/// [`Kind::BadModel`] where it is empty, `.` or `..`, longer than
/// [`MOST_MODEL`] bytes, or holds a control character.
pub(crate) fn named(model: &str) -> Result<(), InferError> {
    // Gemini and Bedrock put the model in a URL's path as one segment.
    if !is_segment_value(model) || model.len() > MOST_MODEL || model.chars().any(char::is_control) {
        return Err(InferError::new(Kind::BadModel));
    }
    Ok(())
}

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// The person or program that asks.
    User,
    /// The model, in an earlier turn the caller hands back.
    Model,
}

impl Role {
    /// Its name, in lower case: `user` or `model`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Model => "model",
        }
    }
}

/// The kind of an image, each one every provider reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImageType {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// WebP.
    Webp,
}

impl ImageType {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Png, Self::Jpeg, Self::Gif, Self::Webp];

    /// Its name, as Bedrock writes it: `png`, `jpeg`, `gif` or `webp`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    /// Its media type, as the others write it.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }
}

// `ImageType::named`, the kind whose name a caller or a file wrote, and
// `ImageType::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(ImageType);

/// An image a message carries, by its bytes.
///
/// Its `Debug` shows its kind and its length alone: a screenshot may hold
/// what a log should not.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    kind: ImageType,
    bytes: Vec<u8>,
}

impl Image {
    /// The image of `kind` whose bytes are `bytes`.
    #[must_use]
    pub fn new(kind: ImageType, bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            kind,
            bytes: bytes.into(),
        }
    }

    /// Its kind.
    #[must_use]
    pub const fn kind(&self) -> ImageType {
        self.kind
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image")
            .field("kind", &self.kind)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

/// One part of a message: a text, or an image.
///
/// Its `Debug` shows how long a text is, never what it says: a prompt may
/// hold anything, a credential among it.
#[derive(Clone, PartialEq, Eq)]
pub enum Part {
    /// A text.
    Text(String),
    /// An image, which only the user's messages carry.
    Image(Image),
}

impl std::fmt::Debug for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) => f
                .debug_struct("Text")
                .field("characters", &text.chars().count())
                .finish(),
            Self::Image(image) => image.fmt(f),
        }
    }
}

/// One message: who wrote it, and its parts in their order.
///
/// Its `Debug` shows its role and its parts, each by its length alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    role: Role,
    parts: Vec<Part>,
}

impl Message {
    /// The user's message, of `text`.
    #[must_use]
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            parts: vec![Part::Text(text.into())],
        }
    }

    /// The model's message of an earlier turn, of `text`.
    #[must_use]
    pub fn model(text: impl Into<String>) -> Self {
        Self {
            role: Role::Model,
            parts: vec![Part::Text(text.into())],
        }
    }

    /// The same message, with `text` after its parts.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.parts.push(Part::Text(text.into()));
        self
    }

    /// The same message, with `image` after its parts.
    #[must_use]
    pub fn image(mut self, image: Image) -> Self {
        self.parts.push(Part::Image(image));
        self
    }

    /// Who wrote it.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// Its parts, in their order.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Whether it has only texts in it.
    pub(crate) fn plain(&self) -> bool {
        self.parts.iter().all(|part| matches!(part, Part::Text(_)))
    }

    /// Its texts, joined with a blank line, for a provider that takes a
    /// text alone where a message has nothing else.
    pub(crate) fn joined(&self) -> String {
        let texts: Vec<&str> = self
            .parts
            .iter()
            .filter_map(|part| match part {
                Part::Text(text) => Some(text.as_str()),
                Part::Image(_) => None,
            })
            .collect();
        texts.join("\n\n")
    }
}

/// What a model is asked: the model by its id, the instructions, the
/// messages, the schema the answer is held to, the most tokens it may
/// answer with, and a temperature where the caller sets one.
///
/// A model is never a default: a provider changes what a name it chose
/// answers with, and an answer read from a model the caller did not name is
/// one nobody chose. What is asked and how is the caller's; this crate
/// writes it the way each provider reads it.
///
/// Its `Debug` shows the model, the schema's name and the settings, and
/// the instructions and the messages by their length alone.
#[derive(Clone, PartialEq)]
pub struct Ask {
    model: String,
    system: Option<String>,
    messages: Vec<Message>,
    schema: Schema,
    longest: u32,
    temperature: Option<f64>,
}

impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let system = self.system.as_ref().map(|system| system.chars().count());
        f.debug_struct("Ask")
            .field("model", &self.model)
            .field("system", &system)
            .field("messages", &self.messages)
            .field("schema", &self.schema.name())
            .field("most_tokens", &self.longest)
            .field("temperature", &self.temperature)
            .finish()
    }
}

impl Ask {
    /// An ask of `model`, held to `schema`, answered within `longest`
    /// tokens, with no message yet.
    ///
    /// ```
    /// use lunarlight_llm::{Ask, Message, Schema};
    /// use serde_json::json;
    ///
    /// let schema = Schema::new(json!({
    ///     "type": "object",
    ///     "properties": { "title": { "type": "string" } },
    ///     "required": ["title"],
    ///     "additionalProperties": false
    /// }))?;
    /// let ask = Ask::new("claude-opus-5-5", schema, 1024)
    ///     .system("Write a title for the text the user sends.")
    ///     .message(Message::user("A long text."));
    /// assert_eq!(ask.messages().len(), 1);
    /// # Ok::<(), lunarlight_llm::InferError>(())
    /// ```
    #[must_use]
    pub fn new(model: impl Into<String>, schema: Schema, longest: u32) -> Self {
        Self {
            model: model.into(),
            system: None,
            messages: Vec::new(),
            schema,
            longest,
            temperature: None,
        }
    }

    /// The same ask, with `text` as the instructions the model is given
    /// before the messages.
    #[must_use]
    pub fn system(self, text: impl Into<String>) -> Self {
        Self {
            system: Some(text.into()),
            ..self
        }
    }

    /// The same ask, with `message` after its messages.
    #[must_use]
    pub fn message(mut self, message: Message) -> Self {
        self.messages.push(message);
        self
    }

    /// The same ask, at `temperature`, from 0 to [`MOST_TEMPERATURE`].
    /// Where none is set, the provider's own default holds, and no
    /// temperature is sent.
    #[must_use]
    pub fn temperature(self, temperature: f64) -> Self {
        Self {
            temperature: Some(temperature),
            ..self
        }
    }

    /// The model's id.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The instructions, where there are any.
    #[must_use]
    pub fn instructions(&self) -> Option<&str> {
        self.system.as_deref()
    }

    /// The messages, in their order.
    #[must_use]
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The schema the answer is held to.
    #[must_use]
    pub const fn schema(&self) -> &Schema {
        &self.schema
    }

    /// The most tokens the model may answer with.
    #[must_use]
    pub const fn most_tokens(&self) -> u32 {
        self.longest
    }

    /// The temperature, where one is set.
    #[must_use]
    pub const fn at_temperature(&self) -> Option<f64> {
        self.temperature
    }

    /// Whether every provider can be asked it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadModel`], [`Kind::BadMessages`] and [`Kind::BadSetting`],
    /// as they say.
    pub(crate) fn checked(&self) -> Result<(), InferError> {
        named(&self.model)?;
        if self.longest == 0
            || self
                .temperature
                .is_some_and(|degree| !(0.0..=MOST_TEMPERATURE).contains(&degree))
        {
            return Err(InferError::new(Kind::BadSetting));
        }
        let turns = self
            .messages
            .iter()
            .zip(self.messages.iter().skip(1))
            .all(|(one, next)| one.role != next.role);
        let ends = [self.messages.first(), self.messages.last()]
            .iter()
            .all(|message| message.is_some_and(|message| message.role == Role::User));
        let filled = self.messages.iter().all(|message| {
            !message.parts.is_empty()
                && message.parts.iter().all(|part| match part {
                    Part::Text(text) => !text.is_empty(),
                    Part::Image(image) => message.role == Role::User && !image.bytes.is_empty(),
                })
        });
        if !(turns && ends && filled) {
            return Err(InferError::new(Kind::BadMessages));
        }
        Ok(())
    }
}
