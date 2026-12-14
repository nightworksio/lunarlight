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
/// another way on another machine matches nothing anywhere; a text a
/// wildcard does not take writes no path back.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let unwritten = "No path is written from it.";
        let (means, todo) = match self {
            Self::Unfilled | Self::Untaken => (
                unwritten,
                "Fill it from what a glob with the same wildcards, in the same order, took, or give each wildcard a text it takes.",
            ),
            Self::Slash => (
                unwritten,
                "Give a wildcard within a segment a text without `/`, or read the glob over a name.",
            ),
            Self::SlotTooLong { .. } => (
                unwritten,
                "Give the slot a shorter text, or read the glob within limits whose slot takes it.",
            ),
            other => ("Nothing is matched by it.", matched(*other)),
        };
        Problem::new(code, "A glob or a path could not be used.", means, todo)
            .with_detail(&self.to_string())
    }
}

/// What to do about a glob or a path that matches nothing.
const fn matched(error: Error) -> &'static str {
    match error {
        Error::TooLong { .. } => {
            "Write it shorter, match its paths with several globs, or read it within limits that take it."
        }
        Error::Unclosed => {
            "Close each class with `]`, or write `\\[` where escapes are read for a bracket that stands for itself."
        }
        Error::Backward => "Write each range of a class from its lower end, as `[a-z]`.",
        Error::UnknownForm { .. } => {
            "Write each slot as `{name}`, or as `{name:word}` for the whole run up to white space."
        }
        _ => "Write it from its root down, its segments parted by `/`, with no `..` and no `\\`.",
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
            (
                Error::UnknownForm { at: 4 },
                "Write each slot as `{name}`, or as `{name:word}` for the whole run up to white space.",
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

    #[test]
    fn each_path_not_written_back_says_why_and_what_to_do() {
        let fill = "Fill it from what a glob with the same wildcards, in the same order, took, or give each wildcard a text it takes.";
        for (error, todo) in [
            (Error::Unfilled, fill),
            (Error::Untaken, fill),
            (
                Error::Slash,
                "Give a wildcard within a segment a text without `/`, or read the glob over a name.",
            ),
            (
                Error::SlotTooLong {
                    length: 300,
                    most: 255,
                },
                "Give the slot a shorter text, or read the glob within limits whose slot takes it.",
            ),
        ] {
            let problem = error.explain(NO_GLOB);
            assert_eq!(problem.what(), "A glob or a path could not be used.");
            assert_eq!(problem.means(), "No path is written from it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
