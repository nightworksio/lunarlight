//! Every line a request logs, through `redact` before it is written: its
//! text, its typed fields, and the trace it belongs to.

use std::fmt;
use std::io::Write;
use std::sync::Arc;

use lunarlight_clock::{Clock, Timestamp};
use lunarlight_redact::Redactor;
use lunarlight_trace::{Severity, SpanContext, Value};

use crate::ids::RequestId;

mod field;
mod form;

use field::Kept;
pub use field::{LogField, MOST_LOG_FIELDS, MOST_LOG_TEXT, exception, field};
pub use form::{LogForm, LogLines};

/// What is written in place of a line where no redactor could be built:
/// a line that did not pass through one is not written at all.
const WITHHELD: &str = "a line was withheld, as no redactor could be built to write it through";

/// How much a line matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Level {
    /// What helps follow a request, and nothing more.
    Debug,
    /// What happened: each request and its answer.
    Info,
    /// What may need looking into.
    Warning,
    /// What failed: an answer of a fault of the application's.
    Error,
}

impl Level {
    /// The level's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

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

/// One line a request logged: its text, its id and each of its fields passed
/// through the application's redactor, and the trace it belongs to, as
/// OpenTelemetry's model of a log record has them.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    level: Level,
    time: Option<Timestamp>,
    id: Option<String>,
    trace: Option<SpanContext>,
    text: String,
    fields: Vec<LogField>,
}

impl Line {
    /// How much it matters.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// When it was written, where the application has a clock.
    #[must_use]
    pub const fn time(&self) -> Option<Timestamp> {
        self.time
    }

    /// The id of the request that logged it, where the request has one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The span it was written in, where a watch of the application's traces
    /// the request or the job.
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

    /// What it says beside its text, each name once, and last what was left
    /// out of it: `moth.log.refused`, the names no field may have,
    /// `moth.log.dropped`, how many fields were past [`MOST_LOG_FIELDS`],
    /// and `moth.log.cut`, what was longer than [`MOST_LOG_TEXT`].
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

    /// Each name and value a sink for a machine writes: its request's id as
    /// `moth.request.id`, where it has one, and its fields.
    #[must_use]
    pub fn attributes(&self) -> Vec<(&'static str, Value)> {
        let id = self.id.as_deref();
        let fields = self.fields.iter();
        id.map(|id| ("moth.request.id", Value::from(id)))
            .into_iter()
            .chain(fields.map(|field| (field.name(), field.value().clone())))
            .collect()
    }
}

/// Where an application's lines are written: a host's console, a file, a
/// collector.
///
/// A line reaches it after the redactor has read it, so a sink writes what
/// it is given.
///
/// A sink never waits: it is called while a request is answered, and a sink
/// that waited for a slow reader or a collector that is down would hold up
/// every request that logs. One that sends lines elsewhere keeps them in a
/// queue of a bounded length, loses the lines that come while the queue is
/// full, and says how many it lost.
pub trait Log: Send + Sync {
    /// Writes `line`.
    fn write(&self, line: &Line);
}

/// A function of a line is a sink, as a test's or a host's console is.
impl<F: Fn(&Line) + Send + Sync> Log for F {
    fn write(&self, line: &Line) {
        self(line);
    }
}

/// Where a request's lines go, and what they pass through first.
#[derive(Clone)]
pub(crate) struct Logs {
    /// Where they are written: each sink the application named, in order.
    sinks: Vec<Arc<dyn Log>>,
    /// What each passes through, where one could be built.
    redactor: Option<Redactor>,
    /// What each is timed by, where the application or its host gave a
    /// clock.
    clock: Option<Arc<dyn Clock + Send>>,
    /// Whether lines are written at all.
    on: bool,
}

impl Logs {
    /// Lines written nowhere, through a redactor of every rule that ships,
    /// at no time.
    pub(crate) fn new() -> Self {
        Self {
            sinks: Vec::new(),
            redactor: Redactor::builder().build().ok(),
            clock: None,
            on: true,
        }
    }

    /// The same, written to `sink` too.
    pub(crate) fn to(mut self, sink: Arc<dyn Log>) -> Self {
        self.sinks.push(sink);
        self
    }

    /// The same, each passed through `redactor`.
    pub(crate) fn through(self, redactor: Redactor) -> Self {
        Self {
            redactor: Some(redactor),
            ..self
        }
    }

    /// The same, each timed by `clock`.
    pub(crate) fn timed(self, clock: Arc<dyn Clock + Send>) -> Self {
        Self {
            clock: Some(clock),
            ..self
        }
    }

    /// The same, writing nothing.
    pub(crate) fn off(self) -> Self {
        Self { on: false, ..self }
    }

    /// The time, where there is a clock to read it from.
    pub(crate) fn now(&self) -> Option<Timestamp> {
        self.clock.as_ref().map(Clock::now)
    }

    /// Writes what `said` says to each sink, passed through the redactor
    /// first; where there is none, a line that says so in its place.
    fn write(&self, said: &Said<'_>) {
        if !self.on || self.sinks.is_empty() {
            return;
        }
        let line = redacted(self.redactor.as_ref(), self.now(), said);
        for sink in &self.sinks {
            sink.write(&line);
        }
    }

    /// A host's line of `text` at `level`, through the same redactor, for
    /// the host to write where it writes its own.
    pub(crate) fn host_line(&self, level: Level, text: &str) -> Line {
        redacted(self.redactor.as_ref(), self.now(), &Said::host(level, text))
    }
}

/// What a line says, before it passes through a redactor.
struct Said<'s> {
    level: Level,
    id: Option<&'s RequestId>,
    trace: Option<&'s SpanContext>,
    text: &'s str,
    /// Moth's own fields.
    own: &'s [LogField],
    /// The application's.
    fields: &'s [LogField],
}

impl<'s> Said<'s> {
    /// What a host says, `text` at `level`, of no request.
    const fn host(level: Level, text: &'s str) -> Self {
        Self {
            level,
            id: None,
            trace: None,
            text,
            own: &[],
            fields: &[],
        }
    }
}

/// The line `said` is written as at `time`, each part of it passed through
/// `redactor`; where there is none, a line at [`Level::Error`] that says a
/// line was withheld, in its place.
fn redacted(redactor: Option<&Redactor>, time: Option<Timestamp>, said: &Said<'_>) -> Line {
    let Some(redactor) = redactor else {
        return Line {
            level: Level::Error,
            time,
            id: None,
            trace: None,
            text: WITHHELD.to_owned(),
            fields: Vec::new(),
        };
    };
    let mut kept = Kept::default();
    for field in said.own {
        kept.keep_own(redactor, field);
    }
    for field in said.fields {
        kept.keep(redactor, field);
    }
    Line {
        level: said.level,
        time,
        id: said.id.map(|id| redactor.text(id.as_str()).into_owned()),
        trace: said.trace.cloned(),
        text: kept.text(redactor, said.text),
        fields: kept.fields(),
    }
}

/// A line of a host's own, `text` at `level`, passed through `redactor`;
/// where there is none, as none could be built, a line at [`Level::Error`]
/// that says a line was withheld, in its place.
///
/// A host says what it does and what kept a request or a job from the
/// application: that it listens, that the application did not start, that
/// a job panicked. Its words may quote what it connected to, so each of its
/// lines passes through a redactor as each of the application's does, and
/// is written alike, by [`Line`]'s `Display`. A host that holds the
/// application writes through its redactor with [`App::host_line`](crate::App::host_line);
/// one that has none yet, as the application could not be built, through
/// a redactor of the rules that ship.
///
/// ```
/// use lunarlight_moth::{Level, host_line};
/// use lunarlight_redact::Redactor;
///
/// let redactor = Redactor::builder().build()?;
/// let line = host_line(Some(&redactor), Level::Info, "listening on 127.0.0.1:8080");
/// assert_eq!(line.to_string(), "info listening on 127.0.0.1:8080");
/// assert_eq!(host_line(None, Level::Info, "password: hunter2").level(), Level::Error);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn host_line(redactor: Option<&Redactor>, level: Level, text: &str) -> Line {
    redacted(redactor, None, &Said::host(level, text))
}

/// What a handler logs through: each line it writes is the request's,
/// carries its id and the span it was written in, and passes through the
/// application's redactor before the application's sinks see it.
///
/// A line is its text, and what a machine reads of it is its fields, which
/// [`Logger::with`] adds:
///
/// ```
/// use lunarlight_moth::{Logger, field};
///
/// async fn order(logger: Logger) -> &'static str {
///     logger.info("an order was placed");
///     // Each line this one writes says which order.
///     let logger = logger.with([field("order.id", "o-17"), field("order.lines", 3)]);
///     logger.info("its payment was asked for");
///     logger.warning("its payment is late");
///     "placed"
/// }
/// # drop(order);
/// ```
#[derive(Clone)]
pub struct Logger {
    logs: Arc<Logs>,
    id: Option<RequestId>,
    trace: Option<SpanContext>,
    fields: Vec<LogField>,
}

impl Logger {
    /// The logger of the request `id`, or of a job, written in the span
    /// `trace` where it is traced, writing to `logs`.
    pub(crate) const fn new(
        logs: Arc<Logs>,
        id: Option<RequestId>,
        trace: Option<SpanContext>,
    ) -> Self {
        Self {
            logs,
            id,
            trace,
            fields: Vec::new(),
        }
    }

    /// The id of the request it logs for, where it has one.
    #[must_use]
    pub const fn id(&self) -> Option<&RequestId> {
        self.id.as_ref()
    }

    /// The same logger, each line of which says `fields` too, one of a name
    /// it has already in that one's place.
    ///
    /// Each value passes through the application's redactor, and so does
    /// its name: the value of a field named for a credential, such as
    /// `user.password`, is withheld whole.
    #[must_use]
    pub fn with(&self, fields: impl IntoIterator<Item = LogField>) -> Self {
        let mut with = self.clone();
        with.fields.extend(fields);
        with
    }

    /// Writes `text` at `level`.
    pub fn write(&self, level: Level, text: &str) {
        self.write_own(level, text, &[]);
    }

    /// Writes `text` at `level`, saying `own` beside the logger's fields:
    /// fields of Moth's own.
    pub(crate) fn write_own(&self, level: Level, text: &str, own: &[LogField]) {
        self.logs.write(&Said {
            level,
            id: self.id.as_ref(),
            trace: self.trace.as_ref(),
            text,
            own,
            fields: &self.fields,
        });
    }

    /// Writes `text` at [`Level::Debug`].
    pub fn debug(&self, text: &str) {
        self.write(Level::Debug, text);
    }

    /// Writes `text` at [`Level::Info`].
    pub fn info(&self, text: &str) {
        self.write(Level::Info, text);
    }

    /// Writes `text` at [`Level::Warning`].
    pub fn warning(&self, text: &str) {
        self.write(Level::Warning, text);
    }

    /// Writes `text` at [`Level::Error`].
    pub fn error(&self, text: &str) {
        self.write(Level::Error, text);
    }
}

/// The request's id alone.
impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A sink that keeps every line it is given, and the lines it keeps, for
/// the tests of what is logged.
#[cfg(test)]
pub(crate) fn kept() -> (Arc<std::sync::Mutex<Vec<Line>>>, Arc<dyn Log>) {
    let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
    let shared = Arc::clone(&lines);
    let sink: Arc<dyn Log> = Arc::new(move |line: &Line| shared.lock().unwrap().push(line.clone()));
    (lines, sink)
}

#[cfg(test)]
mod tests;
