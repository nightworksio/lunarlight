//! A command that cannot be added, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::CommandError;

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
            Self::History { .. } => {
                "Give the program each list of migrations once, each under a history of its own."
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

#[cfg(test)]
mod tests {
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
            CommandError::History {
                history: "app".to_owned(),
            },
        ] {
            let problem = error.explain(FAILED);
            assert_eq!(problem.code(), FAILED);
            assert_eq!(problem.what(), "A command of the program cannot be added.");
            assert_ne!(problem.todo(), "");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
