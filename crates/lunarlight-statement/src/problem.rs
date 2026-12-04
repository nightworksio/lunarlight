//! A file that was refused, and a statement that does not add up,
//! explained to whoever handed the file over.

use lunarlight_problem::{Code, Explain, Problem};

use crate::check::Unbalanced;
use crate::error::Error;

/// What to do about a file that is larger than a ceiling.
const SHORTER: &str =
    "Export a shorter period, or raise the ceiling if a file of this size is expected.";

/// What to do about a file that is not what it was read as.
const WHICH: &str = "Check which export of the bank this file is, and read it as that.";

/// What to do about a file that is the format and is not written as the
/// format requires.
const AGAIN: &str =
    "Export the file from the bank again, and report the line if it is refused again.";

/// The explanation carries the line or the limit and never a cell of the
/// file, as the error itself does, so it may be shown and logged as it is.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLarge { .. }
            | Self::LineTooLong { .. }
            | Self::TooManyLines { .. }
            | Self::FieldTooLong { .. }
            | Self::TooManyEntries { .. }
            | Self::TooDeep { .. } => SHORTER,
            Self::Unreadable(_) => "Try again, and check where the file is kept if it fails again.",
            Self::NotText => {
                "Hand the file over as the bank wrote it, without opening and saving it."
            }
            Self::Dtd { .. } | Self::Entity { .. } => {
                "Export the file from the bank again. A statement declares no document type and no entity of its own."
            }
            Self::NotThisFormat
            | Self::UnsupportedLanguage
            | Self::MissingColumn { .. }
            | Self::DuplicateColumn => WHICH,
            Self::BadTotal { .. } => {
                "Download the file from the bank again. A part of it was lost or changed on the way."
            }
            _ => AGAIN,
        };
        Problem::new(
            code,
            "The statement file could not be read.",
            "Nothing of it was read, so nothing of it was booked.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// A statement that contradicts itself was read whole, so this says what
/// the contradiction means for its entries.
impl Explain for Unbalanced {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A statement does not add up.",
            "Its opening balance and its entries do not give its closing balance, so an entry is missing or is there twice.",
            "Download the statement again, and compare it with the bank's own before it is booked.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::money::{Currency, Money};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 422, title: "Statement refused", docs: "Export it again." },
        UNBALANCED = "ACME-2" { status: 422, title: "Statement unbalanced", docs: "Compare it." }
    }

    #[test]
    fn a_refused_file_says_what_to_do_about_it_and_where_it_stopped() {
        let line = 3;
        let limit = 9;
        let name = "Datum".to_owned();
        let all = [
            (Error::TooLarge { limit }, SHORTER),
            (Error::LineTooLong { line, limit }, SHORTER),
            (Error::TooManyLines { limit }, SHORTER),
            (Error::FieldTooLong { line, limit }, SHORTER),
            (Error::TooManyEntries { limit }, SHORTER),
            (Error::TooDeep { limit }, SHORTER),
            (Error::Unreadable(io::ErrorKind::TimedOut), "Try again, and"),
            (Error::NotText, "as the bank wrote it"),
            (Error::Dtd { line }, "no document type"),
            (Error::Entity { line }, "no document type"),
            (Error::NotThisFormat, WHICH),
            (Error::UnsupportedLanguage, WHICH),
            (Error::MissingColumn { name }, WHICH),
            (Error::DuplicateColumn, WHICH),
            (Error::BadTotal { line }, "lost or changed on the way"),
            (Error::Malformed { line }, AGAIN),
            (Error::BadAmount { line }, AGAIN),
            (Error::AmountOutOfRange { line }, AGAIN),
            (Error::BadDate { line }, AGAIN),
            (Error::BadCurrency { line }, AGAIN),
            (Error::BadDirection { line }, AGAIN),
            (Error::NoAccount { line }, AGAIN),
            (Error::NoCurrency { line }, AGAIN),
            (Error::NoDate { line }, AGAIN),
            (Error::RaggedRow { line }, AGAIN),
            (Error::UnknownEvent { line }, AGAIN),
        ];
        for (error, said) in all {
            let problem = error.explain(REFUSED);
            assert_eq!(problem.code(), REFUSED);
            assert_eq!(problem.what(), "The statement file could not be read.");
            assert_eq!(
                problem.means(),
                "Nothing of it was read, so nothing of it was booked."
            );
            assert!(problem.todo().contains(said), "{problem:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_statement_that_does_not_add_up_says_what_that_means() {
        let difference = Money::new(-50, Currency::EUR).unwrap();
        let unbalanced = Unbalanced { difference };
        let problem = unbalanced.explain(UNBALANCED);
        assert_eq!(problem.code(), UNBALANCED);
        assert_eq!(problem.what(), "A statement does not add up.");
        assert!(
            problem
                .means()
                .contains("an entry is missing or is there twice")
        );
        assert!(problem.todo().contains("compare it with the bank's own"));
        assert_eq!(problem.detail(), Some(unbalanced.to_string().as_str()));
    }
}
