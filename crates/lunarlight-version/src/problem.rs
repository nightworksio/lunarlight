//! A text that is not a version, one that is not a bump pattern, and one
//! that is not the form of a build's suffix, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{BuildFormError, Error, PatternError};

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

impl Explain for PatternError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong { .. } => "Write a pattern no longer than a title.",
            Self::Unclosed => "Close the placeholder with }.",
            Self::Unknown { .. } => "Name {package}, {from} or {to} between the braces.",
            Self::Repeated { .. } => "Name each placeholder once, and match the other runs with *.",
            Self::NoPackage => "Name the package in the pattern as {package}.",
        };
        Problem::new(
            code,
            "The bump pattern cannot be read.",
            "No title was read by it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for BuildFormError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong { .. } => "Write the suffix alone, which is shorter than its tag.",
            Self::NoBuild => "Write {build} where the number of the build stands, as in ls{build}.",
            Self::Repeated => "Write {build} once, where the number that counts the builds stands.",
            Self::Syntax { .. } => {
                "Write the suffix as the tag has it, in letters, digits, dots, hyphens and underscores."
            }
        };
        Problem::new(
            code,
            "The form of a build's suffix cannot be read.",
            "No two builds were ordered by it.",
            todo,
        )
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

    #[test]
    fn each_pattern_error_says_what_to_do() {
        let cases = [
            (PatternError::TooLong { limit: 1 }, "Write a pattern"),
            (PatternError::Unclosed, "Close the placeholder"),
            (
                PatternError::Unknown {
                    placeholder: "by".to_owned(),
                },
                "Name {package}, {from} or {to}",
            ),
            (
                PatternError::Repeated { placeholder: "to" },
                "Name each placeholder once",
            ),
            (PatternError::NoPackage, "Name the package"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_VERSION);
            assert_eq!(problem.code(), NO_VERSION);
            assert_eq!(problem.what(), "The bump pattern cannot be read.");
            assert_eq!(problem.means(), "No title was read by it.");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_error_of_a_form_says_what_to_do() {
        let cases = [
            (
                BuildFormError::TooLong { limit: 1 },
                "Write the suffix alone",
            ),
            (BuildFormError::NoBuild, "Write {build} where"),
            (BuildFormError::Repeated, "Write {build} once"),
            (BuildFormError::Syntax { at: 0 }, "Write the suffix as"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_VERSION);
            assert_eq!(problem.code(), NO_VERSION);
            assert_eq!(
                problem.what(),
                "The form of a build's suffix cannot be read."
            );
            assert_eq!(problem.means(), "No two builds were ordered by it.");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
