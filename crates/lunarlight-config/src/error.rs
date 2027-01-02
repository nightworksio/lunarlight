//! Why a file is not read or not changed, and where: the byte, the line
//! and the column, and the key path of the setting it is about.

use std::fmt;
use std::ops::Range;

use lunarlight_lines::{Ends, Lines, Place, Unit};
use lunarlight_said::{Message, Sentence};

use crate::messages;

/// What is wrong.
///
/// None of them holds a part of the file or of what was to be written: a
/// file of settings holds credentials, and an error is the thing most
/// often printed.
///
/// A file past a bound is refused as this crate's [`TooLarge`](Self::TooLarge),
/// [`TooManyLines`](Self::TooManyLines) or [`TooDeep`](Self::TooDeep),
/// whichever format's reader found it, so that one match catches each in
/// every format; [`is_bound`](Self::is_bound) says whether a kind is one.
/// A format's own kind is held where no other format shares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The file is longer than the caller allows.
    TooLarge {
        /// The most bytes the caller allows.
        most: usize,
    },
    /// The file has more lines than the caller allows.
    TooManyLines {
        /// The most lines the caller allows.
        most: usize,
    },
    /// What the file holds is nested deeper than its format's reader
    /// reads: JSON's arrays and objects, YAML's sequences and mappings,
    /// TOML's lists and tables, PHP's arrays, or the code within PHP's
    /// strings, and XML's elements; or a value to write, or a path, would
    /// nest them so.
    TooDeep {
        /// The deepest they may be nested.
        most: usize,
    },
    /// A region's owner holds a line end, which would end the line of its
    /// mark and start another the next reader takes as the file's own.
    LineBreak,
    /// A key or a section that the format cannot write: in a `.env` file
    /// anything but letters, digits, `_`, `.` and `-`; an empty key or
    /// section in an INI file; a step that is no name in an XML file; an
    /// empty owner of a region.
    Key,
    /// A path that the format cannot name: an empty step, a `\` in a dotted
    /// path that escapes neither `.` nor `\`, a number of steps the format
    /// has no place for, or in an XML file an attribute that has no name,
    /// is no last step or is in no element.
    Path,
    /// A key the file, its section or its array does not have, or in a PHP
    /// file an index past the last element of an array or, for an edit
    /// that needs a key, the array the file returns. In a PHP file it is
    /// at the first byte of the array the path stops in; in a `.env` or an
    /// INI file, what was asked is the reason. In an XML file it is a root
    /// element of another name, or an index no element has, at the first
    /// byte of the element the path stops in.
    NoPath,
    /// In a PHP file, a path that steps into a value that is no array, and
    /// in an XML file one that would add an element beside words, at the
    /// first byte of that value or element.
    Mismatch,
    /// In a JSON or an XML file, a value to be written over that is no
    /// single one, at its first byte: an array or an object, or an element
    /// that holds an element, a comment or an instruction. They would be
    /// lost without a word.
    NotScalar,
    /// A key added to the file, its section or its array, which has it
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
    /// The YAML is refused, for the reason `lunarlight-yaml` names, but
    /// its bytes and its depth: its count of values and the length they
    /// say are bounds YAML alone has.
    Yaml(lunarlight_yaml::Kind),
    /// The TOML is refused, or an edit of it, for the reason
    /// `lunarlight-toml` names, but its bounds: a path that names nothing
    /// in it, or what a TOML reader or the program refuses it for,
    /// a [`Refused`](lunarlight_toml::Kind::Refused), as [`Error::toml`]
    /// and [`Error::toml_setting`] read one.
    Toml(lunarlight_toml::Kind),
    /// [`Php`](crate::Php) refuses a file, or a value to write, for the
    /// reason it names.
    Php(crate::php::Reason),
    /// The JSON is refused, or an edit of it, for the reason
    /// `lunarlight-json` names, but its bounds.
    Json(lunarlight_json::Kind),
    /// An XML file is refused, or a value to write into one, for the reason
    /// it names.
    Xml(crate::xml::Reason),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects. A refusal of the YAML is named as
    /// `lunarlight-yaml` names it, and one of the TOML as `lunarlight-toml`
    /// names it, a TOML reader's by its [`Reason`](lunarlight_toml::Reason). One
    /// of the JSON is named as `lunarlight-json` names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::TooDeep { .. } => "too_deep",
            Self::LineBreak => "line_break",
            Self::Key => "key",
            Self::Path => "path",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::NotScalar => "not_scalar",
            Self::KeyExists => "key_exists",
            Self::Marks => "marks",
            Self::Body => "body",
            Self::Unclosed => "unclosed",
            Self::Nested => "nested",
            Self::Yaml(kind) => kind.name(),
            Self::Toml(kind) => kind.name(),
            Self::Php(reason) => reason.name(),
            Self::Json(kind) => kind.name(),
            Self::Xml(reason) => reason.name(),
        }
    }
}

impl Kind {
    /// What is wrong, as the reader of the file's own format says it where
    /// that refused the file.
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { most } => lunarlight_said::refused::file_too_long(most).into(),
            Self::TooManyLines { most } => messages::kind_too_many_lines(most),
            Self::TooDeep { most } => messages::kind_too_deep(most),
            Self::LineBreak => messages::kind_line_break(),
            Self::Key => messages::kind_key(),
            Self::Path => messages::kind_path(),
            Self::NoPath => messages::kind_no_path(),
            Self::Mismatch => messages::kind_mismatch(),
            Self::NotScalar => messages::kind_not_scalar(),
            Self::KeyExists => messages::kind_key_exists(),
            Self::Marks => messages::kind_marks(),
            Self::Body => messages::kind_body(),
            Self::Unclosed => messages::kind_unclosed(),
            Self::Nested => messages::kind_nested(),
            Self::Yaml(kind) => Message::of(&kind).into_owned(),
            Self::Toml(kind) => Message::of(&kind).into_owned(),
            Self::Php(reason) => reason.message(),
            Self::Json(kind) => Message::of(&kind).into_owned(),
            Self::Xml(reason) => reason.message(),
        }
    }
}

impl Kind {
    /// Whether the file, or what was to be written into it, passed a bound
    /// that the caller may raise, rather than being wrong: its bytes, its
    /// lines or its depth, or a bound of YAML's own on how many values it
    /// holds and how long they say it is.
    #[must_use]
    pub const fn is_bound(self) -> bool {
        matches!(
            self,
            Self::TooLarge { .. }
                | Self::TooManyLines { .. }
                | Self::TooDeep { .. }
                | Self::Yaml(
                    lunarlight_yaml::Kind::TooMany { .. } | lunarlight_yaml::Kind::TooLong { .. }
                )
        )
    }

    /// The JSON reader's `kind`, a bound as this crate's own.
    pub(crate) const fn json(kind: lunarlight_json::Kind) -> Self {
        match kind {
            lunarlight_json::Kind::TooLarge { most: limit } => Self::TooLarge { most: limit },
            lunarlight_json::Kind::TooDeep { most: limit } => Self::TooDeep { most: limit },
            other => Self::Json(other),
        }
    }

    /// The YAML reader's `kind`, a bound it shares with other formats as
    /// this crate's own.
    pub(crate) const fn yaml(kind: lunarlight_yaml::Kind) -> Self {
        match kind {
            lunarlight_yaml::Kind::TooLarge { most: limit } => Self::TooLarge { most: limit },
            lunarlight_yaml::Kind::TooDeep { most: limit } => Self::TooDeep { most: limit },
            other => Self::Yaml(other),
        }
    }

    /// The TOML reader's `kind`, a bound as this crate's own.
    pub(crate) const fn toml(kind: lunarlight_toml::Kind) -> Self {
        match kind {
            lunarlight_toml::Kind::TooLarge { most: limit } => Self::TooLarge { most: limit },
            lunarlight_toml::Kind::TooManyLines { most: limit } => {
                Self::TooManyLines { most: limit }
            }
            lunarlight_toml::Kind::TooDeep { most: limit } => Self::TooDeep { most: limit },
            other => Self::Toml(other),
        }
    }
}

lunarlight_said::says!(Kind);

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
    pub(crate) fn placed(kind: Kind, text: &str, ends: Ends, at: usize) -> Self {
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
        Self::placed(Kind::yaml(error.reason()), text, Ends::All, error.at())
    }

    /// A TOML reader's refusal of `text`, read at the byte its `span`
    /// starts at into the line, the column and the key path of the setting
    /// there, and its `message` into a [`Reason`](lunarlight_toml::Reason), as
    /// [`lunarlight_toml::Error::refused`] reads one: `Error::toml(text,
    /// error.span(), error.message())` for a `toml` or a `toml_edit` error,
    /// or a `Spanned` value's span for a program's own check.
    ///
    /// So a program that reads its settings from TOML says where they are
    /// wrong as this crate says it of the files it edits, in one error.
    ///
    /// ```
    /// use lunarlight_config::{Error, Kind};
    /// use lunarlight_toml::{self as toml, Reason};
    ///
    /// let text = "[server]\nport = \"eighty\"\n";
    /// let error = Error::toml(text, Some(16..24), "invalid type: string \"eighty\", expected u16");
    /// assert_eq!(error.reason(), Kind::Toml(toml::Kind::Refused(Reason::InvalidType)));
    /// assert_eq!((error.line(), error.column()), (Some(2), Some(8)));
    /// assert_eq!(error.path(), Some(["server".to_owned(), "port".to_owned()].as_slice()));
    /// assert_eq!(error.to_string(), "line 2, column 8: a value is not of the type its setting takes");
    /// ```
    #[must_use]
    pub fn toml(text: &str, span: Option<Range<usize>>, message: &str) -> Self {
        lunarlight_toml::Error::refused(text, span, message).into()
    }

    /// A program's refusal of the setting at the key path `steps` of the
    /// TOML `text`, by a check of its own after the reader took it, read at
    /// the place the setting is written, as
    /// [`lunarlight_toml::Error::setting`] places one:
    /// [`Reason::RefusedSetting`](lunarlight_toml::Reason::RefusedSetting),
    /// about that setting, at its line and its column.
    ///
    /// ```
    /// use lunarlight_config::Error;
    ///
    /// let text = "[server]\nport = 80\n\n[[vendor]]\nid = \"a\"\n[[vendor]]\nid = \"a\"\n";
    /// let error = Error::toml_setting(text, &["vendor", "1", "id"]);
    /// assert_eq!(error.kind(), "refused_setting");
    /// assert_eq!(
    ///     error.with_path().to_string(),
    ///     "line 7, column 1, setting vendor.1.id: the program refuses the setting",
    /// );
    /// ```
    #[must_use]
    pub fn toml_setting<S: AsRef<str>>(text: &str, steps: &[S]) -> Self {
        lunarlight_toml::Error::setting(text, steps).into()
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
    /// their reason's [`fix`](lunarlight_toml::Reason::fix). Nothing for any other
    /// error: what to do about one is the caller's to say, or the `problem`
    /// feature's explanation's.
    #[must_use]
    pub const fn fix(&self) -> Option<Sentence<'static>> {
        match self.kind {
            Kind::Toml(kind) => kind.fix(),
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
    pub fn with_path(&self) -> Message<'static> {
        let Some(steps) = &self.path else {
            return self.message();
        };
        let (path, fault) = (Dotted(steps).to_string(), self.kind.message());
        match (self.line(), self.column) {
            (Some(line), Some(column)) => {
                messages::placed_setting(line, column, &path, &fault).into_owned()
            }
            _ => messages::setting(&path, &fault).into_owned(),
        }
    }

    /// `line 3, column 5: the file has more than 2 lines`, or the kind alone
    /// where no place in the file is the reason. The key path is not written:
    /// it names a setting of the file, and [`with_path`](Self::with_path)
    /// writes it.
    fn message(&self) -> Message<'static> {
        let fault = self.kind.message();
        match self.line().zip(self.column) {
            Some((line, column)) => {
                lunarlight_said::joined::at_line(line, column, &fault).into_owned()
            }
            None => fault,
        }
    }
}

lunarlight_said::says!(Error);

/// A key path as [`path::dotted`](crate::path::dotted) reads it back.
struct Dotted<'e>(&'e [String]);

impl fmt::Display for Dotted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, step) in self.0.iter().enumerate() {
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
        Ok(())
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

/// A refusal of `lunarlight-toml`, a file's or an edit's, with its place
/// and the key path of its setting as that crate names them: so an edit
/// of a [`Toml`](crate::Toml) ends in this crate's error with `?`.
impl From<lunarlight_toml::Error> for Error {
    fn from(error: lunarlight_toml::Error) -> Self {
        Self {
            kind: Kind::toml(error.reason()),
            place: error
                .at()
                .zip(error.line())
                .map(|(at, line)| Place::at(at, line)),
            column: error.column(),
            path: error.path().map(<[String]>::to_vec),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says;

    use super::*;

    /// Holds each of `kinds` to its name, its sentence and its message's id.
    fn named_and_said(kinds: &[(Kind, &str, &str)]) {
        for &(kind, name, says) in kinds {
            assert_eq!(kind.name(), name);
            assert_eq!(kind.to_string(), says);
            let crates = match kind {
                Kind::Yaml(_) => "yaml",
                Kind::Toml(_) => "toml",
                Kind::Json(_) => "json",
                _ => "config",
            };
            let said = Says::said(&kind);
            // What every reader of a file refuses is said by one sentence.
            let shared = said.id().starts_with("said.refused.");
            // An XML file's own reason is named with its format first.
            let id = name.strip_prefix("xml_").unwrap_or(name);
            let own = said.id().starts_with(crates) && said.id().ends_with(id);
            assert!(shared || own, "{name}: {said:?}");
        }
    }

    #[test]
    fn every_kind_has_its_name_and_says_what_it_means() {
        let kinds = [
            (
                Kind::TooLarge { most: 2 },
                "too_large",
                "the file is longer than 2 bytes",
            ),
            (
                Kind::TooManyLines { most: 2 },
                "too_many_lines",
                "the file has more than 2 lines",
            ),
            (
                Kind::TooLarge { most: 1 },
                "too_large",
                "the file is longer than 1 byte",
            ),
            (
                Kind::TooManyLines { most: 1 },
                "too_many_lines",
                "the file has more than 1 line",
            ),
            (
                Kind::TooDeep { most: 2 },
                "too_deep",
                "the file is nested more than 2 levels deep",
            ),
            (
                Kind::TooDeep { most: 1 },
                "too_deep",
                "the file is nested more than 1 level deep",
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
                Kind::NotScalar,
                "not_scalar",
                "the path names what is no single value",
            ),
            (
                Kind::Json(lunarlight_json::Kind::Trailing),
                "trailing",
                "something follows the value",
            ),
            (
                Kind::Xml(crate::xml::Reason::NoRoot),
                "xml_no_root",
                "the file has no element",
            ),
        ];
        named_and_said(&kinds);
    }

    #[test]
    fn a_kind_of_an_edit_or_a_format_has_its_name_and_says_what_it_means() {
        let kinds = [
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
            (
                Kind::Toml(lunarlight_toml::Kind::KeyExists),
                "key_exists",
                "the table has that key already",
            ),
            (
                Kind::Toml(lunarlight_toml::Kind::Refused(
                    lunarlight_toml::Reason::DuplicateKey,
                )),
                "duplicate_key",
                "a key is written twice",
            ),
        ];
        named_and_said(&kinds);
    }

    #[test]
    fn a_bound_of_any_format_is_this_crate_s_own_kind() {
        use lunarlight_json::Kind as Json;
        use lunarlight_toml::Kind as Toml;
        use lunarlight_yaml::Kind as Yaml;
        let limit = 7;
        let mapped = [
            (
                Kind::json(Json::TooLarge { most: limit }),
                Kind::TooLarge { most: limit },
            ),
            (
                Kind::json(Json::TooDeep { most: limit }),
                Kind::TooDeep { most: limit },
            ),
            (Kind::json(Json::Trailing), Kind::Json(Json::Trailing)),
            (
                Kind::yaml(Yaml::TooLarge { most: limit }),
                Kind::TooLarge { most: limit },
            ),
            (
                Kind::yaml(Yaml::TooDeep { most: limit }),
                Kind::TooDeep { most: limit },
            ),
            (
                Kind::yaml(Yaml::TooMany { most: limit }),
                Kind::Yaml(Yaml::TooMany { most: limit }),
            ),
            (Kind::yaml(Yaml::NoPath), Kind::Yaml(Yaml::NoPath)),
            (
                Kind::toml(Toml::TooLarge { most: limit }),
                Kind::TooLarge { most: limit },
            ),
            (
                Kind::toml(Toml::TooManyLines { most: limit }),
                Kind::TooManyLines { most: limit },
            ),
            (
                Kind::toml(Toml::TooDeep { most: limit }),
                Kind::TooDeep { most: limit },
            ),
            (Kind::toml(Toml::NoPath), Kind::Toml(Toml::NoPath)),
        ];
        for (made, kind) in mapped {
            assert_eq!(made, kind);
        }
        let bounds = [
            Kind::TooLarge { most: limit },
            Kind::TooManyLines { most: limit },
            Kind::TooDeep { most: limit },
            Kind::Yaml(Yaml::TooMany { most: limit }),
            Kind::Yaml(Yaml::TooLong { most: limit }),
        ];
        assert!(bounds.iter().all(|kind| kind.is_bound()));
        let faults = [
            Kind::Key,
            Kind::NoPath,
            Kind::Yaml(Yaml::Syntax),
            Kind::Json(Json::Trailing),
            Kind::Toml(Toml::NoPath),
            Kind::Php(crate::php::Reason::Refused),
            Kind::Xml(crate::xml::Reason::Malformed),
        ];
        assert!(faults.iter().all(|kind| !kind.is_bound()));
    }

    #[test]
    fn an_error_says_where_the_file_is_the_reason_and_nothing_where_it_is_not() {
        let placed = Error::new(Kind::TooManyLines { most: 1 }, "a\nb\n", 2);
        assert_eq!(
            (placed.at(), placed.line(), placed.column()),
            (Some(2), Some(2), Some(1))
        );
        assert_eq!(
            placed.to_string(),
            "line 2, column 1: the file has more than 1 line"
        );
        assert_eq!(placed.reason(), Kind::TooManyLines { most: 1 });
        assert_eq!(
            format!("{placed:?}"),
            "Error { kind: TooManyLines { most: 1 }, at: Some(2), line: Some(2), column: Some(1), steps: None }"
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
    fn a_refusal_of_the_toml_is_this_crate_s_with_its_place_and_its_path() {
        let text = "[server]\nport = \"é\" # é\nport = 2\n";
        let refused = lunarlight_toml::Toml::read(text, crate::Limits::new()).unwrap_err();
        let error = Error::from(refused.clone());
        assert_eq!(error.reason(), Kind::Toml(refused.reason()));
        assert_eq!(error.kind(), "duplicate_key");
        assert_eq!(
            (error.at(), error.line(), error.column()),
            (refused.at(), refused.line(), refused.column())
        );
        assert_eq!((error.at(), error.line()), (Some(26), Some(3)));
        assert_eq!(error.path(), refused.path());
        assert_eq!(error.to_string(), refused.to_string());
        assert_eq!(
            error.with_path().to_string(),
            refused.with_path().to_string()
        );
        assert_eq!(error.fix(), refused.fix());
        assert!(error.fix().is_some());
        // One with no place and no path has neither here.
        let unplaced = Error::toml("a = 1\n", None, "unknown field `b`");
        assert_eq!(
            (
                unplaced.at(),
                unplaced.line(),
                unplaced.column(),
                unplaced.path()
            ),
            (None, None, None, None)
        );
        assert_eq!(unplaced.kind(), "unknown_field");
        // A path that names nothing carries no fix.
        let mut file = lunarlight_toml::Toml::read("a = 1\n", crate::Limits::new()).unwrap();
        let missing = Error::from(file.remove(&["b"]).unwrap_err());
        assert_eq!(missing.reason(), Kind::Toml(lunarlight_toml::Kind::NoPath));
        assert_eq!((missing.kind(), missing.fix()), ("no_path", None));
        // A setting the program refuses is placed where it is written.
        let setting = Error::toml_setting(text, &["server", "port"]);
        assert_eq!(
            (setting.kind(), setting.line()),
            ("refused_setting", Some(2))
        );
        assert_eq!(setting.path().map(<[String]>::len), Some(2));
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
        let unplaced = Error::new(Kind::TooManyLines { most: 1 }, "a\nb\n", 2);
        assert_eq!(unplaced.with_path().to_string(), unplaced.to_string());
        assert_eq!(
            Error::asked(Kind::Key).with_path().to_string(),
            "the format cannot write the key or the section"
        );
        // The message and `Debug` still keep it unwritten.
        assert!(!asked.to_string().contains("setting"));
        assert!(!format!("{asked:?}").contains("a.b"));
        assert_eq!(
            Says::said(&placed.with_path()).json(),
            r#"{"id":"config.placed_setting","arguments":{"line":1,"column":3,"setting":null,"fault":{"id":"config.kind.unclosed","arguments":{}}}}"#
        );
        assert_eq!(
            Says::said(&placed).json(),
            r#"{"id":"said.joined.at_line","arguments":{"line":1,"column":3,"what":{"id":"config.kind.unclosed","arguments":{}}}}"#
        );
        assert_eq!(Says::said(&asked.with_path()).id(), "config.setting");
        assert_eq!(Says::said(&asked).id(), "config.kind.path");
    }
}
