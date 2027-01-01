//! Path templates, such as `/channels/{id}/messages`: checked, matched
//! against a path with their parameters named, and filled with values that
//! are encoded and kept below a base.

use std::fmt;
use std::str::FromStr;

use lunarlight_encoding::percent::{self, Kept};

/// The most bytes of a template that are read. An endpoint's path is a few
/// dozen; a template this long is not naming one.
pub const MOST_BYTES: usize = 2048;

/// What parts the segments of a path.
const SLASH: char = '/';
/// What opens a parameter.
const OPEN: char = '{';
/// What closes one.
const CLOSE: char = '}';
/// What stands before the name of a parameter that takes the rest of a path.
const REST: char = '+';

/// A path template, such as `/channels/{id}/messages`.
///
/// It starts with `/`, and every character of it outside a parameter is one
/// a path segment may hold as it is (RFC 3986's `pchar` without `%`):
/// letters and digits, `-._~`, `!$&'()*+,;=`, `:` and `@`, and `/` between
/// segments. So it holds no whitespace, no query (`?`), no fragment (`#`),
/// no backslash and no control character, and no `%`: a URL reads `%2e` as
/// `.`, so `/%2e%2e/` climbs out of a base as `/../` would, and a value that
/// needs encoding is a parameter, never part of the template. No segment is
/// `.` or `..`, and none is empty but the last, so `//host` never reads as
/// another host: a template is joined to a base, and either would climb out
/// of the base's path.
///
/// Each parameter is written `{name}`, where the name is an ASCII letter or
/// `_` followed by ASCII letters, digits and `_`. Braces do not nest and
/// are always closed, a name is there once, and two parameters are parted
/// by text, since where one would end and the next begin cannot be told. A
/// parameter may be a whole segment or part of one, as `/v1/{name}:cancel`.
///
/// The last segment may be a parameter that takes the rest of a path, however
/// many segments it has: `/files/{+path}`, as RFC 6570 writes a value whose
/// `/`s stay as they are. It is the whole of its segment, and takes one
/// segment or more, none empty but the last, as no segment of a template is.
/// The template is kept as written: whether two templates are the same
/// endpoint is decided by comparing the text.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PathTemplate {
    written: String,
    /// Every segment after the leading `/`.
    segments: Vec<Segment>,
}

/// One segment of a template: text and parameters in turn, starting and
/// ending with text that may be empty, and with text between each two
/// parameters that is not.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Segment {
    texts: Vec<String>,
    names: Vec<String>,
    /// Whether it is one parameter, which takes the rest of a path.
    rest: bool,
}

/// Why a text is not a path template.
///
/// Each holds a number at most, never the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TemplateError {
    /// It is longer than [`MOST_BYTES`].
    TooLong,
    /// It does not start with `/`.
    Relative,
    /// It holds a character a path segment does not hold as it is, outside
    /// a parameter.
    Character,
    /// A segment of it is empty, and not the last.
    EmptySegment,
    /// A segment of it is `.` or `..`.
    DotSegment,
    /// A `{` is not closed with `}`.
    Unclosed,
    /// A `}` closes no parameter.
    Unopened,
    /// A `{` opens inside a parameter.
    Nested,
    /// A parameter's name is not an ASCII letter or `_` followed by ASCII
    /// letters, digits and `_`.
    Name,
    /// Two parameters have the same name.
    Repeated,
    /// Two parameters follow each other with no text between them.
    Adjacent,
    /// A parameter that takes the rest of a path is not the whole of the last
    /// segment.
    Rest,
}

impl TemplateError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Relative => "relative",
            Self::Character => "character",
            Self::EmptySegment => "empty_segment",
            Self::DotSegment => "dot_segment",
            Self::Unclosed => "unclosed",
            Self::Unopened => "unopened",
            Self::Nested => "nested",
            Self::Name => "name",
            Self::Repeated => "repeated",
            Self::Adjacent => "adjacent",
            Self::Rest => "rest",
        }
    }
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "the path template is longer than is read",
            Self::Relative => "a path template starts with `/`",
            Self::Character => {
                "a path template holds, outside its parameters, only what a path segment holds as it is: no whitespace, `?`, `#`, `%`, backslash or control character"
            }
            Self::EmptySegment => "a path template holds no empty segment but the last",
            Self::DotSegment => "a path template holds no `.` or `..` segment",
            Self::Unclosed => "a parameter is not closed with `}`",
            Self::Unopened => "a `}` closes no parameter",
            Self::Nested => "parameters do not nest",
            Self::Name => {
                "a parameter is named by an ASCII letter or `_`, then ASCII letters, digits and `_`"
            }
            Self::Repeated => "a parameter is named once",
            Self::Adjacent => "two parameters are parted by text",
            Self::Rest => "a parameter that takes the rest of a path is the whole last segment",
        })
    }
}

impl std::error::Error for TemplateError {}

/// Why a template could not be filled.
///
/// A parameter's name is the template's and is shown; a value never is, as
/// a path may carry a token.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FillError {
    /// The parameter `name` was given no value.
    Missing {
        /// The parameter.
        name: String,
    },
    /// A value was given for `name`, which the template has no parameter of.
    Unknown {
        /// The name the value was given under.
        name: String,
    },
    /// The parameter `name` was given two values.
    Repeated {
        /// The parameter.
        name: String,
    },
    /// The parameter `name` was given an empty value, which would address
    /// another resource: `/notes/` for `/notes/{id}`; or, where it takes the
    /// rest of a path, a value with an empty segment that is not the last.
    Empty {
        /// The parameter.
        name: String,
    },
    /// The value of `name` makes its segment `.` or `..`, which would climb
    /// out of the base.
    Dot {
        /// The parameter.
        name: String,
    },
    /// The base holds a query or a fragment, so a path joined to it would
    /// be part of them.
    Base,
}

impl FillError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "missing",
            Self::Unknown { .. } => "unknown",
            Self::Repeated { .. } => "repeated",
            Self::Empty { .. } => "empty",
            Self::Dot { .. } => "dot",
            Self::Base => "base",
        }
    }

    /// The parameter the error is of, by the template's name for it, or
    /// none for a base that holds a query or a fragment.
    #[must_use]
    pub fn parameter(&self) -> Option<&str> {
        match self {
            Self::Missing { name }
            | Self::Unknown { name }
            | Self::Repeated { name }
            | Self::Empty { name }
            | Self::Dot { name } => Some(name),
            Self::Base => None,
        }
    }
}

impl fmt::Display for FillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { name } => write!(f, "the parameter `{name}` has no value"),
            Self::Unknown { name } => write!(f, "the template has no parameter `{name}`"),
            Self::Repeated { name } => write!(f, "the parameter `{name}` has two values"),
            Self::Empty { name } => {
                write!(f, "the value of `{name}` is empty or has an empty segment")
            }
            Self::Dot { name } => write!(f, "the value of `{name}` makes a `.` or `..` segment"),
            Self::Base => f.write_str("the base holds a query or a fragment"),
        }
    }
}

impl std::error::Error for FillError {}

impl PathTemplate {
    /// The template `text`, checked.
    ///
    /// # Errors
    ///
    /// [`TemplateError`] when the text breaks the rule of [`PathTemplate`].
    pub fn new(text: &str) -> Result<Self, TemplateError> {
        if text.len() > MOST_BYTES {
            return Err(TemplateError::TooLong);
        }
        let Some(rest) = text.strip_prefix(SLASH) else {
            return Err(TemplateError::Relative);
        };
        let written: Vec<&str> = rest.split(SLASH).collect();
        let last = written.len().saturating_sub(1);
        let mut segments = Vec::with_capacity(written.len());
        let mut names: Vec<String> = Vec::new();
        for (at, segment) in written.iter().enumerate() {
            if segment.is_empty() && at != last {
                return Err(TemplateError::EmptySegment);
            }
            if *segment == "." || *segment == ".." {
                return Err(TemplateError::DotSegment);
            }
            let read = read_segment(segment)?;
            if read.rest && at != last {
                return Err(TemplateError::Rest);
            }
            if read.names.iter().any(|name| names.contains(name)) {
                return Err(TemplateError::Repeated);
            }
            names.extend(read.names.iter().cloned());
            segments.push(read);
        }
        Ok(Self {
            written: text.to_owned(),
            segments,
        })
    }

    /// The template, as it is written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// The names of the template's parameters, in the order they appear.
    pub fn parameters(&self) -> impl Iterator<Item = &str> {
        self.segments
            .iter()
            .flat_map(|segment| segment.names.iter().map(String::as_str))
    }

    /// The name of the parameter that takes the rest of a path, where the
    /// template ends in one: for a caller whose own paths know no such
    /// parameter, as those of `OpenAPI` do not.
    #[must_use]
    pub fn rest(&self) -> Option<&str> {
        let last = self.segments.last().filter(|segment| segment.rest)?;
        last.names.first().map(String::as_str)
    }

    /// The value of each parameter, by its name in the order they appear,
    /// where `path` is one of the template's; `None` where it is not.
    ///
    /// The path is the path alone, as a request writes it: a path with a
    /// `?` or a `#` is none of the template's. It has as many segments as
    /// the template, each text of the template is in it as written, and
    /// each parameter takes one character or more and no `/`, but for one
    /// that takes the rest of the path, with its `/`s. Where a
    /// segment could be read more than one way, `{a}-{b}` of `x-y-z`, each
    /// parameter takes as little as the rest of the segment lets it: `a` is
    /// `x` and `b` is `y-z`. A value is as the path writes it, encoded. A
    /// path with a `.` or `..` segment, encoded or not, is none of the
    /// template's, as the template has none. A caller that wants a value
    /// as text decodes it with [`decode_text`](crate::percent::decode_text),
    /// which refuses one that does not decode to one text.
    ///
    /// It takes time in proportion to the path's length.
    #[must_use]
    pub fn matches<'p>(&self, path: &'p str) -> Option<Vec<(&str, &'p str)>> {
        if path.contains(['?', '#']) {
            return None;
        }
        let rest = path.strip_prefix(SLASH)?;
        if rest.split(SLASH).any(is_dot) {
            return None;
        }
        // What is left after the segments before it is one part, for a
        // parameter that takes the rest, and for no other.
        let most = self.rest().map_or(usize::MAX, |_| self.segments.len());
        let parts: Vec<&str> = rest.splitn(most, SLASH).collect();
        if parts.len() != self.segments.len() {
            return None;
        }
        let mut values = Vec::new();
        for (segment, part) in self.segments.iter().zip(parts) {
            segment.read(part, &mut values)?;
        }
        Some(values)
    }

    /// The path the template names with `values` in its parameters, each
    /// value a pair of a parameter's name and its value.
    ///
    /// Each value is encoded as [`encode_segment`] does, so it can be no
    /// more than text within its segment: a `/`, a `?` or a `%` in it is
    /// written escaped. That of a parameter that takes the rest of a path is
    /// segments with a `/` between them, each encoded so.
    ///
    /// # Errors
    ///
    /// [`FillError`] where a parameter has no value or two, a value is given
    /// for a parameter the template does not have, a value is empty, or has
    /// an empty segment that is not its last where it has several, or a
    /// value makes its segment `.` or `..`.
    pub fn fill<I, K, V>(&self, values: I) -> Result<String, FillError>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let given: Vec<(K, V)> = values.into_iter().collect();
        for (at, (name, _)) in given.iter().enumerate() {
            let name = name.as_ref();
            if !self.parameters().any(|parameter| parameter == name) {
                return Err(FillError::Unknown {
                    name: name.to_owned(),
                });
            }
            let earlier = given.get(..at).unwrap_or_default();
            if earlier.iter().any(|(other, _)| other.as_ref() == name) {
                return Err(FillError::Repeated {
                    name: name.to_owned(),
                });
            }
        }
        let value = |name: &str| -> Result<&str, FillError> {
            let found = given.iter().find(|(given, _)| given.as_ref() == name);
            let Some((_, value)) = found else {
                return Err(FillError::Missing {
                    name: name.to_owned(),
                });
            };
            if value.as_ref().is_empty() {
                return Err(FillError::Empty {
                    name: name.to_owned(),
                });
            }
            Ok(value.as_ref())
        };
        let mut path = String::new();
        for segment in &self.segments {
            path.push(SLASH);
            if let (true, Some(name)) = (segment.rest, segment.names.first()) {
                path.push_str(&rest_written(name, value(name)?)?);
                continue;
            }
            let mut filled = String::new();
            for (at, text) in segment.texts.iter().enumerate() {
                filled.push_str(text);
                if let Some(name) = segment.names.get(at) {
                    filled.push_str(&encode_segment(value(name)?));
                }
            }
            if let (true, Some(name)) = (is_dot(&filled), segment.names.first()) {
                return Err(FillError::Dot { name: name.clone() });
            }
            path.push_str(&filled);
        }
        Ok(path)
    }

    /// The URL of the template filled with `values`, below `base`: the
    /// base's path and then the template's, `https://api.example/v1` and
    /// `/notes/{id}` making `https://api.example/v1/notes/1`.
    ///
    /// The template's path is joined to the base as text, never resolved
    /// against it, and the template holds no `.`, `..` or empty segment
    /// and its values are encoded, so the URL is always below the base: its
    /// scheme, its host, its port and its path. One `/` that ends the base
    /// is taken off, as the template starts with its own.
    ///
    /// # Errors
    ///
    /// [`FillError::Base`] where the base holds a `?` or a `#`, and as
    /// [`fill`](Self::fill) says.
    pub fn under<I, K, V>(&self, base: &str, values: I) -> Result<String, FillError>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        if base.contains(['?', '#']) {
            return Err(FillError::Base);
        }
        let base = base.strip_suffix(SLASH).unwrap_or(base);
        Ok(format!("{base}{}", self.fill(values)?))
    }
}

impl Segment {
    /// Reads `part`, a segment of a path, into `values`; `None` where it is
    /// not this segment.
    ///
    /// Each parameter but the last takes the shortest run up to where the
    /// text after it is first found: where some reading matches, this one
    /// does too, as a parameter that ends earlier leaves the rest more room.
    fn read<'t, 'p>(&'t self, part: &'p str, values: &mut Vec<(&'t str, &'p str)>) -> Option<()> {
        if self.rest && !is_rest(part) {
            return None;
        }
        let first = self.texts.first().map_or("", String::as_str);
        let rest = part.strip_prefix(first)?;
        if self.names.is_empty() {
            return rest.is_empty().then_some(());
        }
        let last = self.texts.last().map_or("", String::as_str);
        let mut rest = rest.strip_suffix(last)?;
        let followers = self.texts.iter().skip(1);
        for (at, (name, after)) in self.names.iter().zip(followers).enumerate() {
            let one = rest.chars().next()?.len_utf8();
            let is_last = at.saturating_add(1) == self.names.len();
            let length = if is_last {
                rest.len()
            } else {
                let found = rest.get(one..)?.find(after.as_str())?;
                one.saturating_add(found)
            };
            values.push((name.as_str(), rest.get(..length)?));
            let taken = if is_last {
                length
            } else {
                length.saturating_add(after.len())
            };
            rest = rest.get(taken..)?;
        }
        Some(())
    }
}

/// The texts and parameters of a segment of a template.
fn read_segment(segment: &str) -> Result<Segment, TemplateError> {
    let mut texts = vec![String::new()];
    let mut names: Vec<String> = Vec::new();
    let mut parameter: Option<String> = None;
    let mut rest = false;
    for character in segment.chars() {
        match (&mut parameter, character) {
            (None, OPEN) => {
                let parted = texts.last().is_some_and(|text| !text.is_empty());
                if !names.is_empty() && !parted {
                    return Err(TemplateError::Adjacent);
                }
                parameter = Some(String::new());
            }
            (None, CLOSE) => return Err(TemplateError::Unopened),
            (None, other) if is_held(other) => {
                if let Some(text) = texts.last_mut() {
                    text.push(other);
                }
            }
            (None, _) => return Err(TemplateError::Character),
            (Some(_), OPEN) => return Err(TemplateError::Nested),
            (Some(name), CLOSE) => {
                if let Some(bare) = name.strip_prefix(REST) {
                    *name = bare.to_owned();
                    rest = true;
                }
                if !is_parameter_name(name) {
                    return Err(TemplateError::Name);
                }
                if names.contains(name) {
                    return Err(TemplateError::Repeated);
                }
                names.push(std::mem::take(name));
                texts.push(String::new());
                parameter = None;
            }
            (Some(name), other) => name.push(other),
        }
    }
    if parameter.is_some() {
        return Err(TemplateError::Unclosed);
    }
    // Written `{+name}`, a segment that is one parameter and no text.
    // Two parameters have text between them.
    if rest && texts.iter().any(|text| !text.is_empty()) {
        return Err(TemplateError::Rest);
    }
    Ok(Segment { texts, names, rest })
}

/// Whether `part` is what a parameter that takes the rest of a path takes:
/// a segment or more, none empty but the last. That it is not empty itself is
/// asked as it is of every parameter.
fn is_rest(part: &str) -> bool {
    !part.starts_with(SLASH) && !part.contains("//")
}

/// `value`, of the parameter `name`, which takes the rest of a path, with
/// each of its segments encoded.
fn rest_written(name: &str, value: &str) -> Result<String, FillError> {
    if !is_rest(value) {
        return Err(FillError::Empty {
            name: name.to_owned(),
        });
    }
    let segments: Vec<String> = value.split(SLASH).map(encode_segment).collect();
    if segments.iter().any(|segment| is_dot(segment)) {
        return Err(FillError::Dot {
            name: name.to_owned(),
        });
    }
    Ok(segments.join("/"))
}

/// Whether a path segment holds `character` as it is: RFC 3986's `pchar`,
/// without the `%` that starts an escape.
const fn is_held(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(
            character,
            '-' | '.'
                | '_'
                | '~'
                | '!'
                | '$'
                | '&'
                | '\''
                | '('
                | ')'
                | '*'
                | '+'
                | ','
                | ';'
                | '='
                | ':'
                | '@'
        )
}

fn is_parameter_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// Whether `segment` is `.` or `..`, as a URL reads it: a `.` may be
/// written `%2e`, in either case.
fn is_dot(segment: &str) -> bool {
    [".", "%2e", "..", ".%2e", "%2e.", "%2e%2e"]
        .iter()
        .any(|dot| segment.eq_ignore_ascii_case(dot))
}

/// `value` written so that a path segment holds it as text: every byte of
/// its UTF-8 but an ASCII letter, a digit and `-._~` is escaped as `%` and
/// two upper-case hex digits.
///
/// Those four are RFC 3986's unreserved characters, which mean the same
/// escaped or not, so a value is never read as anything but itself: a `/`
/// is no separator, a `%` no escape, a `;` or a `=` no parameter a server
/// splits on. A value of `.` or `..` stays as it is, and is for the caller
/// to refuse where it is a whole segment, as [`PathTemplate::fill`] does,
/// and as [`is_segment_value`] tells.
#[must_use]
pub fn encode_segment(value: &str) -> String {
    percent::encode(value.as_bytes(), Kept::UNRESERVED)
}

/// Whether `value` can be a whole segment of a path, written by
/// [`encode_segment`]: it is not empty, `.` or `..`, which a URL reads as
/// no segment or as climbing out of one, however it is encoded.
#[must_use]
pub fn is_segment_value(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
}

/// Shows the template as it is written: it names parameters, and holds
/// none of their values.
impl fmt::Debug for PathTemplate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PathTemplate").field(&self.written).finish()
    }
}

impl fmt::Display for PathTemplate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

impl FromStr for PathTemplate {
    type Err = TemplateError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

#[cfg(test)]
mod tests;
