//! Why a file is not read or not changed, and where: the byte, the line
//! and the column, and the key path of the setting it is about.

use std::fmt;
use std::ops::Range;

use lunarlight_lines::{Ends, Lines, Place, Unit};

use crate::{Reason, path, place};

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
    /// A key the file or its table does not have, an item past the end of
    /// an array or, for an edit that needs a key of a table, the file's
    /// own table. At the first byte that names the table or the array the
    /// path stops in.
    NoPath,
    /// A path that steps into a value of another kind: a key into what is
    /// no table, an index into what is no array, a value that can only be
    /// a table, an item of an array of tables, or an index among a table's
    /// members that TOML has no place for a key at. At the first byte that
    /// names that value.
    Mismatch,
    /// A key added to a table that has it already, at the first byte of
    /// the key that is there.
    KeyExists,
    /// A TOML reader refused the file, for the reason its message says, as
    /// [`Error::refused`] reads it; a program refused a setting of it, as
    /// [`Error::setting`] places one; or [`Toml`](crate::Toml) refuses a
    /// file it reads, as a TOML reader would.
    Refused(Reason),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects. A refusal of a TOML reader is named by
    /// its [`Reason`].
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::KeyExists => "key_exists",
            Self::Refused(reason) => reason.name(),
        }
    }

    /// How to put it right, for the file's author to read beside the
    /// message: a TOML reader's refusal and a program's of a setting carry
    /// their reason's [`fix`](Reason::fix). Nothing for any other kind:
    /// what to do about one is the caller's to say, or the `problem`
    /// feature's explanation's.
    #[must_use]
    pub const fn fix(self) -> Option<&'static str> {
        match self {
            Self::Refused(reason) => Some(reason.fix()),
            _ => None,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { limit: 1 } => f.write_str("the file is longer than 1 byte"),
            Self::TooLarge { limit } => write!(f, "the file is longer than {limit} bytes"),
            Self::TooManyLines { limit: 1 } => f.write_str("the file has more than 1 line"),
            Self::TooManyLines { limit } => write!(f, "the file has more than {limit} lines"),
            Self::NoPath => f.write_str("the path names no value"),
            Self::Mismatch => f.write_str("the path steps into a value of another kind"),
            Self::KeyExists => f.write_str("the table has that key already"),
            Self::Refused(reason) => reason.fmt(f),
        }
    }
}

/// Why a file was not read or not changed, and where: where the file is
/// the reason, its byte, line and column; and where it is about one
/// setting, the key path of that setting.
///
/// A TOML file is read by a person who fixes it in an editor, so an error
/// says where as the editor counts: the line from one, and the column from
/// one in characters, so a line of non-ASCII text is counted as it is
/// shown. The key path is the steps [`Toml::get`](crate::Toml::get)
/// reaches the setting by. It names a setting the file holds, so neither
/// the message nor `Debug` writes it: the caller that shows it to the
/// file's author asks for it, as its steps or, with
/// [`with_path`](Self::with_path), in the message.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Option<Place>,
    column: Option<usize>,
    path: Option<Vec<String>>,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`, whose lines end at `\n`,
    /// a `\r` before it part of the end.
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self {
            kind,
            place: Some(Place::new(text, Ends::Newline, at)),
            column: Some(column(text, at)),
            path: None,
        }
    }

    /// The error of `kind` in what the caller asked, which no place in the
    /// file is the reason for.
    pub(crate) const fn asked(kind: Kind) -> Self {
        Self {
            kind,
            place: None,
            column: None,
            path: None,
        }
    }

    /// The same error, about the setting whose key path is `steps`, where
    /// it names none of its own: a setting at its place names itself first.
    pub(crate) fn about<S: AsRef<str>>(self, steps: &[S]) -> Self {
        if self.path.is_some() {
            return self;
        }
        Self {
            path: Some(steps.iter().map(|step| step.as_ref().to_owned()).collect()),
            ..self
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

    /// How to put it right, for the file's author to read beside the
    /// message: the [`fix`](Kind::fix) of the [`reason`](Self::reason).
    #[must_use]
    pub const fn fix(&self) -> Option<&'static str> {
        self.kind.fix()
    }

    /// Where it is, in bytes from the start of the file: where the file
    /// passes a bound, where the reader stops, or the first byte that
    /// names what a path stops at. Nothing where a TOML reader named no
    /// place.
    #[must_use]
    pub fn at(&self) -> Option<usize> {
        self.place.map(Place::offset)
    }

    /// The line [`at`](Self::at) is on, counted from one.
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        self.place.map(Place::line)
    }

    /// The column [`at`](Self::at) is in, counted from one in characters
    /// from the start of its line: a byte inside a character is that
    /// character's, and a byte past the end of the file is where it ends.
    #[must_use]
    pub const fn column(&self) -> Option<usize> {
        self.column
    }

    /// The key path of the setting the error is about, as the steps
    /// [`Toml::get`](crate::Toml::get) reaches it by, where it is about
    /// one: the key that was asked to be set or reached, or the setting a
    /// TOML reader's refusal is at. It holds the index of an item of an
    /// array, from `0`, as a step.
    #[must_use]
    pub fn path(&self) -> Option<&[String]> {
        self.path.as_deref()
    }

    /// The message with the key path of the setting it is about, for a
    /// caller that shows it to the file's author: `line 3, column 5,
    /// setting server.port: …`, or `setting server.port: …` where no place
    /// in the file is the reason. The steps are parted by `.`, a `.` or a
    /// `\` within a step behind a `\`. An error about no one setting says
    /// what its own message says.
    ///
    /// ```
    /// use lunarlight_toml::Error;
    ///
    /// let error = Error::setting("[server]\nport = 80\n", &["server", "port"]);
    /// assert_eq!(error.to_string(), "line 2, column 1: the program refuses the setting");
    /// assert_eq!(
    ///     error.with_path().to_string(),
    ///     "line 2, column 1, setting server.port: the program refuses the setting",
    /// );
    /// ```
    #[must_use]
    pub fn with_path(&self) -> impl fmt::Display + '_ {
        WithPath(self)
    }
}

/// An error's message with the key path of its setting.
struct WithPath<'e>(&'e Error);

impl fmt::Display for WithPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let error = self.0;
        let Some(path) = &error.path else {
            return error.fmt(f);
        };
        if let (Some(place), Some(column)) = (&error.place, error.column) {
            write!(f, "{place}, column {column}, ")?;
        }
        f.write_str("setting ")?;
        for (index, step) in path.iter().enumerate() {
            if index > 0 {
                f.write_str(".")?;
            }
            for character in step.chars() {
                if matches!(character, '.' | '\\') {
                    f.write_str("\\")?;
                }
                write!(f, "{character}")?;
            }
        }
        write!(f, ": {}", error.kind)
    }
}

/// The column of byte `at` of `text`, counted from one in characters on
/// its line. A byte inside a character is that character's, and one past
/// the end is where the text ends.
fn column(text: &str, at: usize) -> usize {
    let at = text.floor_char_boundary(at.min(text.len()));
    // The offset is within the text and starts a character, so it has a
    // position.
    Lines::with_ends(text, Ends::Newline)
        .position(at, Unit::Char)
        .map_or(1, |position| position.column)
}

/// `line 3, column 5: the file has more than 2 lines`, or the kind alone
/// where no place in the file is the reason. The key path is not written:
/// it names a setting of the file, and [`Error::with_path`] writes it.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.place, self.column) {
            (Some(place), Some(column)) => write!(f, "{place}, column {column}: {}", self.kind),
            _ => self.kind.fmt(f),
        }
    }
}

/// The kind, the byte, the line, the column and how many steps the key
/// path has, each a field of its own, as a log reads them: the steps
/// themselves name a setting of the file.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.place.map(Place::offset))
            .field("line", &self.place.map(Place::line))
            .field("column", &self.column)
            .field("steps", &self.path.as_ref().map(Vec::len))
            .finish()
    }
}

impl std::error::Error for Error {}

impl Error {
    /// A TOML reader's refusal of `text`, read at the byte its `span`
    /// starts at into the line, the column and the key path of the setting
    /// there, and its `message` into a [`Reason`]: `Error::refused(text,
    /// error.span(), error.message())` for a `toml` or a `toml_edit` error,
    /// or a `Spanned` value's span for a program's own check.
    ///
    /// The key path is the setting the byte is in, as a TOML reader reads
    /// the file up to it: the table a header opens, and in a header's key
    /// the table that key names; a key and a value of a line, through each
    /// array, by the item's index from `0`, and each inline table; and in
    /// what is between them, the table or the array that holds it. A
    /// [`Reason::MissingField`] adds the key the message names to the table's.
    /// A byte of the file's own table names no setting, and has no path;
    /// nor does the empty span at the start of the file, which a reader
    /// gives that table.
    ///
    /// A refusal the reader gives no span for has no place in the file, and
    /// no path. The message is read for its reason alone and not kept: it
    /// may quote the file, and the caller holds it already.
    ///
    /// ```
    /// use lunarlight_toml::{Error, Kind, Reason};
    ///
    /// let text = "[server]\nport = \"eighty\"\n";
    /// let error = Error::refused(text, Some(16..24), "invalid type: string \"eighty\", expected u16");
    /// assert_eq!(error.reason(), Kind::Refused(Reason::InvalidType));
    /// assert_eq!((error.line(), error.column()), (Some(2), Some(8)));
    /// assert_eq!(error.path(), Some(["server".to_owned(), "port".to_owned()].as_slice()));
    /// assert_eq!(error.to_string(), "line 2, column 8: a value is not of the type its setting takes");
    /// ```
    #[must_use]
    pub fn refused(text: &str, span: Option<Range<usize>>, message: &str) -> Self {
        let reason = Reason::of(message);
        let Some(span) = span else {
            return Self::asked(Kind::Refused(reason));
        };
        // A reader gives the file's own table the empty span at its start,
        // and every other table the bytes of its header, its key or its
        // braces: a span that ends where the file starts holds none of it,
        // and names no setting.
        let mut steps = if span.end == 0 {
            Vec::new()
        } else {
            path(text, span.start)
        };
        // Only serde's words for a missing field name a key this way.
        if let Some(key) = message
            .strip_prefix("missing field `")
            .and_then(|rest| rest.strip_suffix('`'))
        {
            steps.push(key.to_owned());
        }
        let error = Self::new(Kind::Refused(reason), text, span.start);
        if steps.is_empty() {
            error
        } else {
            error.about(&steps)
        }
    }

    /// A program's refusal of the setting at the key path `steps` of the
    /// TOML `text`, by a check of its own after the reader took it, read at
    /// the place the setting is written: [`Reason::RefusedSetting`], about
    /// that setting, at its line and its column.
    ///
    /// The steps are those [`Error::path`] holds, an item of an array its
    /// index from `0`, and the place is the first byte that names the
    /// whole path, as [`Error::refused`] reads that byte back into it: a key's
    /// first byte, a quote where it is quoted, in a header, a line's dotted
    /// key or an inline table alike; an item of an array its own first
    /// byte; and an entry of an array of tables, `[[vendor]]`'s second as
    /// `vendor`, `1`, the key that names it in its header. A key written in
    /// several places, a table some of whose keys are dotted and others in
    /// a header, is at the first.
    ///
    /// A setting the file leaves out, which the program missed, is at the
    /// place of the deepest table or array on its path the file writes,
    /// and one whose first step the file leaves out is at the start of the
    /// file, where a TOML reader places the file's own table. The error
    /// names the path whole either way. An empty path is the file's own
    /// table, at its start, and names no setting.
    ///
    /// ```
    /// use lunarlight_toml::{Error, Kind, Reason};
    ///
    /// let text = "[server]\nport = 80\n\n[[vendor]]\nid = \"a\"\n[[vendor]]\nid = \"a\"\n";
    /// let error = Error::setting(text, &["vendor", "1", "id"]);
    /// assert_eq!(error.reason(), Kind::Refused(Reason::RefusedSetting));
    /// assert_eq!((error.line(), error.column()), (Some(7), Some(1)));
    /// assert_eq!(
    ///     error.with_path().to_string(),
    ///     "line 7, column 1, setting vendor.1.id: the program refuses the setting",
    /// );
    /// // A setting the file leaves out is at its table's header.
    /// let missing = Error::setting(text, &["server", "host"]);
    /// assert_eq!((missing.line(), missing.column()), (Some(1), Some(2)));
    /// ```
    #[must_use]
    pub fn setting<S: AsRef<str>>(text: &str, steps: &[S]) -> Self {
        let sought: Vec<&str> = steps.iter().map(AsRef::as_ref).collect();
        let error = Self::new(
            Kind::Refused(Reason::RefusedSetting),
            text,
            place(text, &sought),
        );
        if steps.is_empty() {
            error
        } else {
            error.about(steps)
        }
    }
}

#[cfg(test)]
mod tests;
