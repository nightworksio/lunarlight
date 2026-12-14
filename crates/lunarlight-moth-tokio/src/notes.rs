//! What the host says of itself: that it listens, that a job failed, that
//! it stops. Each line passes through a redactor before it is written,
//! as each line an application logs does, by the core's `host_line`.

use std::io::{self, Write as _};
use std::sync::Arc;

use lunarlight_moth::{Level, Line, host_line};
use lunarlight_redact::Redactor;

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
            sink: Arc::new(standard_error),
            redactor: Redactor::builder().build().ok(),
        }
    }

    /// Writes `text` at `level`, through the redactor first; where there is
    /// none, a line that says so in its place.
    pub(crate) fn write(&self, level: Level, text: &str) {
        (self.sink)(&host_line(self.redactor.as_ref(), level, text));
    }
}

/// Writes `line` as a line of the process's standard error, which a
/// container's runtime collects. A line that cannot be written is lost, as
/// there is nowhere else to say so.
fn standard_error(line: &Line) {
    writeln!(io::stderr().lock(), "{line}").ok();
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
        let [line] = written.as_slice() else {
            panic!("one line is written");
        };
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
        let [line] = written.as_slice() else {
            panic!("one line is written");
        };
        assert_eq!(line.level(), Level::Error);
        assert!(!line.text().contains("127.0.0.1"));
    }

    #[test]
    fn the_host_writes_on_standard_error_through_every_rule_that_ships() {
        let notes = Notes::new();
        assert!(notes.redactor.is_some());
        notes.write(Level::Debug, "a line of the host's own tests");
        standard_error(&host_line(None, Level::Info, "written as it is"));
    }
}
