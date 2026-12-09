//! A message something is wrong with, explained, and a `Plural-Forms`
//! header.

use lunarlight_problem::{Code, Explain, Problem};

use crate::placeholder::PlaceholderError;
use crate::{ErrorKind, EvaluationError, MessageError, NotACount, NotANumber, PluralFormsError};

/// What it means that a message was written with errors.
const WRITTEN: &str =
    "Its text is there, but a part of it may be missing or another than was meant.";

impl Explain for MessageError {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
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
            ErrorKind::TooLong | ErrorKind::TooDeep | ErrorKind::TooManyCalls => (
                "There is more in it than a message may have.",
                "Make several messages of it.",
            ),
            _ => ("Nothing is written of it.", "Correct the message there."),
        };
        Problem::new(code, "Something is wrong with the message.", means, todo)
            .with_detail(&self.to_string())
    }
}

impl Explain for PluralFormsError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The Plural-Forms header of the catalog cannot be read.",
            "gettext would take another form for some counts than the header means.",
            "Correct the header there.",
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for EvaluationError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The Plural-Forms expression has no value for a count.",
            "gettext shows the first form for that count.",
            "Correct the expression of the header.",
        )
        .with_detail(&self.to_string())
    }
}

/// A number is handed to a message by the application, which wrote it.
impl Explain for NotANumber {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A number could not be read.",
            "No message is formatted with it.",
            "Write it as a message writes a number, such as 12, -0.5 or 6.02e23, with no more \
             digits than a number holds.",
        )
        .with_detail(&self.to_string())
    }
}

/// A count is handed over to choose a plural form, which none is chosen
/// by when it is no whole number.
impl Explain for NotACount {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A count could not be read.",
            "No plural form is chosen by it.",
            "Give a whole number of 0 or more in decimal digits, no larger than 64 bits hold.",
        )
        .with_detail(&self.to_string())
    }
}

/// A message whose placeholders cannot be told is one whose translation
/// cannot be held to its source, and which its program may write otherwise
/// than meant.
impl Explain for PlaceholderError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The placeholders of a message cannot be told.",
            "Its translation cannot be checked against its source, and the program that writes \
             it may write something else than was meant.",
            "Correct the placeholder there.",
        )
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
                ErrorKind::TooManyCalls,
                long,
                "Make several messages of it.",
            ),
            (
                ErrorKind::DuplicateVariant,
                "Nothing is written of it.",
                "Correct the message there.",
            ),
        ];
        for (kind, means, todo) in explained {
            let error = MessageError {
                reason: kind,
                span: 7..9,
            };
            let problem = error.explain(BAD_MESSAGE);
            assert_eq!(problem.code(), BAD_MESSAGE);
            assert_eq!(problem.what(), "Something is wrong with the message.");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn a_header_that_cannot_be_read_says_where() {
        let error = PluralFormsError {
            reason: crate::PluralFormsErrorKind::MissingPlural,
            span: 10..10,
        };
        let problem = error.explain(BAD_MESSAGE);
        assert_eq!(problem.code(), BAD_MESSAGE);
        let what = "The Plural-Forms header of the catalog cannot be read.";
        assert_eq!(problem.what(), what);
        assert_eq!(problem.detail(), Some("plural is missing (at byte 10)"));
        let means = "gettext would take another form for some counts than the header means.";
        assert_eq!(problem.means(), means);
        assert_eq!(problem.todo(), "Correct the header there.");
    }

    #[test]
    fn an_expression_without_a_value_says_why() {
        let problem = EvaluationError::DivisionByZero.explain(BAD_MESSAGE);
        let what = "The Plural-Forms expression has no value for a count.";
        assert_eq!(problem.what(), what);
        assert_eq!(problem.detail(), Some("the expression divides by zero"));
        assert_eq!(
            problem.means(),
            "gettext shows the first form for that count."
        );
        assert_eq!(problem.todo(), "Correct the expression of the header.");
    }

    #[test]
    fn a_placeholder_that_cannot_be_told_says_where() {
        let error = crate::placeholder::printf("100%").unwrap_err();
        let problem = error.explain(BAD_MESSAGE);
        assert_eq!(problem.code(), BAD_MESSAGE);
        assert_eq!(
            problem.what(),
            "The placeholders of a message cannot be told."
        );
        assert_eq!(
            problem.means(),
            "Its translation cannot be checked against its source, and the program that writes \
             it may write something else than was meant."
        );
        assert_eq!(problem.todo(), "Correct the placeholder there.");
        assert_eq!(
            problem.detail(),
            Some("the placeholder is not closed (at byte 3)")
        );
    }

    #[test]
    fn a_number_and_a_count_that_are_none_say_how_to_write_one() {
        let problem = NotANumber.explain(BAD_MESSAGE);
        assert_eq!(problem.code(), BAD_MESSAGE);
        assert_eq!(problem.what(), "A number could not be read.");
        assert_eq!(problem.means(), "No message is formatted with it.");
        assert_eq!(
            problem.todo(),
            "Write it as a message writes a number, such as 12, -0.5 or 6.02e23, with no more \
             digits than a number holds."
        );
        assert_eq!(
            problem.detail(),
            Some("not a number, or one with too many digits")
        );
        let refused = crate::PluralForms::count("-1").unwrap_err();
        let problem = refused.explain(BAD_MESSAGE);
        assert_eq!(problem.code(), BAD_MESSAGE);
        assert_eq!(problem.what(), "A count could not be read.");
        assert_eq!(problem.means(), "No plural form is chosen by it.");
        assert_eq!(
            problem.todo(),
            "Give a whole number of 0 or more in decimal digits, no larger than 64 bits hold."
        );
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
    }
}
