//! What the host says of itself: that it listens, that a job failed, that
//! it stops. Each line passes through a redactor before it is written,
//! as each line an application logs does.

use std::fmt;
use std::io::{self, Write as _};
use std::sync::Arc;

use lunarlight_moth::Level;
use lunarlight_redact::Redactor;

/// What is written in place of a note where no redactor could be built: a
/// note that did not pass through one is not written at all.
const WITHHELD: &str = "a note was withheld, as no redactor could be built to write it through";

/// One thing the host says of itself, its text passed through the
/// redactor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    level: Level,
    text: String,
}

impl Note {
    /// How much it matters: a fault of the host's or of a job's is an
    /// error, what an operator may need to look into a warning, and what it
    /// did as it should, information.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// What it says.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Its level and its text, as an application's line is written.
impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.level, self.text)
    }
}

/// Where the host's notes are written.
pub(crate) type Sink = Arc<dyn Fn(&Note) + Send + Sync>;

/// Where the host's notes go, and what they pass through first.
#[derive(Clone)]
pub(crate) struct Notes {
    /// Where they are written.
    pub(crate) sink: Sink,
    /// What each passes through, where one could be built.
    pub(crate) redactor: Option<Redactor>,
}

impl Notes {
    /// Notes on the process's standard error, through a redactor of every
    /// rule that ships.
    pub(crate) fn new() -> Self {
        Self {
            sink: Arc::new(standard_error),
            redactor: Redactor::builder().build().ok(),
        }
    }

    /// Writes `text` at `level`, through the redactor first; where there is
    /// none, a note that says so in its place.
    pub(crate) fn write(&self, level: Level, text: &str) {
        let note = match &self.redactor {
            Some(redactor) => Note {
                level,
                text: redactor.text(text).into_owned(),
            },
            None => Note {
                level: Level::Error,
                text: WITHHELD.to_owned(),
            },
        };
        (self.sink)(&note);
    }
}

/// Writes `note` as a line of the process's standard error, which a
/// container's runtime collects. A line that cannot be written is lost, as
/// there is nowhere else to say so.
fn standard_error(note: &Note) {
    writeln!(io::stderr().lock(), "{note}").ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::kept;

    #[test]
    fn a_note_passes_through_the_redactor_before_it_is_written() {
        let (notes, written) = kept(Redactor::builder().build().ok());
        notes.write(Level::Warning, "the job failed: password=hunter2");
        let written = written.lock().unwrap();
        let [note] = written.as_slice() else {
            panic!("one note is written");
        };
        assert_eq!(note.level(), Level::Warning);
        assert!(note.text().starts_with("the job failed: password="));
        assert!(!note.text().contains("hunter2"));
        assert_eq!(note.to_string(), format!("warning {}", note.text()));
    }

    #[test]
    fn a_note_with_no_redactor_is_withheld_as_an_error() {
        let (notes, written) = kept(None);
        notes.write(Level::Info, "listening on 127.0.0.1:8080");
        let written = written.lock().unwrap();
        assert_eq!(
            *written,
            [Note {
                level: Level::Error,
                text: WITHHELD.to_owned(),
            }]
        );
    }

    #[test]
    fn the_host_writes_on_standard_error_through_every_rule_that_ships() {
        let notes = Notes::new();
        assert!(notes.redactor.is_some());
        notes.write(Level::Debug, "a note of the host's own tests");
        standard_error(&Note {
            level: Level::Info,
            text: "written as it is".to_owned(),
        });
    }
}
