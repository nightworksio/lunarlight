//! A file that is not read, or a path whose owners are not looked for,
//! explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, messages};

/// A file that passes a limit is refused whole, since part of one read under
/// "the last match wins" names owners the forge does not. Where a path is
/// refused the file was read, and no rule was matched against the path.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::TooLong { .. } | Self::TooManyLines { .. } => (
                messages::explained_what_unread(),
                said::larger(Held::Read),
                said::split(),
            ),
            Self::Compiled { .. } => (
                messages::explained_what_compiled(),
                said::larger(Held::Read),
                messages::explained_todo_simpler(),
            ),
            Self::PathTooLong { .. } => (
                messages::explained_what_path(),
                messages::explained_means_unasked(),
                messages::explained_todo_path(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    const LARGER: &str = "The file is larger in one place than this application reads.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNASKED: &str = "No owners were looked for, so none were named.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_OWNERS = "ACME-1" { status: 422, title: "No owners", docs: "Fix the CODEOWNERS file." }
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        let cases = [
            (
                Error::TooLong { bytes: 9, most: 8 },
                "The CODEOWNERS file cannot be read.",
                LARGER,
                SPLIT,
            ),
            (
                Error::TooManyLines { lines: 9, most: 8 },
                "The CODEOWNERS file cannot be read.",
                LARGER,
                SPLIT,
            ),
            (
                Error::Compiled { most: 8 },
                "The CODEOWNERS file's patterns cannot be read together.",
                LARGER,
                "Write fewer or simpler patterns",
            ),
            (
                Error::PathTooLong { bytes: 9, most: 8 },
                "The path is longer than its owners are looked for.",
                UNASKED,
                "Check that the path is one in the repository",
            ),
        ];
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_OWNERS);
            assert_eq!(problem.code(), NO_OWNERS);
            assert_eq!(problem.what(), what, "{error}");
            assert_eq!(problem.means(), means, "{error}");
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
