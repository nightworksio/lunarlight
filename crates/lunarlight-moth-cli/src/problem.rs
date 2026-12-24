//! A command that cannot be added, and a project that is not written,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::CommandError;
use crate::starter::StarterError;

/// A command that cannot be added is the application's to rename: the
/// program is not built until it is. Its own sentence is the detail.
impl Explain for CommandError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Reserved { .. } => {
                "Name the command, and each of its aliases, otherwise than the program's own commands."
            }
            Self::Repeated { .. } => {
                "Give each command of the application's, and each of its aliases, a name of its own."
            }
        };
        let said = [
            "A command of the program cannot be added.",
            "The program is not built, and runs no command until it is.",
            todo,
        ];
        Problem::of(code, said, self)
    }
}

/// A project that is not written is the caller's to name otherwise, or to
/// make room for. Its own sentence is the detail.
impl Explain for StarterError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Occupied { .. } => {
                "Name a directory that is not there, or empty the one that is."
            }
            Self::Unwritten(_) => {
                "Make the directory one the program writes into, take out what it wrote, and run the command again."
            }
            _ => {
                "Name the project as a crate and a directory are both named: `a` to `z` first, then `a` to `z`, `0` to `9`, `-` and `_`."
            }
        };
        let said = [
            "A project is not written.",
            "Its directory holds no whole project to build.",
            todo,
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::{Below, FilesError, FilesErrorKind};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_command_that_cannot_be_added_explains_itself() {
        for error in [
            CommandError::Reserved {
                name: "serve".to_owned(),
            },
            CommandError::Repeated {
                name: "seed".to_owned(),
            },
        ] {
            let problem = error.explain(FAILED);
            assert_eq!(problem.code(), FAILED);
            assert_eq!(problem.what(), "A command of the program cannot be added.");
            assert_ne!(problem.todo(), "");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_project_that_is_not_written_explains_itself() {
        let path = Below::new("notes/Cargo.toml").unwrap();
        let name = || "notes".to_owned();
        for (error, todo) in [
            (
                StarterError::Empty,
                "Name the project as a crate and a directory are both named: `a` to `z` first, then `a` to `z`, `0` to `9`, `-` and `_`.",
            ),
            (
                StarterError::Reserved { name: name() },
                "Name the project as a crate and a directory are both named: `a` to `z` first, then `a` to `z`, `0` to `9`, `-` and `_`.",
            ),
            (
                StarterError::Occupied { name: name() },
                "Name a directory that is not there, or empty the one that is.",
            ),
            (
                StarterError::Unwritten(FilesError::new(FilesErrorKind::Refused, &path, "")),
                "Make the directory one the program writes into, take out what it wrote, and run the command again.",
            ),
        ] {
            let problem = error.explain(FAILED);
            assert_eq!(problem.code(), FAILED);
            assert_eq!(problem.what(), "A project is not written.");
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
