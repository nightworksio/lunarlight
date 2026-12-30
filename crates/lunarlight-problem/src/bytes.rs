//! A structure's bytes that could not be read, explained.
//!
//! Here and not beside the error, because `lunarlight-bytes` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_bytes::Error;

use crate::code::Code;
use crate::messages;
use crate::problem::{Explain, Problem};

/// The error is the kind of fault and holds nothing of the bytes, so its
/// own sentence, a message of this crate's catalog, is the detail. Bytes cut short may only have been cut on
/// their way, and are sent again whole; bytes that go on past the end were
/// written so, which only their writer can mend.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (todo, detail) = match self {
            Self::Trailing => (
                messages::bytes_todo_trailing(),
                messages::bytes_detail_trailing(),
            ),
            _ => (messages::bytes_todo_other(), messages::bytes_detail_short()),
        };
        Problem::saying(
            code,
            &messages::bytes_what(),
            &messages::bytes_means(),
            &todo,
        )
        .detailed(&detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        UNREADABLE = "ACME-1" { status: 422, title: "Unreadable", docs: "Send it again." }
    }

    #[test]
    fn bytes_cut_short_are_told_apart_from_bytes_that_go_on() {
        for (error, todo) in [
            (
                Error::Short,
                "Send the structure whole, as its writer wrote it; bytes cut short on their way are sent again.",
            ),
            (
                Error::Trailing,
                "Send the structure alone, as its writer wrote it; a writer that adds bytes after it has a fault to mend.",
            ),
        ] {
            let problem = error.explain(UNREADABLE);
            assert_eq!(problem.code(), UNREADABLE);
            assert_eq!(problem.what(), "Bytes could not be read.");
            assert_eq!(
                problem.means(),
                "Nothing in them is read: they are not written as the structure they were read as."
            );
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            let said = problem.detail_said().map(lunarlight_said::Said::id);
            let kind = if error == Error::Short {
                "short"
            } else {
                "trailing"
            };
            assert_eq!(said, Some(format!("problem.bytes.detail.{kind}").as_str()));
        }
    }
}
