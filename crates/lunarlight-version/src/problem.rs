//! A text that is not a version, one that is not a bump pattern, and one
//! that is not the form of a tag, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::messages;
use crate::{Error, PatternError, TagFormError};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Empty => messages::explained_version_empty(),
            Self::TooLong { .. } => messages::explained_version_too_long(),
            Self::LeadingZero { .. } => messages::explained_version_leading_zero(),
            Self::TooLarge { .. } => messages::explained_version_too_large(),
            Self::Syntax { .. } => messages::explained_version_syntax(),
        };
        Problem::saying(
            code,
            &messages::explained_version_what(),
            &messages::explained_version_means(),
            &todo,
        )
        .detailed(self)
    }
}

impl Explain for PatternError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong { .. } => messages::explained_pattern_too_long(),
            Self::Unclosed => messages::explained_pattern_unclosed(),
            Self::Unknown { .. } => messages::explained_pattern_unknown(),
            Self::Repeated { .. } => messages::explained_pattern_repeated(),
            Self::NoPackage => messages::explained_pattern_no_package(),
        };
        Problem::saying(
            code,
            &messages::explained_pattern_what(),
            &messages::explained_pattern_means(),
            &todo,
        )
        .detailed(self)
    }
}

impl Explain for TagFormError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong { .. } => messages::explained_form_too_long(),
            Self::NoVersion => messages::explained_form_no_version(),
            Self::Ambiguous { .. } => messages::explained_form_ambiguous(),
            Self::Syntax { .. } => messages::explained_form_syntax(),
        };
        Problem::saying(
            code,
            &messages::explained_form_what(),
            &messages::explained_form_means(),
            &todo,
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    const UNORDERED: &str = "Nothing was compared with it.";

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
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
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
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }

    #[test]
    fn each_error_of_a_form_says_what_to_do() {
        let cases = [
            (
                TagFormError::TooLong { limit: 1 },
                "Write the form of one tag",
            ),
            (TagFormError::NoVersion, "Write the form of the whole tag"),
            (TagFormError::Ambiguous { at: 0 }, "Part each two numbers"),
            (
                TagFormError::Syntax { at: 0 },
                "Write the form as the tag is",
            ),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_VERSION);
            assert_eq!(problem.code(), NO_VERSION);
            assert_eq!(problem.what(), "The form of the tags cannot be read.");
            assert_eq!(problem.means(), "No two tags were ordered by it.");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
