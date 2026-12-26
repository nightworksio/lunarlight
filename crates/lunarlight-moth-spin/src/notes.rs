//! What the host says of itself: that the configuration could not be read,
//! that a job ran or failed, that a request could not be answered. Each
//! line passes through a redactor before it is written, as each line an
//! application logs does, since a fault's own words may quote whatever it
//! connects to: the application's, by `App::host_line`, where the host
//! holds it, and one of the rules that ship where it does not.

use std::io::Write;

use lunarlight_moth::{Level, Line, Log, LogForm, LogLines, host_line};
use lunarlight_redact::Redactor;

/// The host's line of `text` at `level`, through a redactor of the rules
/// that ship: one written where the host holds no application whose
/// redactor it would pass through. The redactor is built only for such a
/// line, as building it compiles its rules.
pub(crate) fn shipped(level: Level, text: &str) -> Line {
    host_line(Redactor::builder().build().ok().as_ref(), level, text)
}

/// Writes each of `lines` to `out`, the component's standard error, which
/// Spin keeps in its log, in the form `Host::log` writes the application's
/// in.
pub(crate) fn write(out: impl Write + Send, lines: &[Line]) {
    let log = LogLines::new(LogForm::Json, out);
    for line in lines {
        log.write(line);
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    #[test]
    fn a_line_passes_through_the_rules_that_ship_before_it_is_written() {
        let written = shipped(
            Level::Error,
            "the job sync failed: postgres://app:hunter2@db.example/app refused",
        );
        assert!(
            written
                .to_string()
                .starts_with("error the job sync failed: ")
        );
        assert!(!written.to_string().contains("hunter2"));
        let ran = shipped(Level::Info, "the job sync ran");
        assert_eq!(ran.to_string(), "info the job sync ran");
    }

    #[test]
    fn a_line_with_no_redactor_is_withheld_as_an_error() {
        let secret: Secret<String> = Secret::new("hunter2".to_owned());
        let written = host_line(None, Level::Info, secret.expose());
        assert_eq!(written.level(), Level::Error);
        assert!(!written.text().contains("hunter2"));
    }

    #[test]
    fn each_line_is_written_on_a_line_of_its_own_and_nothing_where_there_is_none() {
        let mut written = Vec::new();
        write(&mut written, &[]);
        assert_eq!(written, b"");
        write(
            &mut written,
            &[
                shipped(Level::Info, "the job sync ran"),
                shipped(Level::Error, "the job mail failed"),
            ],
        );
        assert_eq!(
            String::from_utf8(written).unwrap(),
            concat!(
                r#"{"level":"INFO","message":"the job sync ran","attributes":{}}"#,
                "\n",
                r#"{"level":"ERROR","message":"the job mail failed","attributes":{}}"#,
                "\n",
            )
        );
    }
}
