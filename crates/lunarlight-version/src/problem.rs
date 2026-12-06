//! A text that is not a version, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// What it means that a version was not read: nothing was ordered by it.
const UNORDERED: &str = "Nothing was compared with it.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Empty => "Give a version, such as 1.2.3.",
            Self::TooLong { .. } => "Check that it is the version you meant.",
            Self::LeadingZero { .. } => "Write the number without its leading zeros.",
            Self::TooLarge { .. } => "Check that the number is the one you meant.",
            Self::Syntax { .. } => {
                "Write the version as its scheme writes one, or read it in the scheme it is written in."
            }
        };
        Problem::new(code, "The version cannot be read.", UNORDERED, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_VERSION = "ACME-1" { status: 422, title: "No version", docs: "Send another version." }
    }

    #[test]
    fn each_error_says_what_to_do() {
        let cases = [
            (Error::Empty, "Give a version"),
            (Error::TooLong { limit: 1 }, "Check that it is"),
            (Error::LeadingZero { at: 0 }, "Write the number"),
            (Error::TooLarge { at: 0 }, "Check that the number"),
            (Error::Syntax { at: 0 }, "Write the version"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_VERSION);
            assert_eq!(problem.code(), NO_VERSION);
            assert_eq!(problem.what(), "The version cannot be read.");
            assert_eq!(problem.means(), UNORDERED);
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
