//! How a line is written: as text for a person, or as an object of JSON for
//! a machine.

use std::fmt::{self, Write as _};
use std::io::{Stderr, Write};
use std::sync::{Mutex, PoisonError};

use lunarlight_json::{quote_into, quoted};
use lunarlight_shown::is_invisible;
use lunarlight_trace::Value;

use crate::Log;
use crate::line::Line;

lunarlight_named::set! {
    /// How a line is written.
    ///
    /// Its name is what a setting writes it as, and [`LogForm::named`] reads
    /// that back.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[non_exhaustive]
    pub enum LogForm {
        /// For a person: its level, its id, its text, and each field its text
        /// does not say as `name=value`, with the trace and the span it belongs
        /// to last.
        ///
        /// A control character, and one that shows as nothing, such as a line
        /// separator or a bidi override, is written as its escape, so that no
        /// text begins a line of its own or hides a part of one.
        Text = "text",
        /// For a machine: one object of JSON on one line, as
        /// [JSON Lines](https://jsonlines.org) has it.
        ///
        /// Its members are `timestamp` in RFC 3339, where the program has a
        /// clock; `level`, the severity's text as OpenTelemetry writes it, such
        /// as `WARN`; `message`; `trace_id`, `span_id` and `trace_flags`, where
        /// the line belongs to a trace, named as OpenTelemetry's "Trace Context
        /// in non-OTLP Log Formats" names them; and `attributes`, an object of
        /// its fields, its id among them under the name it was given with, so
        /// that no field takes the place of a member of the line's own.
        Json = "json",
    }
}

impl Line {
    /// The line in `form`, with no line end.
    #[must_use]
    pub fn written(&self, form: LogForm) -> String {
        match form {
            LogForm::Text => self.to_string(),
            LogForm::Json => self.json(),
        }
    }

    /// The line as one object of JSON.
    fn json(&self) -> String {
        let mut out = String::from("{");
        if let Some(time) = self.time {
            let _ = write!(out, r#""timestamp":"{time}","#);
        }
        let _ = write!(
            out,
            r#""level":"{}","message":"#,
            self.level.severity().text()
        );
        quote_into(&mut out, &self.text);
        if let Some(trace) = &self.trace {
            let _ = write!(
                out,
                r#","trace_id":"{}","span_id":"{}","trace_flags":"{:02x}""#,
                trace.trace_id(),
                trace.span_id(),
                trace.flags()
            );
        }
        out.push_str(r#","attributes":{"#);
        for (place, (name, value)) in self.attributes().iter().enumerate() {
            if place > 0 {
                out.push(',');
            }
            quote_into(&mut out, name);
            out.push(':');
            out.push_str(&value.json());
        }
        out.push_str("}}");
        out
    }
}

/// As [`LogForm::Text`] writes it.
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.level.name())?;
        if let Some((_, id)) = &self.id {
            write!(f, " {}", Plain(id))?;
        }
        write!(f, " {}", Plain(&self.text))?;
        for field in self.fields.iter().filter(|field| !field.is_said()) {
            write!(f, " {}={}", field.name(), Plain(&bare(field.value())))?;
        }
        if let Some(trace) = &self.trace {
            let (trace_id, span_id) = (trace.trace_id(), trace.span_id());
            write!(f, " trace_id={trace_id} span_id={span_id}")?;
        }
        Ok(())
    }
}

/// `value` as it stands after a `=`: quoted as JSON quotes it where it is
/// empty or holds what would end it, a white space, a quote or a `=`.
fn bare(value: &Value) -> String {
    let text = value.text();
    let ends = |character: char| character.is_whitespace() || matches!(character, '"' | '=');
    if matches!(value, Value::Text(_)) && (text.is_empty() || text.contains(ends)) {
        return quoted(&text);
    }
    text
}

/// A text written so that no character of it acts: a control character and
/// one that shows as nothing are written as their escapes.
struct Plain<'t>(&'t str);

impl fmt::Display for Plain<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in self.0.chars() {
            if character.is_control() || is_invisible(character) {
                write!(f, "{}", character.escape_default())?;
            } else {
                f.write_char(character)?;
            }
        }
        Ok(())
    }
}

/// A sink that writes each line in a form to `out`, on a line of its own: a
/// process's standard error, a file.
///
/// It writes as it is told, and a line that cannot be written is lost, as
/// there is nowhere else to say so. So it is for an output that takes what
/// it is handed at once: a platform's own log, a file, a test's buffer. A
/// pipe whose reader is slow or gone holds up whoever writes to it, and a
/// program that serves many requests at once writes to one through a
/// queue, on a thread of its own.
///
/// ```
/// use lunarlight_log::{Level, Log as _, LogForm, LogLines, Scribe, Told};
/// use lunarlight_testkit::FakeScrub;
///
/// let scribe = Scribe::new(FakeScrub::shipped(), "shop");
/// let line = scribe.line(&Told::new(Level::Info, "started"));
/// let mut out = Vec::new();
/// LogLines::new(LogForm::Json, &mut out).write(&line);
/// assert_eq!(out, b"{\"level\":\"INFO\",\"message\":\"started\",\"attributes\":{}}\n");
/// LogLines::stderr(LogForm::Text).write(&line);
/// ```
pub struct LogLines<W> {
    form: LogForm,
    out: Mutex<W>,
}

impl LogLines<Stderr> {
    /// A sink that writes each line in `form` to the process's standard
    /// error.
    #[must_use]
    pub fn stderr(form: LogForm) -> Self {
        Self::new(form, std::io::stderr())
    }
}

impl<W: Write + Send> LogLines<W> {
    /// A sink that writes each line in `form` to `out`.
    #[must_use]
    pub const fn new(form: LogForm, out: W) -> Self {
        Self {
            form,
            out: Mutex::new(out),
        }
    }
}

impl<W: Write + Send> Log for LogLines<W> {
    fn write(&self, line: &Line) {
        // In one write, so that what else writes to the same output does not
        // come between a line and its end.
        let mut written = line.written(self.form);
        written.push('\n');
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        out.write_all(written.as_bytes()).ok();
    }
}

/// Its form.
impl<W> fmt::Debug for LogLines<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogLines")
            .field("form", &self.form)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
