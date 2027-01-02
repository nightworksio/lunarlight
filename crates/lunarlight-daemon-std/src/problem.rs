//! Why this machine has no manager that installs a program, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{ManagerError, messages};

impl Explain for ManagerError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Unknown => messages::explained_unknown(),
            Self::Unset(_) => messages::explained_unset(),
            Self::Unwritable => messages::explained_unwritable(),
            Self::Refused(_) => messages::explained_refused(),
        };
        Problem::saying(
            code,
            &messages::explained_what(),
            &messages::explained_means(),
            &todo,
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_withheld::Quoted;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        DAEMON = "ACME-5" { status: 500, title: "Not installed", docs: "Start it by hand." }
    }

    #[test]
    fn each_reason_nothing_installs_a_program_says_what_to_do() {
        for (error, todo) in [
            (ManagerError::Unknown, "Install it on a machine that runs"),
            (
                ManagerError::Unset("HOME"),
                "Set the variable the detail names",
            ),
            (ManagerError::Unwritable, "Install it for the whole machine"),
            (
                ManagerError::Refused(Quoted::new("denied")),
                "Let the person write the directory",
            ),
        ] {
            let problem = error.explain(DAEMON);
            assert_eq!(problem.code(), DAEMON);
            assert_eq!(
                problem.what(),
                "Nothing on this machine can install the program to run on its own."
            );
            assert_eq!(problem.means(), "The program was not installed.");
            assert!(problem.todo().starts_with(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
