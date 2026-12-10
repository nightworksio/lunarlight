//! A glob or a path that does not stay below its root, explained.
//!
//! Here and not beside the error, because `lunarlight-glob` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_glob::Error;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The error holds a length at most and nothing of the glob, so its own
/// sentence is the detail. A glob that climbs out of its root or reads
/// another way on another machine matches nothing anywhere.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong { .. } => {
                "Write it shorter, match its paths with several globs, or read it within limits that take it."
            }
            Self::Unclosed => {
                "Close each class with `]`, or write `\\[` where escapes are read for a bracket that stands for itself."
            }
            Self::Backward => "Write each range of a class from its lower end, as `[a-z]`.",
            _ => {
                "Write it from its root down, its segments parted by `/`, with no `..` and no `\\`."
            }
        };
        Problem::new(
            code,
            "A glob or a path could not be used.",
            "Nothing is matched by it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_GLOB = "ACME-1" { status: 422, title: "No glob", docs: "Write it again." }
    }

    #[test]
    fn each_glob_refused_says_why_and_what_to_do() {
        let below =
            "Write it from its root down, its segments parted by `/`, with no `..` and no `\\`.";
        let long = lunarlight_glob::Glob::new(&"a".repeat(5000)).unwrap_err();
        for (error, todo) in [
            (
                long,
                "Write it shorter, match its paths with several globs, or read it within limits that take it.",
            ),
            (
                Error::Unclosed,
                "Close each class with `]`, or write `\\[` where escapes are read for a bracket that stands for itself.",
            ),
            (
                Error::Backward,
                "Write each range of a class from its lower end, as `[a-z]`.",
            ),
            (Error::Absolute, below),
            (Error::Parent, below),
            (Error::Backslash, below),
        ] {
            let problem = error.explain(NO_GLOB);
            assert_eq!(problem.code(), NO_GLOB);
            assert_eq!(problem.what(), "A glob or a path could not be used.");
            assert_eq!(problem.means(), "Nothing is matched by it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
