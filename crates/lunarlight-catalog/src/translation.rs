//! The messages in another language: `nl.toml`.

use lunarlight_locale::Tag;

use crate::read::{File, Table};
use crate::{Entry, Error, ErrorKind, Limits};

/// How far a translation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum State {
    /// Nobody who reads the language has approved it: a machine wrote it, or
    /// a person who has not finished.
    Draft,
    /// Someone who reads the language has approved it.
    Reviewed,
}

// `State::named`, by the word a catalog writes.
lunarlight_named::named!(State);

impl State {
    /// Every state.
    pub const ALL: [Self; 2] = [Self::Draft, Self::Reviewed];

    /// The word a catalog writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Reviewed => "reviewed",
        }
    }
}

/// A message in another language, as its file has it:
///
/// ```toml
/// [tag.not_utf8]
/// message = "de taaltag is geen UTF-8"
/// state = "draft"
/// source = "e3b0c44298fc1c14"
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translated {
    id: String,
    message: String,
    state: State,
    source: String,
}

impl Translated {
    /// `message` as a translation of `entry`, `state` far, made from the
    /// English the entry has: what [`check_translation`](crate::check_translation)
    /// takes of a text that is in no file yet.
    #[must_use]
    pub fn of(entry: &Entry, message: &str, state: State) -> Self {
        Self {
            id: entry.id().to_owned(),
            message: message.to_owned(),
            state,
            source: entry.source(),
        }
    }

    /// It, made from the English `source` names, as
    /// [`source_of`](crate::source_of) names it: for a text made from an
    /// earlier English than the entry has.
    #[must_use]
    pub fn made_from(self, source: &str) -> Self {
        Self {
            source: source.to_owned(),
            ..self
        }
    }

    /// Its id, without the prefix of the catalog.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The message, in `MessageFormat` 2.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// How far it is.
    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    /// What it was made from: [`source_of`](crate::source_of) the English of
    /// that moment.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
}

/// The file the messages in `language` are in, by its name in a catalog's
/// directory.
pub(crate) fn file_of(language: &Tag) -> String {
    format!("{language}.toml")
}

/// The messages of a catalog in one other language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    language: Tag,
    messages: Vec<Translated>,
}

impl Translation {
    /// The language.
    #[must_use]
    pub const fn language(&self) -> &Tag {
        &self.language
    }

    /// The file it is in, by its name in the catalog's directory.
    #[must_use]
    pub fn file(&self) -> String {
        file_of(&self.language)
    }

    /// Its messages, in the order the file has them.
    #[must_use]
    pub fn messages(&self) -> &[Translated] {
        &self.messages
    }

    /// The translation `file` holds, whose name is its language.
    pub(crate) fn read(file: File<'_>, limits: Limits) -> Result<Self, Error> {
        // One spelling of a language is one file: a second would be a second
        // translation, and which one is shown a matter of chance.
        let tag = file.name.strip_suffix(".toml");
        let language = tag
            .and_then(|tag| tag.parse::<Tag>().ok())
            .filter(|language| Some(language.canonical().as_str()) == tag)
            .ok_or_else(|| file.error(ErrorKind::BadLanguage, &[]))?;
        let root = file.root(limits)?;
        let mut messages = Vec::new();
        Table::of(file, Vec::new(), &root)?.messages(limits, &translated, &mut messages)?;
        Ok(Self { language, messages })
    }
}

fn translated(table: &Table<'_>) -> Result<Translated, Error> {
    table.only(&["message", "state", "source"])?;
    let state = State::named(table.needed("state")?);
    Ok(Translated {
        id: table.path().join("."),
        message: table.needed("message")?.to_owned(),
        state: state.ok_or_else(|| table.error(ErrorKind::UnknownWord, "state"))?,
        source: table.needed("source")?.to_owned(),
    })
}

#[cfg(test)]
mod tests;
