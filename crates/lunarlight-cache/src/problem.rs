//! A key that is refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::key::NoKey;

/// No value was looked for, so the fault is the program's, or that of
/// whoever sent the name it passed on.
impl Explain for NoKey {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::NoSubject => (
                "A value for one reader was asked for without saying whom.",
                "Ask for it with the id of whoever is signed in, and for nobody where no one is.",
            ),
            Self::TooLong => (
                "The name a value is kept under is too long.",
                "Shorten the name, or name the value by a digest of it.",
            ),
        };
        let means = "Nothing was looked for and nothing was kept.";
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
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
                NoKey::NoSubject,
                "without saying whom.",
                "Ask for it with the id",
            ),
            (NoKey::TooLong, "is too long.", "Shorten the name"),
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
