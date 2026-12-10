//! A file that was refused, and a statement that does not add up,
//! explained to whoever handed the file over.

use lunarlight_problem::{Code, Explain, Problem};

use crate::check::Unbalanced;
use crate::error::Error;
use crate::format::NoSuchFormat;
use crate::limit::{NoSuchLimit, NotALimit, YearOutOfReach};

/// What to do about a file that is larger than a limit.
const SHORTER: &str =
    "Export a shorter period, or raise the limit if a file of this size is expected.";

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
            | Self::TooManyCells { .. }
            | Self::TooManyFileCells { .. }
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

/// What it means that what a reader is made with was refused: it is not
/// made, so no file is read with it.
const UNMADE: &str = "No reader is made with it, so no file is read.";

/// A format is named by whoever asks for a file to be read, as a binding
/// hands its name over.
impl Explain for NoSuchFormat {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "There is no reader of the statement format named.",
            UNMADE,
            "Name one of the formats this application reads.",
        )
        .with_detail(&self.to_string())
    }
}

/// A limit is named as its field is, and the names are few.
impl Explain for NoSuchLimit {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "There is no limit of a statement reader by the name given.",
            UNMADE,
            "Name one of the limits: bytes, line, lines, field, entries or depth.",
        )
        .with_detail(&self.to_string())
    }
}

/// A limit is a count, so nothing but a whole number holds one.
impl Explain for NotALimit {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A limit of a statement reader is not a whole number.",
            UNMADE,
            "Give it as a whole number of zero or more.",
        )
        .with_detail(&self.to_string())
    }
}

/// The year a statement's short dates are read in is held in the 16 bits
/// a date's year has.
impl Explain for YearOutOfReach {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The year a statement is read in is out of reach.",
            UNMADE,
            "Give a year from -32768 to 32767.",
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
            (Error::TooManyCells { line, limit }, SHORTER),
            (Error::TooManyFileCells { limit }, SHORTER),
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

    #[test]
    fn what_a_reader_is_made_with_says_what_it_takes() {
        let format = "pdf".parse::<crate::Format>().unwrap_err();
        let no_such = crate::Limits::default().set("pages", 1).unwrap_err();
        let limit = crate::Limits::limit(Some(-1)).unwrap_err();
        let year = crate::Options::in_given_year(Some(40_000)).unwrap_err();
        for (problem, what, todo, detail) in [
            (
                format.explain(REFUSED),
                "There is no reader of the statement format named.",
                "Name one of the formats this application reads.",
                "there is no format \"pdf\"",
            ),
            (
                no_such.explain(REFUSED),
                "There is no limit of a statement reader by the name given.",
                "Name one of the limits: bytes, line, lines, field, entries or depth.",
                "there is no limit \"pages\"",
            ),
            (
                limit.explain(REFUSED),
                "A limit of a statement reader is not a whole number.",
                "Give it as a whole number of zero or more.",
                "a limit is a whole number of zero or more",
            ),
            (
                year.explain(REFUSED),
                "The year a statement is read in is out of reach.",
                "Give a year from -32768 to 32767.",
                "the year is outside what a reader reads",
            ),
        ] {
            assert_eq!(problem.code(), REFUSED, "{what}");
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), UNMADE, "{what}");
            assert_eq!(problem.todo(), todo, "{what}");
            assert_eq!(problem.detail(), Some(detail), "{what}");
        }
    }
}
