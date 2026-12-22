//! What a service is asked to translate: the texts, each in parts to
//! translate and parts to keep as they are, and the languages and settings
//! they are translated with.

use lunarlight_locale::Tag;

use crate::api::MOST_NAME;
use crate::error::{Error, Kind};

/// A part of a text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Piece {
    /// Words to translate.
    Translate(String),
    /// What is kept as it is, such as a placeholder or a tag: the service
    /// is told not to translate it, and whatever it answers in its place,
    /// the translation holds it as it was written here.
    Keep(String),
}

/// One text to translate, in [`Piece`]s.
///
/// A text with no part to keep is sent as it is. Where any text of a
/// request has one, every text of it is sent as the markup the service
/// keeps parts by, and read back from it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Text {
    pieces: Vec<Piece>,
}

impl Text {
    /// A text with no part yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { pieces: Vec::new() }
    }

    /// The same text, with `words` to translate after what it holds.
    #[must_use]
    pub fn translate(mut self, words: &str) -> Self {
        self.pieces.push(Piece::Translate(words.to_owned()));
        self
    }

    /// The same text, with `kept` after what it holds, kept as it is.
    #[must_use]
    pub fn keep(mut self, kept: &str) -> Self {
        self.pieces.push(Piece::Keep(kept.to_owned()));
        self
    }

    /// Its parts, in order.
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The parts it keeps, in order: the `n`th is the one its markup
    /// numbers `n`.
    pub(crate) fn kept(&self) -> impl Iterator<Item = &str> {
        self.pieces.iter().filter_map(|piece| match piece {
            Piece::Keep(kept) => Some(kept.as_str()),
            Piece::Translate(_) => None,
        })
    }

    /// Whether it keeps a part.
    pub(crate) fn keeps(&self) -> bool {
        self.kept().next().is_some()
    }
}

/// A text of words to translate alone.
impl From<&str> for Text {
    fn from(words: &str) -> Self {
        Self::new().translate(words)
    }
}

/// A text of words to translate alone.
impl From<String> for Text {
    fn from(words: String) -> Self {
        Self {
            pieces: vec![Piece::Translate(words)],
        }
    }
}

/// How formal a translation is: DeepL's `formality`.
///
/// A formality a service cannot hold to is refused, unless it is only
/// preferred: a preference is followed where the service, and the language,
/// can follow it, and left out where not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Formality {
    /// The service's own.
    #[default]
    Default,
    /// More formal, or the request is refused.
    More,
    /// Less formal, or the request is refused.
    Less,
    /// More formal, where the service and the language can be.
    PreferMore,
    /// Less formal, where the service and the language can be.
    PreferLess,
}

impl Formality {
    /// Every formality.
    pub const ALL: [Self; 5] = [
        Self::Default,
        Self::More,
        Self::Less,
        Self::PreferMore,
        Self::PreferLess,
    ];

    /// Its name, as DeepL writes it: `default`, `more`, `less`,
    /// `prefer_more` or `prefer_less`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::More => "more",
            Self::Less => "less",
            Self::PreferMore => "prefer_more",
            Self::PreferLess => "prefer_less",
        }
    }

    /// Whether a service that cannot hold to it refuses it.
    pub(crate) const fn required(self) -> bool {
        matches!(self, Self::More | Self::Less)
    }
}

// `Formality::named`, the formality whose name a caller or a file wrote,
// and `Formality::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(Formality);

/// What a service is asked: the texts, the language to translate them to,
/// the one they are in where the caller knows it, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translate {
    texts: Vec<Text>,
    from: Option<Tag>,
    to: Tag,
    formality: Formality,
    glossary: Option<String>,
    context: Option<String>,
}

impl Translate {
    /// Texts to translate to `to`, from a language the service detects.
    ///
    /// # Errors
    ///
    /// [`Kind::BadLanguage`] where `to` names no language.
    pub fn new(to: Tag) -> Result<Self, Error> {
        Ok(Self {
            texts: Vec::new(),
            from: None,
            to: spoken(to)?,
            formality: Formality::Default,
            glossary: None,
            context: None,
        })
    }

    /// The same, the texts being in `from`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadLanguage`] where `from` names no language.
    pub fn from(self, from: Tag) -> Result<Self, Error> {
        Ok(Self {
            from: Some(spoken(from)?),
            ..self
        })
    }

    /// The same, with `text` after the texts it holds.
    #[must_use]
    pub fn text(mut self, text: impl Into<Text>) -> Self {
        self.texts.push(text.into());
        self
    }

    /// The same, with `texts` after the texts it holds.
    #[must_use]
    pub fn texts<T: Into<Text>>(mut self, texts: impl IntoIterator<Item = T>) -> Self {
        self.texts.extend(texts.into_iter().map(Into::into));
        self
    }

    /// The same, translated as formally as `formality` says.
    #[must_use]
    pub fn formality(self, formality: Formality) -> Self {
        Self { formality, ..self }
    }

    /// The same, translated with the glossary of `id`: DeepL's, or one
    /// of Google's in the API's project and location.
    ///
    /// # Errors
    ///
    /// [`Kind::BadGlossary`] where `id` is not 1 to [`MOST_NAME`] ASCII
    /// letters, digits, `-` and `_`.
    pub fn glossary(self, id: &str) -> Result<Self, Error> {
        if !glossary_id(id) {
            return Err(Error::new(Kind::BadGlossary));
        }
        Ok(Self {
            glossary: Some(id.to_owned()),
            ..self
        })
    }

    /// The same, with `context`, words that are not translated, such as
    /// where the texts are shown, that tell a service what they mean.
    ///
    /// DeepL alone reads it, and bills nothing for it. Every other service
    /// translates without it, as a hint is meant to be left out where it
    /// cannot be read; [`Service::takes_context`](crate::Service::takes_context)
    /// tells which.
    #[must_use]
    pub fn context(self, context: &str) -> Self {
        Self {
            context: Some(context.to_owned()),
            ..self
        }
    }

    /// The texts, in order.
    #[must_use]
    pub fn all_texts(&self) -> &[Text] {
        &self.texts
    }

    /// The language the texts are in, where the caller named it.
    #[must_use]
    pub const fn source(&self) -> Option<&Tag> {
        self.from.as_ref()
    }

    /// The language the texts are translated to.
    #[must_use]
    pub const fn target(&self) -> &Tag {
        &self.to
    }

    /// How formally they are translated.
    #[must_use]
    pub const fn at_formality(&self) -> Formality {
        self.formality
    }

    /// The glossary they are translated with, where there is one.
    #[must_use]
    pub fn with_glossary(&self) -> Option<&str> {
        self.glossary.as_deref()
    }

    /// The context they are translated in, where there is one.
    #[must_use]
    pub fn in_context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// The same settings, translating `texts` in place of its own.
    pub(crate) fn with_texts(&self, texts: Vec<Text>) -> Self {
        Self {
            texts,
            ..self.clone()
        }
    }
}

/// `tag`, where it names a language.
fn spoken(tag: Tag) -> Result<Tag, Error> {
    match tag.language() {
        Some(_) => Ok(tag),
        None => Err(Error::new(Kind::BadLanguage)),
    }
}

/// Whether `id` is 1 to [`MOST_NAME`] ASCII letters, digits, `-` and `_`,
/// as DeepL's and Google's glossary ids are, so that it goes into a URL's
/// path as it is.
pub(crate) fn glossary_id(id: &str) -> bool {
    (1..=MOST_NAME).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[cfg(test)]
mod tests;
