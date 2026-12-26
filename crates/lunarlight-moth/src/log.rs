//! Every line a request logs, through `redact` before it is written.

use std::fmt;
use std::io::Write;
use std::sync::Arc;

use lunarlight_redact::Redactor;

use crate::ids::RequestId;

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
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One line a request logged, its text and its id each passed through the
/// application's redactor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    level: Level,
    id: Option<String>,
    text: String,
}

impl Line {
    /// How much it matters.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// The id of the request that logged it, where the request has one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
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
}

/// Its level, its request's id where it has one, and its text.
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.id {
            Some(id) => write!(f, "{} {id} {}", self.level, self.text),
            None => write!(f, "{} {}", self.level, self.text),
        }
    }
}

/// Where an application's lines are written: a host's console, a file, a
/// collector.
///
/// A line reaches it after the redactor has read it, so a sink writes what
/// it is given. Writing does not wait: a sink that sends lines elsewhere
/// keeps them until it does.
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
    /// Where they are written, where the application or its host named a
    /// sink.
    sink: Option<Arc<dyn Log>>,
    /// What each passes through, where one could be built.
    redactor: Option<Redactor>,
    /// Whether lines are written at all.
    on: bool,
}

impl Logs {
    /// Lines written nowhere, through a redactor of every rule that ships.
    pub(crate) fn new() -> Self {
        Self {
            sink: None,
            redactor: Redactor::builder().build().ok(),
            on: true,
        }
    }

    /// The same, written to `sink`.
    pub(crate) fn to(self, sink: Arc<dyn Log>) -> Self {
        Self {
            sink: Some(sink),
            ..self
        }
    }

    /// The same, each passed through `redactor`.
    pub(crate) fn through(self, redactor: Redactor) -> Self {
        Self {
            redactor: Some(redactor),
            ..self
        }
    }

    /// The same, writing nothing.
    pub(crate) fn off(self) -> Self {
        Self { on: false, ..self }
    }

    /// Writes `text` at `level` for the request `id`, each passed through
    /// the redactor first; where there is none, a line that says so in its
    /// place.
    pub(crate) fn write(&self, level: Level, id: Option<&RequestId>, text: &str) {
        let Some(sink) = self.sink.as_ref().filter(|_| self.on) else {
            return;
        };
        sink.write(&redacted(self.redactor.as_ref(), level, id, text));
    }

    /// A host's line of `text` at `level`, through the same redactor, for
    /// the host to write where it writes its own.
    pub(crate) fn host_line(&self, level: Level, text: &str) -> Line {
        redacted(self.redactor.as_ref(), level, None, text)
    }
}

/// The line `text` is written as at `level` for the request `id`, each
/// passed through `redactor`; where there is none, a line at
/// [`Level::Error`] that says a line was withheld, in its place.
fn redacted(redactor: Option<&Redactor>, level: Level, id: Option<&RequestId>, text: &str) -> Line {
    match redactor {
        Some(redactor) => Line {
            level,
            id: id.map(|id| redactor.text(id.as_str()).into_owned()),
            text: redactor.text(text).into_owned(),
        },
        None => Line {
            level: Level::Error,
            id: None,
            text: WITHHELD.to_owned(),
        },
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
    redacted(redactor, level, None, text)
}

/// What a handler logs through: each line it writes is the request's,
/// carries its id, and passes through the application's redactor before
/// the application's sink sees it.
#[derive(Clone)]
pub struct Logger {
    logs: Arc<Logs>,
    id: Option<RequestId>,
}

impl Logger {
    /// The logger of the request `id`, writing to `logs`.
    pub(crate) const fn new(logs: Arc<Logs>, id: Option<RequestId>) -> Self {
        Self { logs, id }
    }

    /// The id of the request it logs for, where it has one.
    #[must_use]
    pub const fn id(&self) -> Option<&RequestId> {
        self.id.as_ref()
    }

    /// Where it writes, for what writes a line under the request's id of
    /// its own accord, as a rate limit that could not count it does.
    #[cfg(feature = "limit")]
    pub(crate) fn logs(&self) -> &Logs {
        &self.logs
    }

    /// Writes `text` at `level`.
    pub fn write(&self, level: Level, text: &str) {
        self.logs.write(level, self.id.as_ref(), text);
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
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    /// The id `id`.
    fn id(id: &str) -> RequestId {
        RequestId(id.to_owned())
    }

    #[test]
    fn a_line_passes_through_the_redactor_with_its_request_s_id() {
        let (lines, sink) = kept();
        let logs = Arc::new(Logs::new().to(sink));
        let logger = Logger::new(Arc::clone(&logs), Some(id("r-1")));
        logger.info("signed in with password: Abc123Def456");
        logger.debug("one");
        logger.warning("two");
        logger.error("three");
        let lines = lines.lock().unwrap();
        let first = lines.first().unwrap();
        assert_eq!(first.level(), Level::Info);
        assert_eq!(first.id(), Some("r-1"));
        assert!(first.text().starts_with("signed in with password"));
        assert!(!first.text().contains("Abc123Def456"));
        let levels: Vec<Level> = lines.iter().map(Line::level).collect();
        assert_eq!(
            levels,
            [Level::Info, Level::Debug, Level::Warning, Level::Error]
        );
        assert_eq!(lines.get(1).unwrap().to_string(), "debug r-1 one");
        let mut out = Vec::new();
        lines
            .iter()
            .skip(1)
            .for_each(|line| line.write_to(&mut out));
        assert_eq!(out, b"debug r-1 one\nwarning r-1 two\nerror r-1 three\n");
    }

    #[test]
    fn an_application_s_own_redactor_takes_the_secrets_it_knows() {
        let (lines, sink) = kept();
        let redactor = Redactor::builder()
            .known(vec![Secret::new("hunter2".to_owned())])
            .build()
            .unwrap();
        let logs = Logs::new().to(sink).through(redactor);
        logs.write(Level::Info, None, "the word is hunter2");
        let lines = lines.lock().unwrap();
        let line = lines.first().unwrap();
        assert_eq!(line.text(), "the word is [REDACTED]");
        assert_eq!(line.id(), None);
        assert_eq!(line.to_string(), "info the word is [REDACTED]");
    }

    #[test]
    fn nothing_is_written_with_no_sink_or_with_logs_off() {
        let (lines, sink) = kept();
        Logs::new().write(Level::Error, None, "nowhere");
        Logs::new().to(sink).off().write(Level::Error, None, "off");
        assert!(lines.lock().unwrap().is_empty());
    }

    #[test]
    fn a_line_with_no_redactor_to_pass_through_is_withheld() {
        let (lines, sink) = kept();
        let logs = Logs {
            sink: Some(sink),
            redactor: None,
            on: true,
        };
        logs.write(Level::Info, Some(&id("r-2")), "a secret");
        let lines = lines.lock().unwrap();
        let line = lines.first().unwrap();
        assert_eq!(line.text(), WITHHELD);
        assert_eq!(line.level(), Level::Error);
        assert_eq!(line.id(), None);
    }

    #[test]
    fn a_host_s_line_passes_through_the_redactor_with_no_request_s_id() {
        let redactor = Redactor::builder()
            .known(vec![Secret::new("hunter2".to_owned())])
            .build()
            .unwrap();
        let line = host_line(Some(&redactor), Level::Warning, "the poll failed: hunter2");
        assert_eq!(line.level(), Level::Warning);
        assert_eq!(line.id(), None);
        assert_eq!(line.to_string(), "warning the poll failed: [REDACTED]");
        let withheld = host_line(None, Level::Info, "the poll failed: hunter2");
        assert_eq!(withheld.level(), Level::Error);
        assert_eq!(withheld.text(), WITHHELD);
        let logs = Logs::new().through(redactor);
        assert_eq!(logs.host_line(Level::Info, "hunter2").text(), "[REDACTED]");
    }

    #[test]
    fn each_level_is_named_in_lower_case_and_a_logger_shows_its_id_alone() {
        let names: Vec<&str> = [Level::Debug, Level::Info, Level::Warning, Level::Error]
            .into_iter()
            .map(Level::name)
            .collect();
        assert_eq!(names, ["debug", "info", "warning", "error"]);
        let logger = Logger::new(Arc::new(Logs::new()), Some(id("r-3")));
        assert_eq!(
            format!("{logger:?}"),
            r#"Logger { id: Some(RequestId("r-3")), .. }"#
        );
    }
}
