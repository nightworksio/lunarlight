//! A command that cannot be added, and a project that is not written,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::CommandError;
use crate::messages;
use crate::starter::StarterError;

/// A command that cannot be added is the application's to rename: the
/// program is not built until it is. Its own sentence is the detail.
impl Explain for CommandError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Reserved { .. } => messages::explained_command_reserved_todo(),
            Self::Repeated { .. } => messages::explained_command_repeated_todo(),
        };
        let what = messages::explained_command_what();
        let means = messages::explained_command_means();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A project that is not written is the caller's to name otherwise, or to
/// make room for. Its own sentence is the detail.
impl Explain for StarterError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Occupied { .. } => messages::explained_starter_occupied_todo(),
            Self::Unwritten(_) => messages::explained_starter_unwritten_todo(),
            _ => messages::explained_starter_name_todo(),
        };
        let what = messages::explained_starter_what();
        let means = messages::explained_starter_means();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::{Below, FilesError, FilesErrorKind};
    use lunarlight_said::Says as _;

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
            assert_eq!(problem.detail_said(), Some(&error.said()));
            assert!(problem.said().is_some(), "{error:?}");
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
            assert_eq!(problem.detail_said(), Some(&error.said()));
            assert!(problem.said().is_some(), "{error:?}");
        }
    }
}
