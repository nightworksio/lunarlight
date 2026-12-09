//! A place a text does not have, and bytes that are not text, explained.
//!
//! Here and not beside the error, because `lunarlight-lines` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_lines::{DecodeError, DecodeKind, Error};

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

/// The error holds numbers and nothing of the bytes, so its own sentence
/// says what and where.
impl Explain for DecodeError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            DecodeKind::TooLarge { .. } => {
                "Send a shorter text, or raise the bound where a text this long is expected."
            }
            _ => "Save the file as UTF-8, and send it again.",
        };
        Problem::new(
            code,
            format!("The bytes are not text that is read: {self}."),
            "Nothing of them was read.",
            todo,
        )
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_lines::Decoding;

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

    #[test]
    fn bytes_that_are_not_text_say_why_where_and_what_to_do() {
        let save = "Save the file as UTF-8, and send it again.";
        for (most, bytes, what, todo) in [
            (
                2,
                &b"abc"[..],
                "The bytes are not text that is read: there are more than 2 bytes, which is more than is read.",
                "Send a shorter text, or raise the bound where a text this long is expected.",
            ),
            (
                64,
                &b"a\n\xFF"[..],
                "The bytes are not text that is read: line 2: byte 2 is not UTF-8.",
                save,
            ),
        ] {
            let error = Decoding::new(most).decode(bytes).unwrap_err();
            let problem = error.explain(NO_PLACE);
            assert_eq!(problem.code(), NO_PLACE);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), "Nothing of them was read.");
            assert_eq!(problem.todo(), todo);
        }
    }
}
