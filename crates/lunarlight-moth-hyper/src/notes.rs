//! What the host says of itself: that it listens, that a job failed, that
//! it stops. Each line passes through a redactor before it is written,
//! as each line an application logs does, by the core's `host_line`.

use std::io;
use std::sync::{Arc, LazyLock};

use lunarlight_log::{Level, Line};
use lunarlight_moth::{App, Hold, host_line};
use lunarlight_redact::Redactor;
use tokio::time::Instant;

/// Where the host's lines are written.
pub type Sink = Arc<dyn Fn(&Line) + Send + Sync>;

/// The standard error, which every host of a process that names no other place
/// writes to.
static STANDARD: LazyLock<Sink> = LazyLock::new(|| Arc::new(standard));

/// Writes `line` to the standard error.
fn standard(line: &Line) {
    line.write_to(io::stderr());
}

/// Where the host's lines go, and what they pass through first.
#[derive(Clone)]
pub struct Notes {
    /// Where they are written.
    pub sink: Sink,
    /// What each passes through, where one could be built.
    pub redactor: Option<Redactor>,
}

impl Notes {
    /// Lines on the process's standard error, through a redactor of every
    /// rule that ships.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sink: Arc::clone(&STANDARD),
            redactor: Redactor::builder().build().ok(),
        }
    }

    /// Writes `text` at `level`, through the redactor first; where there is
    /// none, a line that says so in its place.
    pub fn write(&self, level: Level, text: &str) {
        (self.sink)(&host_line(self.redactor.as_ref(), level, text));
    }

    /// Writes each panic of the process where these lines go, through the
    /// redactor of `app` and of every other application that started, unless it
    /// keeps a hook of its own: what the standard library writes of one
    /// withholds nothing. It is written once where several go to the standard
    /// error.
    pub fn panics<C: Send + Sync + 'static, K: Hold>(&self, app: &App<C, K>) {
        if Arc::ptr_eq(&self.sink, &STANDARD) {
            app.note_panics(standard);
        } else {
            let sink = Arc::clone(&self.sink);
            app.note_panics(move |line| sink(line));
        }
    }
}

impl Default for Notes {
    fn default() -> Self {
        Self::new()
    }
}

/// A line that may come up many times a second, a client able to bring it
/// up at will, written once a minute at most, by tokio's clock: a log it fills
/// would hide every other line.
pub(crate) struct Seldom {
    line: lunarlight_native::clients::Seldom,
    /// The moment its time is counted from.
    began: Instant,
}

impl Default for Seldom {
    fn default() -> Self {
        Self {
            line: lunarlight_native::clients::Seldom::default(),
            began: Instant::now(),
        }
    }
}

impl Seldom {
    /// Counts one more time it came up, and answers how many a line written
    /// at this moment stands for, where one is due.
    pub(crate) fn due(&self) -> Option<u64> {
        self.line.due(self.began.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_testkit::Program;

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
        tokio::time::advance(Duration::from_mins(1)).await;
        assert_eq!(seldom.due(), Some(2));
    }

    #[test]
    fn an_application_that_keeps_its_own_hook_keeps_it_wherever_the_host_writes() {
        let heard = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&heard);
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panicked| {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            before(panicked);
        }));
        let app = App::new(()).keeping_panic_hook();
        Notes::new().panics(&app);
        let (elsewhere, written) = kept(None);
        elsewhere.panics(&app);
        assert!(std::panic::catch_unwind(|| panic!("a panic of this test's own")).is_err());
        assert!(heard.load(std::sync::atomic::Ordering::SeqCst) >= 1);
        assert!(written.lock().unwrap().is_empty());
    }

    /// What the next test writes to the standard error.
    const WRITTEN: &str = "a line of the host's own tests";

    /// The standard error is the process's own, so the next test is run again by
    /// itself, as a program whose standard error is read.
    #[test]
    fn a_line_of_the_host_s_is_on_the_standard_error_of_its_process() {
        let ran = Program::new(std::env::current_exe().unwrap())
            .arguments([
                "--exact",
                "notes::tests::the_host_writes_a_line_each_through_every_rule_that_ships",
                "--nocapture",
            ])
            .ran("")
            .unwrap();
        assert!(ran.status.success(), "{ran:?}");
        let said = String::from_utf8_lossy(&ran.stderr);
        assert!(said.contains(WRITTEN), "{said}");
    }

    #[test]
    fn the_host_writes_a_line_each_through_every_rule_that_ships() {
        let notes = Notes::new();
        assert!(notes.redactor.is_some());
        assert!(Notes::default().redactor.is_some(), "as a default does");
        notes.write(Level::Debug, WRITTEN);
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
