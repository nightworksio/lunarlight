//! Why a catalog is not read, and where.

use lunarlight_said::{Message, Name};

use crate::messages;

/// What is wrong with a file of a catalog, as a file. What is wrong with
/// what its messages say is a [`Finding`](crate::Finding).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// It is not TOML, or more of it than is read.
    Toml(lunarlight_toml::Kind),
    /// The catalog has no file of this name, and cannot be without one.
    NoFile,
    /// The file is named after no language: a language's file is its tag in
    /// the canonical form and `.toml`, `pt-BR.toml`.
    BadLanguage,
    /// A key nothing reads here, which a misspelt one is too.
    UnknownKey,
    /// A key that is needed and not there.
    MissingKey,
    /// A value of another type than its key takes.
    WrongType,
    /// A part of an id, or the name of an argument, that is not lower-case
    /// ASCII letters, digits and `_` after a letter, that is one of the
    /// words an entry's own keys are, or that makes an id longer than
    /// [`MOST_ID_BYTES`](crate::MOST_ID_BYTES).
    BadName,
    /// A word that is none of those its key takes.
    UnknownWord,
    /// A file of code the settings name before, which would be written over.
    RepeatedFile,
    /// More messages than are read.
    TooManyMessages {
        /// The most messages that are read.
        limit: usize,
    },
}

impl ErrorKind {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever its message is worded as. What the TOML is refused for has
    /// the name the reader of TOML gives it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Toml(kind) => kind.name(),
            Self::NoFile => "no_file",
            Self::BadLanguage => "bad_language",
            Self::UnknownKey => "unknown_key",
            Self::MissingKey => "missing_key",
            Self::WrongType => "wrong_type",
            Self::BadName => "bad_name",
            Self::UnknownWord => "unknown_word",
            Self::RepeatedFile => "repeated_file",
            Self::TooManyMessages { .. } => "too_many_messages",
        }
    }
}

impl ErrorKind {
    fn message(self) -> Message<'static> {
        match self {
            Self::Toml(kind) => messages::kind_toml(Name::of(kind.name())),
            Self::NoFile => messages::kind_no_file(),
            Self::BadLanguage => messages::kind_bad_language(),
            Self::UnknownKey => messages::kind_unknown_key(),
            Self::MissingKey => messages::kind_missing_key(),
            Self::WrongType => messages::kind_wrong_type(),
            Self::BadName => messages::kind_bad_name(),
            Self::UnknownWord => messages::kind_unknown_word(),
            Self::RepeatedFile => messages::kind_repeated_file(),
            Self::TooManyMessages { limit } => messages::kind_too_many_messages(limit),
        }
    }
}

lunarlight_said::says!(ErrorKind);

/// Why a catalog is not read: what is wrong, in which file, and at which
/// key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    reason: ErrorKind,
    file: String,
    path: String,
    line: Option<usize>,
}

impl Error {
    pub(crate) fn new(reason: ErrorKind, file: &str, path: &[String], line: Option<usize>) -> Self {
        Self {
            reason,
            file: file.to_owned(),
            path: path.join("."),
            line,
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> ErrorKind {
        self.reason
    }

    /// The kind of the error, in `snake_case`: the name of its
    /// [`reason`](Self::reason).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The file, by its name in the catalog's directory.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The key path it is about, its steps joined by `.`, and nothing where
    /// it is about the whole file.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The line, the first being 1, where it is about one.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }
}

impl Error {
    /// `en.toml:7: tag.too_long.note: this key is needed and not there`.
    fn message(&self) -> Message<'static> {
        let mut what = self.reason.message();
        if !self.path.is_empty() {
            what = messages::placed_path(&self.path, &what).into_owned();
        }
        match self.line {
            Some(line) => messages::placed_line(&self.file, line, &what).into_owned(),
            None => messages::placed_file(&self.file, &what).into_owned(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
