//! A key that is refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::key::KeyError;
use crate::messages;

/// No value was looked for, so the fault is the program's, or that of
/// whoever sent the name it passed on.
impl Explain for KeyError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::NoSubject => (
                messages::explained_no_subject_what(),
                messages::explained_no_subject_todo(),
            ),
            Self::TooLong => (
                messages::explained_too_long_what(),
                messages::explained_too_long_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_KEY = "ACME-1" { status: 400, title: "No key", docs: "Ask by another name." }
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        for (refused, what, todo) in [
            (
                KeyError::NoSubject,
                "without saying whom.",
                "Ask for it with the id",
            ),
            (KeyError::TooLong, "is too long.", "Shorten the name"),
        ] {
            let problem = refused.explain(NO_KEY);
            assert_eq!(problem.code(), NO_KEY);
            assert!(problem.what().ends_with(what), "{}", problem.what());
            assert_eq!(
                problem.means(),
                "Nothing was looked for and nothing was kept."
            );
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        }
    }
}
