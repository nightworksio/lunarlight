//! What the host says of itself: that it listens, that a job failed, that
//! it stops. Each line passes through a redactor before it is written,
//! as each line an application logs does, by the core's `host_line`.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_moth::{App, Hold, Level, Line, host_line};
use lunarlight_redact::Redactor;
use tokio::time::Instant;

/// How long a line that may come up many times a second is held back after
/// it was written: a minute.
const SELDOM: Duration = Duration::from_mins(1);

/// Where the host's lines are written.
pub(crate) type Sink = Arc<dyn Fn(&Line) + Send + Sync>;

/// Where the host's lines go, and what they pass through first.
#[derive(Clone)]
pub(crate) struct Notes {
    /// Where they are written.
    pub(crate) sink: Sink,
    /// What each passes through, where one could be built.
    pub(crate) redactor: Option<Redactor>,
}

impl Notes {
    /// Lines on the process's standard error, through a redactor of every
    /// rule that ships.
    pub(crate) fn new() -> Self {
        Self {
            sink: Arc::new(|line: &Line| line.write_to(io::stderr())),
            redactor: Redactor::builder().build().ok(),
        }
    }

    /// Writes `text` at `level`, through the redactor first; where there is
    /// none, a line that says so in its place.
    pub(crate) fn write(&self, level: Level, text: &str) {
        (self.sink)(&host_line(self.redactor.as_ref(), level, text));
    }

    /// Writes each panic of the process where these lines go, through the
    /// redactor of `app`, unless it keeps a hook of its own: what the
    /// standard library writes of one withholds nothing.
    pub(crate) fn panics<C: Send + Sync + 'static, K: Hold>(&self, app: &App<C, K>) {
        let sink = Arc::clone(&self.sink);
        app.note_panics(move |line| sink(line));
    }
}

/// A line that may come up many times a second, a client able to bring it
/// up at will, written once each [`SELDOM`] at most: a log it fills would
/// hide every other line.
#[derive(Default)]
pub(crate) struct Seldom(Mutex<Unsaid>);

/// What came up since the line was last written.
#[derive(Default)]
struct Unsaid {
    /// When it was written, where it was.
    last: Option<Instant>,
    /// How many times it came up since.
    count: u64,
}

impl Seldom {
    /// Counts one more time it came up, and answers how many a line written
    /// at this moment stands for, where one is due.
    pub(crate) fn due(&self) -> Option<u64> {
        let mut unsaid = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        unsaid.count = unsaid.count.saturating_add(1);
        if unsaid.last.is_some_and(|last| last.elapsed() < SELDOM) {
            return None;
        }
        unsaid.last = Some(Instant::now());
        Some(std::mem::take(&mut unsaid.count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::kept;

    #[test]
    fn a_line_passes_through_the_redactor_before_it_is_written() {
        let (notes, written) = kept(Redactor::builder().build().ok());
        notes.write(Level::Warning, "the job failed: password=hunter2");
        let written = written.lock().unwrap();
        assert_eq!(written.len(), 1, "one line is written");
        let line = &written[0];
        assert_eq!(line.level(), Level::Warning);
        assert!(line.text().starts_with("the job failed: password="));
        assert!(!line.text().contains("hunter2"));
        assert_eq!(line.to_string(), format!("warning {}", line.text()));
    }

    #[test]
    fn a_line_with_no_redactor_is_withheld_as_an_error() {
        let (notes, written) = kept(None);
        notes.write(Level::Info, "listening on 127.0.0.1:8080");
        let written = written.lock().unwrap();
        assert_eq!(
            *written,
            [host_line(None, Level::Info, "listening on 127.0.0.1:8080")]
        );
        let line = &written[0];
        assert_eq!(line.level(), Level::Error);
        assert!(!line.text().contains("127.0.0.1"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_that_comes_up_often_is_due_once_a_minute_and_counts_the_rest() {
        let seldom = Seldom::default();
        assert_eq!(seldom.due(), Some(1));
        assert_eq!(seldom.due(), None);
        tokio::time::advance(Duration::from_millis(59_999)).await;
        assert_eq!(seldom.due(), None);
        tokio::time::advance(Duration::from_millis(1)).await;
        assert_eq!(seldom.due(), Some(3));
        assert_eq!(seldom.due(), None);
    }

    #[test]
    fn the_host_writes_a_line_each_through_every_rule_that_ships() {
        let notes = Notes::new();
        assert!(notes.redactor.is_some());
        notes.write(Level::Debug, "a line of the host's own tests");
        let mut out = Vec::new();
        host_line(None, Level::Info, "written as it is").write_to(&mut out);
        host_line(None, Level::Info, "and again").write_to(&mut out);
        let withheld = host_line(None, Level::Info, "written as it is").to_string();
        let again = host_line(None, Level::Info, "and again").to_string();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{withheld}\n{again}\n")
        );
    }
}
