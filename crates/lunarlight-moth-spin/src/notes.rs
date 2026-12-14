//! What the host says of itself: that the configuration could not be read,
//! that a job ran or failed, that a request could not be answered. Each
//! line passes through a redactor before it is written, as each line an
//! application logs does, since a fault's own words may quote whatever it
//! connects to.

use std::io::{self, Write as _};

use lunarlight_moth::Level;
use lunarlight_redact::Redactor;

/// What is written in place of a note where no redactor could be built: a
/// note that did not pass through one is not written at all.
const WITHHELD: &str = "a note was withheld, as no redactor could be built to write it through";

/// The line `text` is written as at `level`, through `redactor`; where
/// there is none, a line that says so in its place.
pub(crate) fn line(redactor: Option<&Redactor>, level: Level, text: &str) -> String {
    match redactor {
        Some(redactor) => format!("{level} {}", redactor.text(text)),
        None => format!("{} {WITHHELD}", Level::Error),
    }
}

/// Writes each of `notes`, a level and a text, as a line of the
/// component's standard error, which Spin keeps in its log. The redactor
/// is built only where there is something to write, as building it
/// compiles its rules. A line that cannot be written is lost, as there is
/// nowhere else to say so.
pub(crate) fn write(notes: &[(Level, String)]) {
    if notes.is_empty() {
        return;
    }
    let redactor = Redactor::builder().build().ok();
    let mut written = io::stderr().lock();
    for (level, text) in notes {
        writeln!(written, "{}", line(redactor.as_ref(), *level, text)).ok();
    }
}

/// Writes `line`, one the application logged, as a line of the
/// component's standard error. It passed through the application's
/// redactor on its way.
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub(crate) fn standard_error(line: &lunarlight_moth::Line) {
    writeln!(io::stderr().lock(), "{line}").ok();
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    #[test]
    fn a_note_passes_through_the_redactor_before_it_is_written() {
        let redactor = Redactor::builder().build().unwrap();
        let written = line(
            Some(&redactor),
            Level::Error,
            "the job sync failed: postgres://app:hunter2@db.example/app refused",
        );
        assert!(written.starts_with("error the job sync failed: "));
        assert!(!written.contains("hunter2"));
        assert_eq!(line(Some(&redactor), Level::Info, "the job sync ran"), "info the job sync ran");
    }

    #[test]
    fn a_note_with_no_redactor_is_withheld_as_an_error() {
        let secret = Secret::new("hunter2".to_owned());
        let written = line(None, Level::Info, secret.expose());
        assert_eq!(written, format!("error {WITHHELD}"));
    }

    #[test]
    fn nothing_to_write_writes_nothing_and_builds_no_redactor() {
        write(&[]);
        write(&[(Level::Info, "the job sync ran".to_owned())]);
    }
}
