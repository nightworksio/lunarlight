//! A message something is wrong with, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{ErrorKind, MessageError};

/// What it means that a message was written with errors.
const WRITTEN: &str =
    "Its text is there, but a part of it may be missing or another than was meant.";

impl Explain for MessageError {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.kind {
            ErrorKind::UnresolvedVariable => (WRITTEN, "Give the message a value for it."),
            ErrorKind::UnknownFunction
            | ErrorKind::BadSelector
            | ErrorKind::BadOperand
            | ErrorKind::BadOption
            | ErrorKind::BadVariantKey
            | ErrorKind::UnsupportedOperation => (
                WRITTEN,
                "Check the values the message is given, and what it does with them.",
            ),
            ErrorKind::TooLong | ErrorKind::TooDeep => (
                "There is more in it than a message may have.",
                "Make several messages of it.",
            ),
            _ => ("Nothing is written of it.", "Correct the message there."),
        };
        Problem::new(code, "Something is wrong with the message.", means, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        BAD_MESSAGE = "ACME-1" { status: 422, title: "A message is wrong", docs: "Correct it." }
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        let check = "Check the values the message is given, and what it does with them.";
        let long = "There is more in it than a message may have.";
        let explained = [
            (
                ErrorKind::UnresolvedVariable,
                WRITTEN,
                "Give the message a value for it.",
            ),
            (ErrorKind::UnknownFunction, WRITTEN, check),
            (ErrorKind::BadSelector, WRITTEN, check),
            (ErrorKind::BadOperand, WRITTEN, check),
            (ErrorKind::BadOption, WRITTEN, check),
            (ErrorKind::BadVariantKey, WRITTEN, check),
            (ErrorKind::UnsupportedOperation, WRITTEN, check),
            (ErrorKind::TooLong, long, "Make several messages of it."),
            (ErrorKind::TooDeep, long, "Make several messages of it."),
            (
                ErrorKind::DuplicateVariant,
                "Nothing is written of it.",
                "Correct the message there.",
            ),
        ];
        for (kind, means, todo) in explained {
            let error = MessageError { kind, span: 7..9 };
            let problem = error.explain(BAD_MESSAGE);
            assert_eq!(problem.code(), BAD_MESSAGE);
            assert_eq!(problem.what(), "Something is wrong with the message.");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
        }
    }
}
