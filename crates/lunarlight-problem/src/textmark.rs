//! A text that was not marked with its name, explained.
//!
//! Here and not beside the error, because `lunarlight-textmark` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_textmark::Error;

use crate::code::Code;
use crate::messages;
use crate::problem::{Explain, Problem};

/// The error is the kind of fault and holds nothing of the text or the name,
/// so its own sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::NoName => messages::textmark_todo_name(),
            Self::NameTooLong => messages::textmark_todo_shorter(),
            _ => messages::textmark_todo_parts(),
        };
        let what = messages::textmark_what();
        Problem::saying(code, &what, &messages::textmark_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_MARK = "ACME-1" { status: 422, title: "No mark", docs: "Name it again." }
    }

    #[test]
    fn each_text_that_is_not_marked_says_why_and_what_to_do() {
        for (error, todo) in [
            (Error::NoName, "Give it a name of at least one character."),
            (
                Error::NameTooLong,
                "Give it a shorter name, such as a number that stands for the long one.",
            ),
            (
                Error::PartOutOfPlace,
                "Give the parts in their order, each within the text and between two characters.",
            ),
        ] {
            let problem = error.explain(NO_MARK);
            assert_eq!(problem.what(), "A text could not be marked with its name.");
            assert_eq!(problem.means(), "The text carries no name.");
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
