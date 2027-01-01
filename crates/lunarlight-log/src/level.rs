//! How much a line matters, and a sink of the lines that matter enough.

use std::fmt;

use lunarlight_trace::Severity;

use crate::Log;
use crate::line::Line;

lunarlight_named::set! {
    /// How much a line matters, from the least to the most.
    ///
    /// Its name, in lower case, is what a setting writes it as, and
    /// [`Level::named`] reads that back.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[non_exhaustive]
    pub enum Level {
        /// What helps follow a piece of work, and nothing more.
        Debug = "debug",
        /// What happened: each request and its answer, each run and its end.
        Info = "info",
        /// What may need looking into.
        Warning = "warning",
        /// What failed.
        Error = "error",
    }
}

impl Level {
    /// The severity OpenTelemetry has for it, which a collector and a line
    /// of JSON are told.
    #[must_use]
    pub const fn severity(self) -> Severity {
        match self {
            Self::Debug => Severity::Debug,
            Self::Info => Severity::Info,
            Self::Warning => Severity::Warn,
            Self::Error => Severity::Error,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A sink that hands on the lines of a level and of every level above it,
/// and drops the rest: a console that shows no debug line, say, beside a
/// collector that takes each.
///
/// ```
/// use lunarlight_log::{AtLeast, Level, Log as _, LogForm, LogLines, Scribe, Told};
/// use lunarlight_testkit::FakeScrub;
///
/// let scribe = Scribe::new(FakeScrub::shipped(), "shop");
/// // As a program reads them from its settings, `warning` and `text`.
/// let level = Level::named("warning").unwrap_or(Level::Info);
/// let form = LogForm::named("text").unwrap_or(LogForm::Json);
/// let mut out = Vec::new();
/// let sink = AtLeast::new(level, LogLines::new(form, &mut out));
/// sink.write(&scribe.line(&Told::new(Level::Info, "started")));
/// sink.write(&scribe.line(&Told::new(Level::Error, "stopped")));
/// drop(sink);
/// assert_eq!(out, b"error stopped\n");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtLeast<L> {
    level: Level,
    sink: L,
}

impl<L: Log> AtLeast<L> {
    /// A sink that hands `sink` each line of `level` or above.
    #[must_use]
    pub const fn new(level: Level, sink: L) -> Self {
        Self { level, sink }
    }
}

impl<L: Log> Log for AtLeast<L> {
    fn write(&self, line: &Line) {
        if line.level() >= self.level {
            self.sink.write(line);
        }
    }
}

#[cfg(test)]
mod tests;
