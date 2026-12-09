//! Why a file is not read or not changed, and where.

use std::fmt;

use lunarlight_lines::{Ends, Place};

/// What is wrong.
///
/// None of them holds a part of the file or of what was to be written: a
/// file of settings holds credentials, and an error is the thing most
/// often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The file is longer than the caller allows.
    TooLarge {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// The file has more lines than the caller allows.
    TooManyLines {
        /// The most lines the caller allows.
        limit: usize,
    },
    /// A region's owner holds a line end, which would end the line of its
    /// mark and start another the next reader takes as the file's own.
    LineBreak,
    /// A key or a section that the format cannot write: in a `.env` file
    /// anything but letters, digits, `_`, `.` and `-`; an empty key or
    /// section in an INI file; an empty owner of a region.
    Key,
    /// A path that the format cannot name: an empty step, a `\` in a dotted
    /// path that escapes neither `.` nor `\`, or a number of steps the
    /// format has no place for.
    Path,
    /// The marks of a region or of a file are not each one line that says
    /// something, or the mark that opens a region begins the one that
    /// closes it, or the other way round, so that one could be read as
    /// the other.
    Marks,
    /// A region's body holds a line that starts as one of its marks, which
    /// would end the region early or open another inside it.
    Body,
    /// A list within a list was to be written into an INI file, which Qt
    /// writes only as its binary stream.
    Nested,
    /// A setting of a `.env` file opens a quote that nothing closes, and
    /// the value written would close it, so that setting, and the ones
    /// after it, would read otherwise. Compose refuses such a file.
    Unclosed,
    /// The YAML is refused, for the reason `lunarlight-yaml` names.
    Yaml(lunarlight_yaml::Kind),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects. A refusal of the YAML is named as
    /// `lunarlight-yaml` names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::LineBreak => "line_break",
            Self::Key => "key",
            Self::Path => "path",
            Self::Marks => "marks",
            Self::Body => "body",
            Self::Unclosed => "unclosed",
            Self::Nested => "nested",
            Self::Yaml(kind) => kind.name(),
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { limit } => write!(f, "the file is longer than {limit} bytes"),
            Self::TooManyLines { limit } => write!(f, "the file has more than {limit} lines"),
            Self::LineBreak => f.write_str("what is written into one line holds a line end"),
            Self::Key => f.write_str("the format cannot write the key or the section"),
            Self::Path => f.write_str("the format cannot name the path"),
            Self::Marks => f.write_str("the marks could be read as each other or as nothing"),
            Self::Body => f.write_str("the region's body holds a line that starts as a mark"),
            Self::Unclosed => f.write_str("a quote nothing closes would take the value written"),
            Self::Nested => f.write_str("a list within a list has no place in an INI file"),
            Self::Yaml(kind) => kind.fmt(f),
        }
    }
}

/// Why a file was not read or not changed, and where, where the file is
/// the reason.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Option<Place>,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`.
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self {
            kind,
            place: Some(Place::new(text, Ends::Newline, at)),
        }
    }

    /// The error of `kind` in what the caller asked, which no place in the
    /// file is the reason for.
    pub(crate) const fn asked(kind: Kind) -> Self {
        Self { kind, place: None }
    }

    /// The refusal of the YAML `text`.
    pub(crate) fn yaml(error: &lunarlight_yaml::Error, text: &str) -> Self {
        Self {
            kind: Kind::Yaml(error.reason()),
            place: Some(Place::new(text, Ends::All, error.at())),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where it is, in bytes from the start of the file: where the file
    /// passes a bound, or what the YAML reader names. Nothing where what
    /// was asked is the reason, such as a key no file can hold.
    #[must_use]
    pub fn at(&self) -> Option<usize> {
        self.place.map(Place::offset)
    }

    /// The line [`at`](Self::at) is on, counted from one.
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        self.place.map(Place::line)
    }
}

/// `line 3: the file has more than 2 lines`, or the kind alone where no
/// place in the file is the reason.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.place {
            Some(place) => write!(f, "{place}: {}", self.kind),
            None => self.kind.fmt(f),
        }
    }
}

/// The kind, the byte and the line, each a field of its own, as a log
/// reads them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.place.map(Place::offset))
            .field("line", &self.place.map(Place::line))
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_name_and_says_what_it_means() {
        let kinds = [
            (
                Kind::TooLarge { limit: 2 },
                "too_large",
                "the file is longer than 2 bytes",
            ),
            (
                Kind::TooManyLines { limit: 2 },
                "too_many_lines",
                "the file has more than 2 lines",
            ),
            (
                Kind::LineBreak,
                "line_break",
                "what is written into one line holds a line end",
            ),
            (
                Kind::Key,
                "key",
                "the format cannot write the key or the section",
            ),
            (Kind::Path, "path", "the format cannot name the path"),
            (
                Kind::Marks,
                "marks",
                "the marks could be read as each other or as nothing",
            ),
            (
                Kind::Body,
                "body",
                "the region's body holds a line that starts as a mark",
            ),
            (
                Kind::Nested,
                "nested",
                "a list within a list has no place in an INI file",
            ),
            (
                Kind::Unclosed,
                "unclosed",
                "a quote nothing closes would take the value written",
            ),
            (
                Kind::Yaml(lunarlight_yaml::Kind::NoPath),
                "no_path",
                "the path names no value",
            ),
        ];
        for (kind, name, says) in kinds {
            assert_eq!(kind.name(), name);
            assert_eq!(kind.to_string(), says);
        }
    }

    #[test]
    fn an_error_says_where_the_file_is_the_reason_and_nothing_where_it_is_not() {
        let placed = Error::new(Kind::TooManyLines { limit: 1 }, "a\nb\n", 2);
        assert_eq!((placed.at(), placed.line()), (Some(2), Some(2)));
        assert_eq!(placed.to_string(), "line 2: the file has more than 1 lines");
        assert_eq!(placed.reason(), Kind::TooManyLines { limit: 1 });
        assert_eq!(
            format!("{placed:?}"),
            "Error { kind: TooManyLines { limit: 1 }, at: Some(2), line: Some(2) }"
        );
        let asked = Error::asked(Kind::Key);
        assert_eq!((asked.at(), asked.line()), (None, None));
        assert_eq!(
            asked.to_string(),
            "the format cannot write the key or the section"
        );
        assert_eq!(asked.kind(), "key");
    }
}
