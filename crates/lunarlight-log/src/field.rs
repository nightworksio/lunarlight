//! What a line says beside its words: a value under a name, of the kinds
//! OpenTelemetry's attributes have, held to a bound and to a rule for its
//! name.

use std::borrow::Cow;
use std::error::Error;
use std::fmt;

use lunarlight_trace::{Attribute, Scrub, Value};

/// The most fields a line keeps. One past them is left out, and the line
/// says how many were in `<namespace>.log.dropped`.
pub const MOST_LOG_FIELDS: usize = 64;

/// The most bytes of a line's text, and of each of its fields: a longer one
/// is cut at a character's edge, a list to its first values that fit whole,
/// and the line names each in `<namespace>.log.cut`. It is as much as
/// `lunarlight-trace` keeps of a record's text unless it is told otherwise,
/// so that a line is cut once, and says so.
pub const MOST_LOG_TEXT: usize = 4096;

/// The most bytes of a field's name.
const MOST_NAME: usize = 128;

/// The namespace OpenTelemetry keeps for itself, which is no program's.
const OTEL: &str = "otel";

/// A value a line says beside its text, under a name: what [`field`] makes.
///
/// It shows its name and its value's kind, as the value may hold what no
/// redactor has seen yet.
#[derive(Clone, PartialEq)]
pub struct LogField {
    /// A name the program wrote, or one a line's notes are written under,
    /// which is made of the program's namespace.
    name: Cow<'static, str>,
    value: Value,
    /// Whether the line's text says it already, so that it is left out where
    /// the line is written for a person.
    said: bool,
}

/// The field `name` of `value`: a text, a whole number, a double, a bool, or
/// a list of one of these.
///
/// A name is written as OpenTelemetry's semantic conventions write an
/// attribute's: lower-case letters, digits, `_`, and a `.` between a
/// namespace and what is in it, the first a letter, the last no `_` or `.`,
/// and never two of those together, in at most 128 bytes. A convention's
/// own name is used for what it means, such as `enduser.id`. The namespace
/// `otel`, which OpenTelemetry keeps for itself, and the one a program
/// writes its own fields under, which its [`Scribe`](crate::Scribe) names,
/// are no other field's.
///
/// A name is part of the program and no request's to choose, so it is a
/// `&'static str`. A field whose name is not one is left out of each line,
/// which names it in `<namespace>.log.refused`.
///
/// ```
/// use lunarlight_log::field;
///
/// let fields = [
///     field("order.id", "o-17"),
///     field("order.lines", 3),
///     field("order.paid", true),
///     field("order.weight", 0.5),
///     field("order.tags", vec!["gift".to_owned(), "fragile".to_owned()]),
/// ];
/// assert_eq!(format!("{:?}", fields[0]), "order.id: Text");
/// ```
#[must_use]
pub fn field(name: &'static str, value: impl Into<Value>) -> LogField {
    LogField {
        name: Cow::Borrowed(name),
        value: value.into(),
        said: false,
    }
}

/// What went wrong as a field, `exception.message`, as OpenTelemetry's
/// conventions for exceptions name it: the words of `error`, and of each
/// error it came of, after a `: `.
///
/// Its type is left out, as Rust keeps no name of it past a reference. The
/// words pass through the redactor, as every field's do, and may still quote
/// whatever the error's own library puts in them.
#[must_use]
pub fn exception(error: &(dyn Error + 'static)) -> LogField {
    // An error that is its own source would be read forever, so no more are
    // read than any chain of causes holds.
    let words: Vec<String> = std::iter::successors(Some(error), |&error| error.source())
        .take(MOST_CAUSES)
        .map(ToString::to_string)
        .collect();
    field("exception.message", words.join(": "))
}

/// The most errors of a chain of causes [`exception`] reads.
const MOST_CAUSES: usize = 16;

impl LogField {
    /// The same, which the line's text says already: a line written for a
    /// person leaves it out, and one written for a machine keeps it.
    #[must_use]
    pub fn said(self) -> Self {
        Self { said: true, ..self }
    }

    /// What it is named.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it says.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// Whether the line's text says it already.
    #[must_use]
    pub const fn is_said(&self) -> bool {
        self.said
    }
}

/// Its name and its value's kind.
impl fmt::Debug for LogField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.name, self.value)
    }
}

/// The fields of one line as they are kept, and what became of the rest.
pub(crate) struct Kept {
    /// The namespace of the program the line is of: its own fields' and its
    /// notes', and no other field's.
    namespace: &'static str,
    fields: Vec<LogField>,
    dropped: i64,
    refused: Vec<String>,
    cut: Vec<String>,
}

impl Kept {
    /// No field yet, of a line of the program whose namespace is
    /// `namespace`.
    pub(crate) const fn new(namespace: &'static str) -> Self {
        Self {
            namespace,
            fields: Vec::new(),
            dropped: 0,
            refused: Vec::new(),
            cut: Vec::new(),
        }
    }

    /// Keeps `field` that the program was handed, unless its name is none
    /// that such a field may have or the line holds the most already.
    pub(crate) fn keep(&mut self, scrub: &(impl Scrub + ?Sized), field: &LogField) {
        if named(&field.name) && !self.reserved(&field.name) {
            self.keep_own(scrub, field);
        } else if !self.refused.iter().any(|name| *name == field.name) {
            self.refused.push(field.name.clone().into_owned());
        }
    }

    /// Keeps `field`, one of the program's own or one whose name a field it
    /// is handed may have, passed through `scrub` by its name and its value,
    /// and cut where it is longer than [`MOST_LOG_TEXT`]: in place of the
    /// one of its name, where the line has one.
    pub(crate) fn keep_own(&mut self, scrub: &(impl Scrub + ?Sized), field: &LogField) {
        let held = self.fields.iter().position(|kept| kept.name == field.name);
        if held.is_none() && self.fields.len() >= MOST_LOG_FIELDS {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        // Cut only once it is redacted: a credential cut short is one no
        // rule knows.
        let scrubbed = Attribute::scrubbed(scrub, field.name(), field.value.clone(), usize::MAX);
        let value = scrubbed.value().clone();
        self.cut.retain(|name| *name != field.name);
        if !value.fits(MOST_LOG_TEXT) {
            self.cut.push(field.name.clone().into_owned());
        }
        let kept = LogField {
            value: value.cut(MOST_LOG_TEXT),
            ..field.clone()
        };
        match held.and_then(|held| self.fields.get_mut(held)) {
            Some(held) => *held = kept,
            None => self.fields.push(kept),
        }
    }

    /// `text`, passed through `scrub`, and cut where it is longer than
    /// [`MOST_LOG_TEXT`], which the line's notes name it
    /// `<namespace>.log.message` for.
    pub(crate) fn text(&mut self, scrub: &(impl Scrub + ?Sized), text: &str) -> String {
        let mut text = scrub.text(text).into_owned();
        if text.len() > MOST_LOG_TEXT {
            self.cut.push(self.note("message").into_owned());
            text.truncate(text.floor_char_boundary(MOST_LOG_TEXT));
        }
        text
    }

    /// The fields, and after them the notes of what of the line is not
    /// there: `<namespace>.log.refused`, the names refused,
    /// `<namespace>.log.dropped`, how many were past the most, and
    /// `<namespace>.log.cut`, what was cut.
    pub(crate) fn fields(self) -> Vec<LogField> {
        let refused = self.note("refused");
        let dropped = self.note("dropped");
        let cut = self.note("cut");
        let Self {
            mut fields,
            dropped: past,
            refused: mut names,
            cut: cuts,
            ..
        } = self;
        if !names.is_empty() {
            names.truncate(MOST_LOG_FIELDS);
            fields.push(noted(refused, names));
        }
        if past > 0 {
            fields.push(noted(dropped, past));
        }
        if !cuts.is_empty() {
            fields.push(noted(cut, cuts));
        }
        fields
    }

    /// The name of the note `what`, under the program's namespace.
    fn note(&self, what: &str) -> Cow<'static, str> {
        Cow::Owned(format!("{}.log.{what}", self.namespace))
    }

    /// Whether `name` is in a namespace that is no field's the program is
    /// handed: OpenTelemetry's, or the program's own.
    fn reserved(&self, name: &str) -> bool {
        let namespace = name.split('.').next().unwrap_or(name);
        namespace == OTEL || namespace == self.namespace
    }
}

/// The note `name` of `value`.
fn noted(name: Cow<'static, str>, value: impl Into<Value>) -> LogField {
    LogField {
        name,
        value: value.into(),
        said: false,
    }
}

/// Whether `name` is written as an attribute's name is.
fn named(name: &str) -> bool {
    let bytes = name.as_bytes();
    let delimits = |byte: &u8| matches!(byte, b'.' | b'_');
    let taken = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || delimits(byte);
    bytes.len() <= MOST_NAME
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && !bytes.last().is_some_and(delimits)
        && bytes.iter().all(taken)
        && !bytes.windows(2).any(|pair| pair.iter().all(delimits))
}

#[cfg(test)]
mod tests;
