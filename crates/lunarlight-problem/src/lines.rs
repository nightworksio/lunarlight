//! A place a text does not have, explained.
//!
//! Here and not beside the error, because `lunarlight-lines` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_lines::Error;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The error holds numbers and nothing of the text, so its own sentence is
/// what happened.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            format!("The text has no such place: {self}."),
            "Nothing can be shown or changed there.",
            "Ask for a place within the text as it is: it may have changed since the place was found.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_PLACE = "ACME-1" { status: 422, title: "No such place", docs: "Ask again." }
    }

    #[test]
    fn each_place_a_text_does_not_have_says_which_and_what_to_do() {
        for (error, what) in [
            (
                Error::PastEnd {
                    offset: 9,
                    length: 4,
                },
                "The text has no such place: byte 9 is past the end of a text of 4 bytes.",
            ),
            (
                Error::InsideCharacter { start: 2 },
                "The text has no such place: the place is inside the character at byte 2.",
            ),
            (
                Error::NoLine { line: 7, lines: 3 },
                "The text has no such place: the text has no line 7, only 3.",
            ),
            (
                Error::NoColumn { line: 1, column: 9 },
                "The text has no such place: line 1 has no column 9.",
            ),
        ] {
            let problem = error.explain(NO_PLACE);
            assert_eq!(problem.code(), NO_PLACE);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), "Nothing can be shown or changed there.");
            assert_eq!(
                problem.todo(),
                "Ask for a place within the text as it is: it may have changed since the place was found."
            );
            assert_eq!(problem.detail(), None);
        }
    }
}
