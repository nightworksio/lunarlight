//! A place a text does not have, bytes that are not text, and a text a
//! reader refused, explained.
//!
//! Here and not beside the error, because `lunarlight-lines` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_lines::{DecodeError, DecodeKind, Error, Reason, Refusal};
use lunarlight_said::Says;

use crate::code::Code;
use crate::messages;
use crate::problem::{Explain, Problem};

/// The error holds numbers and nothing of the text, so its own sentence is
/// what happened.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::lines_place_what(&self.message()),
            &messages::lines_place_means(),
            &messages::lines_place_todo(),
        )
    }
}

/// The error holds numbers and nothing of the bytes, so its own sentence
/// says what and where.
impl Explain for DecodeError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            DecodeKind::TooLarge { .. } => messages::lines_bytes_todo_too_large(),
            _ => messages::lines_bytes_todo_other(),
        };
        let fault = self.message();
        let what = messages::lines_bytes_what(&fault);
        Problem::saying(code, &what, &messages::lines_bytes_means(), &todo)
    }
}

/// A reader's refusal, explained as the reader explains its kind, with its
/// own sentence as the detail: what a kind means is the reader's to say,
/// and the line it names is the same in every reader.
impl<K: Reason + Says + Explain> Explain for Refusal<K> {
    fn explain(&self, code: Code) -> Problem {
        self.reason().explain(code).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_lines::{Decoding, Ends};
    use lunarlight_said::{Message, says};

    use super::*;

    /// A reader's one kind of fault.
    #[derive(Debug, Clone, Copy)]
    struct Trailing;

    impl Reason for Trailing {
        const ENDS: Ends = Ends::All;

        fn name(self) -> &'static str {
            "trailing"
        }
    }

    says!(Trailing => Message::plain("acme.trailing", "something follows the value"));

    impl Explain for Trailing {
        fn explain(&self, code: Code) -> Problem {
            Problem::new(
                code,
                "The file cannot be read.",
                "Nothing was read.",
                "Repair it.",
            )
            .detailed(self)
        }
    }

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

    #[test]
    fn a_refusal_is_explained_by_its_kind_and_says_its_line() {
        let refusal = Refusal::new(Trailing, "{}\r\n1", 4);
        assert_eq!(refusal.reason().name(), "trailing");
        let problem = refusal.explain(NO_PLACE);
        assert_eq!(problem.code(), NO_PLACE);
        assert_eq!(problem.what(), "The file cannot be read.");
        assert_eq!(problem.means(), "Nothing was read.");
        assert_eq!(problem.todo(), "Repair it.");
        assert_eq!(
            problem.detail(),
            Some("line 2: something follows the value")
        );
        assert_eq!(
            problem.detail_said().map(lunarlight_said::Said::json),
            Some(
                r#"{"id":"lines.on_line","arguments":{"line":2,"fault":{"id":"acme.trailing","arguments":{}}}}"#
                    .to_owned()
            )
        );
    }
}
