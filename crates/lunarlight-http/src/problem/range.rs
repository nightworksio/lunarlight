//! A byte range that could not be read, and a part that came back other
//! than it was asked for, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::range::{ByteRangeError, PartError, PartKind};

/// A range is written by a client or by a server, and either is the one to
/// write it as RFC 9110 has it; the detail says the rule and the byte.
impl Explain for ByteRangeError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A byte range could not be read.",
            "The range is not used: a request is answered whole, and an answer's part is not \
             taken.",
            "Write the range as RFC 9110 §14 writes one, in bytes, as the detail says.",
        )
        .with_detail(&self.to_string())
    }
}

/// What came back is not the part asked for, so none of it is used: a
/// reader that seeks would read the wrong bytes at the right place.
impl Explain for PartError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            PartKind::Whole => {
                "Read the whole from its start, or ask a server that answers ranges."
            }
            PartKind::Unsatisfiable => "Ask for a part that is within the whole.",
            _ => {
                "Report it to whoever runs the server: it does not answer a range as RFC 9110 has it."
            }
        };
        Problem::new(
            code,
            "What came back is not the part that was asked for.",
            "None of it is used.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ByteRange, ByteRanges, Headers, Response, range};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNREAD = "ACME-4" { status: 502, title: "Unread", docs: "See the detail." }
    }

    #[test]
    fn a_range_not_read_says_its_rule_and_where() {
        let error = ByteRanges::read("bytes=5-4").unwrap_err();
        let explained = error.explain(UNREAD);
        assert_eq!(explained.code(), UNREAD);
        assert_eq!(explained.what(), "A byte range could not be read.");
        assert!(explained.means().starts_with("The range is not used"));
        assert!(explained.todo().contains("RFC 9110 §14"));
        assert_eq!(explained.detail(), Some(error.to_string().as_str()));
    }

    #[test]
    fn a_part_not_asked_for_says_who_puts_it_right() {
        let asked = Some(ByteRange::starting_at(0));
        let refused = |status| {
            let response = Response::new(status, Headers::new(), "");
            range::received(asked, &response).unwrap_err()
        };
        for (error, todo) in [
            (refused(200), "Read the whole from its start"),
            (refused(416), "Ask for a part"),
            (refused(206), "Report it"),
            (refused(500), "Report it"),
        ] {
            let explained = error.explain(UNREAD);
            assert_eq!(
                explained.what(),
                "What came back is not the part that was asked for."
            );
            assert_eq!(explained.means(), "None of it is used.");
            assert!(explained.todo().starts_with(todo), "{error}");
            assert_eq!(explained.detail(), Some(error.to_string().as_str()));
        }
    }
}
