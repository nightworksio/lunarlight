//! A file that is not read, or a path whose owners are not looked for,
//! explained.

use lunarlight_problem::file::{self, Held, SPLIT};
use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// What it means that a file passes a limit: it is refused whole, since part
/// of one read under "the last match wins" names owners the forge does not.
const LARGER: &str = file::larger(Held::Read);

/// What it means that a path is refused: the file was read, and no rule was
/// matched against the path.
const UNASKED: &str = "No owners were looked for, so none were named.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::TooLong { .. } | Self::TooManyLines { .. } => {
                ("The CODEOWNERS file cannot be read.", LARGER, SPLIT)
            }
            Self::Compiled { .. } => (
                "The CODEOWNERS file's patterns cannot be read together.",
                LARGER,
                "Write fewer or simpler patterns, or raise the limit if the file is the one you meant.",
            ),
            Self::PathTooLong { .. } => (
                "The path is longer than its owners are looked for.",
                UNASKED,
                "Check that the path is one in the repository, or raise the limit if it is.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        }
    }
}
