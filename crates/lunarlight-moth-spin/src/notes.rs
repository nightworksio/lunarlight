//! What the host says of itself: that the configuration could not be read,
//! that a job ran or failed, that a request could not be answered. Each
//! line passes through a redactor before it is written, as each line an
//! application logs does, since a fault's own words may quote whatever it
//! connects to: the application's, by `App::host_line`, where the host
//! holds it, and one of the rules that ship where it does not.

use std::io::{self, Write as _};

use lunarlight_moth::{Level, Line, host_line};
use lunarlight_redact::Redactor;

/// The host's line of `text` at `level`, through a redactor of the rules
/// that ship: one written where the host holds no application whose
/// redactor it would pass through. The redactor is built only for such a
/// line, as building it compiles its rules.
pub(crate) fn shipped(level: Level, text: &str) -> Line {
    host_line(Redactor::builder().build().ok().as_ref(), level, text)
}

/// Writes each of `lines` as a line of the component's standard error,
/// which Spin keeps in its log. A line that cannot be written is lost, as
/// there is nowhere else to say so.
pub(crate) fn write(lines: &[Line]) {
    let mut written = io::stderr().lock();
    for line in lines {
        writeln!(written, "{line}").ok();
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

    /// The standard error is the process's own, so this test runs itself
    /// again in a process whose standard error it reads.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "the test runs itself again, in a process whose standard error it reads"
    )]
    fn each_line_is_written_on_standard_error_and_nothing_where_there_is_none() {
        const NAME: &str =
            "notes::tests::each_line_is_written_on_standard_error_and_nothing_where_there_is_none";
        const INSIDE: &str = "LUNARLIGHT_TEST_STANDARD_ERROR";
        if std::env::var_os(INSIDE).is_some() {
            write(&[]);
            write(&[
                shipped(Level::Info, "the job sync ran"),
                shipped(Level::Error, "the job mail failed"),
            ]);
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture"])
            .env(INSIDE, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let written = String::from_utf8(output.stderr).unwrap();
        let lines: Vec<&str> = written
            .lines()
            .filter(|line| line.starts_with("info ") || line.starts_with("error "))
            .collect();
        assert_eq!(
            lines,
            ["info the job sync ran", "error the job mail failed"],
            "{written}"
        );
    }
}
