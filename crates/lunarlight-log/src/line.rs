//! A line of a program's log, made of what the program told it, each part
//! of which passed through a redactor before it was kept.

use std::fmt;
use std::io::Write;

use lunarlight_clock::Timestamp;
use lunarlight_trace::{Scrub, SpanContext, Value};

use crate::field::{Kept, LogField};
use crate::level::Level;

/// What a line that was withheld says in place of what it was told.
const WITHHELD: &str = "a line was withheld, as no redactor could be built to write it through";

/// One line of a program's log: its text, its id and each of its fields
/// passed through a redactor, and the trace it belongs to, as
/// OpenTelemetry's model of a log record has them.
///
/// A [`Scribe`] makes one, and so nothing a line holds has not passed
/// through a redactor.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub(crate) level: Level,
    pub(crate) time: Option<Timestamp>,
    /// The id of the work it was written of, under the name a machine reads
    /// it by.
    pub(crate) id: Option<(&'static str, String)>,
    pub(crate) trace: Option<SpanContext>,
    pub(crate) text: String,
    pub(crate) fields: Vec<LogField>,
}

impl Line {
    /// A line at [`Level::Error`] at `time` that says a line was withheld:
    /// what a program writes in place of one where it has no redactor to
    /// pass it through, as a line that did not pass through one is never
    /// written.
    #[must_use]
    pub fn withheld(time: Option<Timestamp>) -> Self {
        Self {
            level: Level::Error,
            time,
            id: None,
            trace: None,
            text: WITHHELD.to_owned(),
            fields: Vec::new(),
        }
    }

    /// How much it matters.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// When it was written, where the program has a clock.
    #[must_use]
    pub const fn time(&self) -> Option<Timestamp> {
        self.time
    }

    /// The id of the work it was written of, a request or a run, where that
    /// has one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_ref().map(|(_, id)| id.as_str())
    }

    /// The span it was written in, where the work is traced.
    #[must_use]
    pub const fn trace(&self) -> Option<&SpanContext> {
        self.trace.as_ref()
    }

    /// What it says.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Writes it to `out` as a line of its own: a process's standard error,
    /// say, which whatever runs it collects. One that cannot be written is
    /// lost, as there is nowhere else to say so.
    pub fn write_to(&self, mut out: impl Write) {
        writeln!(out, "{self}").ok();
    }

    /// What it says beside its text, each name once, and last its notes of
    /// what was left out of it, under the program's namespace:
    /// `<namespace>.log.refused`, the names no field it was handed may
    /// have, `<namespace>.log.dropped`, how many fields were past
    /// [`MOST_LOG_FIELDS`](crate::MOST_LOG_FIELDS), and
    /// `<namespace>.log.cut`, what was longer than
    /// [`MOST_LOG_TEXT`](crate::MOST_LOG_TEXT).
    #[must_use]
    pub fn fields(&self) -> &[LogField] {
        &self.fields
    }

    /// The value of its field `name`, where it has one.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Value> {
        let mut fields = self.fields.iter();
        fields
            .find(|field| field.name() == name)
            .map(LogField::value)
    }

    /// Each name and value a sink for a machine writes: its id under the
    /// name it was given with, where it has one, and its fields.
    #[must_use]
    pub fn attributes(&self) -> Vec<(&str, Value)> {
        let id = self.id.as_ref();
        let fields = self.fields.iter();
        id.map(|(name, id)| (*name, Value::from(id.as_str())))
            .into_iter()
            .chain(fields.map(|field| (field.name(), field.value().clone())))
            .collect()
    }
}

/// What a line is told, before it passes through a redactor: its level and
/// its text, and what a program says beside them.
///
/// It shows its level alone, as nothing in it has passed through a
/// redactor yet.
#[derive(Clone, Copy)]
pub struct Told<'t> {
    level: Level,
    text: &'t str,
    time: Option<Timestamp>,
    id: Option<(&'static str, &'t str)>,
    trace: Option<&'t SpanContext>,
    /// The program's own fields.
    own: &'t [LogField],
    /// The fields it was handed.
    fields: &'t [LogField],
}

impl<'t> Told<'t> {
    /// `text` at `level`, of no time, no id, no span and no field.
    #[must_use]
    pub const fn new(level: Level, text: &'t str) -> Self {
        Self {
            level,
            text,
            time: None,
            id: None,
            trace: None,
            own: &[],
            fields: &[],
        }
    }

    /// The same, written at `time`.
    #[must_use]
    pub const fn at(self, time: Timestamp) -> Self {
        Self {
            time: Some(time),
            ..self
        }
    }

    /// The same, of the work whose id is `id`, a request's or a run's,
    /// which a machine reads among its attributes as `name`.
    #[must_use]
    pub const fn of(self, name: &'static str, id: &'t str) -> Self {
        Self {
            id: Some((name, id)),
            ..self
        }
    }

    /// The same, written in the span `trace`.
    #[must_use]
    pub const fn traced(self, trace: &'t SpanContext) -> Self {
        Self {
            trace: Some(trace),
            ..self
        }
    }

    /// The same, saying `fields` of the program's own first, which may be
    /// named in its namespace.
    #[must_use]
    pub const fn own(self, fields: &'t [LogField]) -> Self {
        Self {
            own: fields,
            ..self
        }
    }

    /// The same, saying `fields` after the program's own: fields it was
    /// handed, none of which may be named in its namespace or in
    /// OpenTelemetry's.
    #[must_use]
    pub const fn with(self, fields: &'t [LogField]) -> Self {
        Self { fields, ..self }
    }
}

/// Its level alone.
impl fmt::Debug for Told<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Told")
            .field("level", &self.level)
            .finish_non_exhaustive()
    }
}

/// What makes a program's lines: the redactor each part of one passes
/// through, and the namespace the program writes its own fields and a
/// line's notes under.
///
/// A namespace is one name of a field's, such as `moth` or `shop`. No
/// field a program is handed may be named in it, and a line's notes of
/// what was left out of it are written under it, as
/// `<namespace>.log.cut`.
pub struct Scribe<S> {
    scrub: S,
    namespace: &'static str,
}

impl<S: Scrub> Scribe<S> {
    /// Lines passed through `scrub`, of the program whose namespace is
    /// `namespace`.
    #[must_use]
    pub const fn new(scrub: S, namespace: &'static str) -> Self {
        Self { scrub, namespace }
    }

    /// The line `told` is written as, each part of it passed through the
    /// redactor: its text and its id as texts, and each field as the member
    /// of an object, so that a name of a credential's takes its value
    /// whole. Only then is each held to its bound, as a credential cut
    /// short is one no rule knows.
    #[must_use]
    pub fn line(&self, told: &Told<'_>) -> Line {
        let mut kept = Kept::new(self.namespace);
        for field in told.own {
            kept.keep_own(&self.scrub, field);
        }
        for field in told.fields {
            kept.keep(&self.scrub, field);
        }
        let id = told
            .id
            .map(|(name, id)| (name, self.scrub.text(id).into_owned()));
        Line {
            level: told.level,
            time: told.time,
            id,
            trace: told.trace.cloned(),
            text: kept.text(&self.scrub, told.text),
            fields: kept.fields(),
        }
    }
}

/// Its namespace alone: its redactor may know the program's secrets.
impl<S> fmt::Debug for Scribe<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scribe")
            .field("namespace", &self.namespace)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
