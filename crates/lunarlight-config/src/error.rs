//! Why a file is not read or not changed, and where: the byte, the line
//! and the column, and the key path of the setting it is about.

use std::fmt;

use lunarlight_lines::{Ends, Lines, Place, Unit};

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
    /// A key the file, its section or its table does not have, or in a
    /// TOML file an item past the end of an array or, for an edit that
    /// needs a key of a table, the file's own table. In a TOML file it is
    /// at the first byte that names the table or the array the path stops
    /// in; in a `.env` or an INI file, what was asked is the reason.
    NoPath,
    /// In a TOML file, a path that steps into a value of another kind: a
    /// key into what is no table, an index into what is no array, a value
    /// that can only be a table, an item of an array of tables, or an index
    /// among a table's members that TOML has no place for a key at. At the
    /// first byte that names that value.
    Mismatch,
    /// A key added to the file, its section or its table, which has it
    /// already, at the first byte of the key that is there.
    KeyExists,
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
    /// A TOML reader refused the file, for the reason its message says, as
    /// [`Error::toml`] reads it; or [`Toml`](crate::Toml) refuses one it
    /// reads, as a TOML reader would.
    Toml(crate::toml::Reason),
    /// [`Php`](crate::Php) refuses a file, or a value to write, for the
    /// reason it names.
    Php(crate::php::Reason),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects. A refusal of the YAML is named as
    /// `lunarlight-yaml` names it, and one of a TOML reader by its
    /// [`Reason`](crate::toml::Reason).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::LineBreak => "line_break",
            Self::Key => "key",
            Self::Path => "path",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::KeyExists => "key_exists",
            Self::Marks => "marks",
            Self::Body => "body",
            Self::Unclosed => "unclosed",
            Self::Nested => "nested",
            Self::Yaml(kind) => kind.name(),
            Self::Toml(reason) => reason.name(),
            Self::Php(reason) => reason.name(),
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
            Self::LineBreak => f.write_str("what is written into one line holds a line end"),
            Self::Key => f.write_str("the format cannot write the key or the section"),
            Self::Path => f.write_str("the format cannot name the path"),
            Self::NoPath => f.write_str("the path names no value"),
            Self::Mismatch => f.write_str("the path steps into a value of another kind"),
            Self::KeyExists => f.write_str("the table has that key already"),
            Self::Marks => f.write_str("the marks could be read as each other or as nothing"),
            Self::Body => f.write_str("the region's body holds a line that starts as a mark"),
            Self::Unclosed => f.write_str("a quote nothing closes would take the value written"),
            Self::Nested => f.write_str("a list within a list has no place in an INI file"),
            Self::Yaml(kind) => kind.fmt(f),
            Self::Toml(reason) => reason.fmt(f),
            Self::Php(reason) => reason.fmt(f),
        }
    }
}

/// Why a file was not read or not changed, and where: where the file is
/// the reason, its byte, line and column; and where it is about one
/// setting, the key path of that setting.
///
/// A config file is read by a person who fixes it in an editor, so an
/// error says where as the editor counts: the line from one, and the
/// column from one in characters, on the lines the format reads, so a
/// line of non-ASCII text is counted as it is shown. The key path is the
/// steps [`path::get`](crate::path::get) reaches the setting by. It names
/// a setting the file holds, so neither the message nor `Debug` writes it:
/// the caller that shows it to the file's author asks for it, as its
/// steps or, with [`with_path`](Self::with_path), in the message.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Option<Place>,
    column: Option<usize>,
    path: Option<Vec<String>>,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`, a file whose lines end at
    /// `\n`, a `\r` before it part of the end.
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self::placed(kind, text, Ends::Newline, at)
    }

    /// The error of `kind` at byte `at` of `text`, on the lines `ends` ends.
    fn placed(kind: Kind, text: &str, ends: Ends, at: usize) -> Self {
        Self {
            kind,
            place: Some(Place::new(text, ends, at)),
            column: Some(column(text, ends, at)),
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

    /// The refusal of the YAML `text`, whose lines end at `\n`, `\r\n` and a
    /// lone `\r`, as YAML's do.
    pub(crate) fn yaml(error: &lunarlight_yaml::Error, text: &str) -> Self {
        Self::placed(Kind::Yaml(error.reason()), text, Ends::All, error.at())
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
    /// message: a TOML reader's refusal and a program's of a setting carry
    /// their reason's [`fix`](crate::toml::Reason::fix). Nothing for any other
    /// error: what to do about one is the caller's to say, or the `problem`
    /// feature's explanation's.
    #[must_use]
    pub const fn fix(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Toml(reason) => Some(reason.fix()),
            _ => None,
        }
    }

    /// Where it is, in bytes from the start of the file: where the file
    /// passes a bound, or what the YAML or the TOML reader names. Nothing
    /// where what was asked is the reason, such as a key no file can hold,
    /// or where the TOML reader named no place.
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
    /// [`path::get`](crate::path::get) reaches it by, where it is about
    /// one: the setting whose quote is open, the key that was asked to be
    /// set or reached, or the setting a TOML reader's refusal is at. A key
    /// in a section of an INI file is its section and then its groups; a
    /// key in no section is one step, which may hold `/`. A TOML file's
    /// path holds the index of an item of an array, from `0`, as a step.
    #[must_use]
    pub fn path(&self) -> Option<&[String]> {
        self.path.as_deref()
    }

    /// The message with the key path of the setting it is about, for a
    /// caller that shows it to the file's author: `line 3, column 5,
    /// setting server.port: …`, or `setting server.port: …` where no place
    /// in the file is the reason. The path is written as
    /// [`path::dotted`](crate::path::dotted) reads it back, a `.` or a `\`
    /// within a step behind a `\`. An error about no one setting says what
    /// its own message says.
    ///
    /// ```
    /// use lunarlight_config::{Format, Limits, path};
    ///
    /// let error = path::get(Format::Dotenv, "", &["A", "B"], &Limits::default()).unwrap_err();
    /// assert_eq!(error.to_string(), "the format cannot name the path");
    /// assert_eq!(error.with_path().to_string(), "setting A.B: the format cannot name the path");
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
/// the line `ends` puts it on. A byte inside a character is that
/// character's, and one past the end is where the text ends.
fn column(text: &str, ends: Ends, at: usize) -> usize {
    let at = text.floor_char_boundary(at.min(text.len()));
    // The offset is within the text and starts a character, so it has a
    // position.
    Lines::with_ends(text, ends)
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
                Kind::TooLarge { limit: 1 },
                "too_large",
                "the file is longer than 1 byte",
            ),
            (
                Kind::TooManyLines { limit: 1 },
                "too_many_lines",
                "the file has more than 1 line",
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
            (Kind::NoPath, "no_path", "the path names no value"),
            (
                Kind::Mismatch,
                "mismatch",
                "the path steps into a value of another kind",
            ),
            (
                Kind::KeyExists,
                "key_exists",
                "the table has that key already",
            ),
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
        assert_eq!(
            (placed.at(), placed.line(), placed.column()),
            (Some(2), Some(2), Some(1))
        );
        assert_eq!(
            placed.to_string(),
            "line 2, column 1: the file has more than 1 line"
        );
        assert_eq!(placed.reason(), Kind::TooManyLines { limit: 1 });
        assert_eq!(
            format!("{placed:?}"),
            "Error { kind: TooManyLines { limit: 1 }, at: Some(2), line: Some(2), column: Some(1), steps: None }"
        );
        let asked = Error::asked(Kind::Key);
        assert_eq!(
            (asked.at(), asked.line(), asked.column(), asked.path()),
            (None, None, None, None)
        );
        assert_eq!(
            asked.to_string(),
            "the format cannot write the key or the section"
        );
        assert_eq!(asked.kind(), "key");
        // What to do about an error of the files this crate edits is the
        // caller's to say: only a TOML reader's refusal carries a fix.
        assert_eq!((placed.fix(), asked.fix()), (None, None));
    }

    #[test]
    fn a_column_counts_the_characters_of_its_line_as_the_format_ends_lines() {
        let at = |text: &str, ends: Ends, offset: usize| {
            let error = Error::placed(Kind::Body, text, ends, offset);
            (error.line(), error.column())
        };
        // `é` is two bytes and one column, and `👩` four bytes and one.
        assert_eq!(at("ab\né👩x", Ends::Newline, 9), (Some(2), Some(3)));
        assert_eq!(at("ab\né👩x", Ends::Newline, 3), (Some(2), Some(1)));
        // A byte inside a character is that character's.
        assert_eq!(at("é👩x", Ends::Newline, 4), (Some(1), Some(2)));
        // Past the end, where the text ends.
        assert_eq!(at("ab\ncd", Ends::Newline, 99), (Some(2), Some(3)));
        // A line end is on the line it ends, `\r\n` one end under both.
        assert_eq!(at("ab\r\ncd", Ends::Newline, 3), (Some(1), Some(4)));
        assert_eq!(at("ab\r\ncd", Ends::All, 3), (Some(1), Some(4)));
        // A lone `\r` ends a line of YAML, and is a character of an env file's.
        assert_eq!(at("ab\rcd", Ends::All, 4), (Some(2), Some(2)));
        assert_eq!(at("ab\rcd", Ends::Newline, 4), (Some(1), Some(5)));
        assert_eq!(at("", Ends::All, 0), (Some(1), Some(1)));
    }

    #[test]
    fn a_key_path_is_kept_unwritten_and_the_first_named_holds() {
        let error = Error::new(Kind::Unclosed, "A='\n", 0).about(&["A"]);
        assert_eq!(error.path(), Some(["A".to_owned()].as_slice()));
        let again = error.clone().about(&["B", "C"]);
        assert_eq!(again.path(), error.path());
        assert_eq!(
            error.to_string(),
            "line 1, column 1: a quote nothing closes would take the value written"
        );
        assert!(format!("{error:?}").ends_with("steps: Some(1) }"));
        assert!(!format!("{error:?}").contains('A'));
        let asked = Error::asked(Kind::Path).about(&["server", "port"]);
        assert_eq!(asked.path().map(<[String]>::len), Some(2));
        assert_eq!(asked.to_string(), "the format cannot name the path");
    }

    #[test]
    fn a_message_with_its_path_names_the_setting_as_a_dotted_path_reads_it() {
        let placed = Error::new(Kind::Unclosed, "A='\n", 2).about(&["A"]);
        assert_eq!(
            placed.with_path().to_string(),
            "line 1, column 3, setting A: a quote nothing closes would take the value written"
        );
        let steps = ["a.b", "c\\d", "e"];
        let asked = Error::asked(Kind::Path).about(&steps);
        let written = asked.with_path().to_string();
        assert_eq!(
            written,
            "setting a\\.b.c\\\\d.e: the format cannot name the path"
        );
        let path = written
            .strip_prefix("setting ")
            .and_then(|rest| rest.strip_suffix(": the format cannot name the path"))
            .unwrap();
        assert_eq!(crate::path::dotted(path).unwrap(), steps);
        // About no one setting, it says what its message says.
        let unplaced = Error::new(Kind::TooManyLines { limit: 1 }, "a\nb\n", 2);
        assert_eq!(unplaced.with_path().to_string(), unplaced.to_string());
        assert_eq!(
            Error::asked(Kind::Key).with_path().to_string(),
            "the format cannot write the key or the section"
        );
        // The message and `Debug` still keep it unwritten.
        assert!(!asked.to_string().contains("setting"));
        assert!(!format!("{asked:?}").contains("a.b"));
    }
}
