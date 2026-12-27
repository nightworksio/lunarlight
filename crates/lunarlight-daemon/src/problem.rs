//! A program that was not installed, asked after or taken away, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::commands::CommandsError;
use crate::error::{DaemonError, Error};

/// What it means that a definition was not written.
const NOT_WRITTEN: &str = "Nothing was installed or changed.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Name => (
                "The name is not one a program can be installed under.",
                "Use letters, digits and underscores, in parts with a dot or a hyphen between them.",
            ),
            Self::Unsaid { .. } => (
                "This system cannot run the program as it was asked to.",
                "Leave that out, or have the program do it itself.",
            ),
            Self::Unwritable { .. } => (
                "A value cannot be written in the program's definition.",
                "Take the character out that has no place there, such as a line's end.",
            ),
            Self::Relative { .. } => (
                "A path is not absolute.",
                "Write the path from the root of the disk.",
            ),
        };
        Problem::new(code, what, NOT_WRITTEN, todo).with_detail(&self.to_string())
    }
}

impl Explain for CommandsError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The system's own program for this could not be run.",
            "Whether the program is installed or runs is not known.",
            "Check that this machine has it, and that you may run it.",
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for DaemonError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Definition(error) => return error.explain(code),
            Self::Files(error) => return error.explain(code),
            Self::Commands(error) => return error.explain(code),
            Self::Foreign { .. } => (
                "Something else is installed under this name.",
                "It was left as it is.",
                "Choose another name, or remove the other first if you know it is not needed.",
            ),
            Self::Changed { .. } => (
                "The definition was changed by hand since it was installed.",
                "It was left as it is.",
                "Keep a copy of the change, then ask for it to be replaced.",
            ),
            Self::Refused { .. } => (
                "The system refused to do it.",
                "What was done before it refused was kept, and doing it again goes on from there.",
                "Read why below: often it asks for an administrator, or for you to be signed in.",
            ),
            Self::Running => (
                "The program was told to stop and is still running.",
                "Its definition was left in place.",
                "Look at what it is doing, and try again once it has ended.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::{Below, FilesError, FilesErrorKind};
    use lunarlight_secret::withheld::Quoted;

    use super::*;
    use crate::commands::Program;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_DAEMON = "ACME-1" { status: 500, title: "Not installed", docs: "Try again." }
    }

    /// What `error` explains, with its own words as the detail.
    fn explained(error: &(impl Explain + ToString)) -> [String; 3] {
        let problem = error.explain(NO_DAEMON);
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        [problem.what(), problem.means(), problem.todo()].map(str::to_owned)
    }

    #[test]
    fn each_refusal_of_a_definition_says_what_to_do() {
        for (error, what, todo) in [
            (
                Error::Name,
                "The name is not one a program can be installed under.",
                "Use letters, digits and underscores, in parts with a dot or a hyphen between them.",
            ),
            (
                Error::Unsaid { what: "output" },
                "This system cannot run the program as it was asked to.",
                "Leave that out, or have the program do it itself.",
            ),
            (
                Error::Unwritable { what: "argument" },
                "A value cannot be written in the program's definition.",
                "Take the character out that has no place there, such as a line's end.",
            ),
            (
                Error::Relative { what: "program" },
                "A path is not absolute.",
                "Write the path from the root of the disk.",
            ),
        ] {
            assert_eq!(explained(&error), [what, NOT_WRITTEN, todo]);
            assert_eq!(explained(&DaemonError::from(error)), explained(&error));
        }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let place = "/etc/systemd/system/acme.service".to_owned();
        for (error, said) in [
            (
                DaemonError::Foreign {
                    place: place.clone(),
                },
                [
                    "Something else is installed under this name.",
                    "It was left as it is.",
                    "Choose another name, or remove the other first if you know it is not needed.",
                ],
            ),
            (
                DaemonError::Changed { place },
                [
                    "The definition was changed by hand since it was installed.",
                    "It was left as it is.",
                    "Keep a copy of the change, then ask for it to be replaced.",
                ],
            ),
            (
                DaemonError::Refused {
                    program: Program::Systemctl,
                    status: Some(1),
                    said: Quoted::new("Access denied"),
                },
                [
                    "The system refused to do it.",
                    "What was done before it refused was kept, and doing it again goes on from there.",
                    "Read why below: often it asks for an administrator, or for you to be signed in.",
                ],
            ),
            (
                DaemonError::Running,
                [
                    "The program was told to stop and is still running.",
                    "Its definition was left in place.",
                    "Look at what it is doing, and try again once it has ended.",
                ],
            ),
        ] {
            assert_eq!(explained(&error), said);
        }
    }

    #[test]
    fn a_refusal_of_the_files_or_the_commands_is_explained_as_their_own() {
        let missing = CommandsError::new(Program::Schtasks, "not found");
        let said = [
            "The system's own program for this could not be run.",
            "Whether the program is installed or runs is not known.",
            "Check that this machine has it, and that you may run it.",
        ];
        assert_eq!(explained(&missing), said);
        assert_eq!(explained(&DaemonError::from(missing)), said);
        let at = Below::new("acme.service").unwrap();
        let full = FilesError::new(FilesErrorKind::Refused, &at, "a full disk");
        let own = explained(&full);
        assert_eq!(explained(&DaemonError::from(full)), own);
    }
}
