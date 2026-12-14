//! What a command came to: what it says, where, and the code the process
//! ends with.

use std::fmt;

/// The code of a command that did what it was asked.
const DONE: u8 = 0;

/// The code of a command that was read and failed: the application did not
/// start, a job or a migration failed, or a command of the program's own
/// answered with an error.
const FAILED: u8 = 1;

/// The code of a command line that is not one of the program's: an unknown
/// command, a missing or an unreadable argument. It is `clap`'s, as every
/// program over `clap` ends with it.
const REFUSED: u8 = 2;

/// What a command came to: the text for the standard output, the text for
/// the standard error, and the code the process ends with.
///
/// The program writes neither itself, as a component never reaches for its
/// host's streams: the application's `main` writes them, and ends with the
/// code, as the crate's example does. So a test reads what a command says
/// as text.
///
/// What a command says on the standard output is its answer, and is the
/// application's: a list of routes, where each migration stands, or what a
/// command of its own answers, which may be a token it was asked to make.
/// What it says on the standard error is why it failed, each line through a
/// redactor first.
#[derive(Clone, PartialEq, Eq)]
pub struct Outcome {
    code: u8,
    out: String,
    err: String,
}

impl Outcome {
    /// A command that did what it was asked, and answered `lines`.
    pub(crate) fn done(lines: impl IntoIterator<Item = impl fmt::Display>) -> Self {
        Self {
            code: DONE,
            out: text(lines),
            err: String::new(),
        }
    }

    /// A command that did what it was asked, and answered `out` as it is,
    /// ended by a line's end where it has none.
    pub(crate) fn answered(mut out: String) -> Self {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        Self {
            code: DONE,
            out,
            err: String::new(),
        }
    }

    /// A command that failed, after it answered `lines`, saying why in
    /// `said`.
    pub(crate) fn failed(
        lines: impl IntoIterator<Item = impl fmt::Display>,
        said: impl IntoIterator<Item = impl fmt::Display>,
    ) -> Self {
        Self {
            code: FAILED,
            out: text(lines),
            err: text(said),
        }
    }

    /// A command line that is not one of the program's, which `said` says
    /// why of.
    pub(crate) fn refused(said: impl fmt::Display) -> Self {
        Self {
            code: REFUSED,
            out: String::new(),
            err: text([said]),
        }
    }

    /// What `clap` answers a command line with that asks for no command:
    /// the program's help or its version, on the standard output, or why
    /// the line is not one of the program's, on the standard error, each
    /// with `clap`'s code.
    pub(crate) fn of(error: &clap::Error) -> Self {
        let said = error.render().to_string();
        let code = u8::try_from(error.exit_code()).unwrap_or(REFUSED);
        if error.use_stderr() {
            Self {
                code,
                out: String::new(),
                err: said,
            }
        } else {
            Self {
                code,
                out: said,
                err: String::new(),
            }
        }
    }

    /// The code the process ends with: `0` where the command did what it
    /// was asked, `1` where it was read and failed, and `2` where the
    /// command line is not one of the program's.
    #[must_use]
    pub const fn code(&self) -> u8 {
        self.code
    }

    /// Whether the command did what it was asked.
    #[must_use]
    pub const fn succeeded(&self) -> bool {
        self.code == DONE
    }

    /// The text for the standard output: the command's answer.
    #[must_use]
    pub fn out(&self) -> &str {
        &self.out
    }

    /// The text for the standard error: why the command failed, or why the
    /// command line is not one of the program's.
    #[must_use]
    pub fn err(&self) -> &str {
        &self.err
    }
}

/// Its code alone: its answer may be a token a command was asked to make.
impl fmt::Debug for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outcome")
            .field("code", &self.code)
            .finish_non_exhaustive()
    }
}

/// `lines`, each ended by a line's end.
fn text(lines: impl IntoIterator<Item = impl fmt::Display>) -> String {
    let mut text = String::new();
    for line in lines {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_answered_says_each_line_on_the_standard_output() {
        let done = Outcome::done(["GET /notes", "POST /notes"]);
        assert_eq!(done.code(), 0);
        assert!(done.succeeded());
        assert_eq!(done.out(), "GET /notes\nPOST /notes\n");
        assert_eq!(done.err(), "");
        assert_eq!(Outcome::done(Vec::<String>::new()).out(), "");
    }

    #[test]
    fn an_answer_of_the_application_s_own_ends_its_last_line() {
        assert_eq!(Outcome::answered("made".to_owned()).out(), "made\n");
        assert_eq!(Outcome::answered("made\n".to_owned()).out(), "made\n");
        assert_eq!(Outcome::answered(String::new()).out(), "");
        assert!(Outcome::answered(String::new()).succeeded());
    }

    #[test]
    fn a_command_that_failed_keeps_what_it_answered_and_says_why() {
        let failed = Outcome::failed(["app: ran 1 notes"], ["error app: migration 2 failed"]);
        assert_eq!(failed.code(), 1);
        assert!(!failed.succeeded());
        assert_eq!(failed.out(), "app: ran 1 notes\n");
        assert_eq!(failed.err(), "error app: migration 2 failed\n");
    }

    #[test]
    fn a_command_line_that_is_refused_says_why_on_the_standard_error() {
        let refused = Outcome::refused("the program has no command `nap`");
        assert_eq!(refused.code(), 2);
        assert_eq!(refused.out(), "");
        assert_eq!(refused.err(), "the program has no command `nap`\n");
    }

    #[test]
    fn its_debug_shows_its_code_and_never_its_answer() {
        let made = Outcome::answered("token: hunter2".to_owned());
        assert_eq!(format!("{made:?}"), "Outcome { code: 0, .. }");
    }
}
