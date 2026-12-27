//! Why a file was refused.
//!
//! A statement file is somebody's bank account, so an error here says where
//! the reader stopped and never what it found there: a line number, a limit
//! or the name of a column a profile expects, and no cell, name or figure
//! from the file. That is what lets an application put the message on a
//! screen or in a log without reading it first.

use std::io;

use lunarlight_said::Message;

use crate::messages;

/// Why a file could not be read as a statement.
///
/// Every variant has a [`kind`](Error::kind), a `snake_case` name that is
/// the same in every language the engine is written in. The shared vectors
/// expect a failure by that name, and the wording of [`Display`](std::fmt::Display)
/// stays free to improve.
///
/// A `line` is counted from one, in the file as it was handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The input is longer than [`Limits::bytes`](crate::Limits::bytes).
    TooLarge {
        /// The limit, in bytes.
        limit: usize,
    },
    /// One line is longer than [`Limits::line`](crate::Limits::line).
    LineTooLong {
        /// The line that ran past the limit.
        line: usize,
        /// The limit, in bytes.
        limit: usize,
    },
    /// The file has more lines than [`Limits::lines`](crate::Limits::lines).
    TooManyLines {
        /// The limit, in lines.
        limit: usize,
    },
    /// One field, gathered over its continuation lines, is longer than
    /// [`Limits::field`](crate::Limits::field).
    FieldTooLong {
        /// The line the field passed the limit on.
        line: usize,
        /// The limit, in bytes.
        limit: usize,
    },
    /// A row of a CSV has more cells than
    /// [`Limits::cells`](crate::Limits::cells).
    TooManyCells {
        /// The line the row starts on.
        line: usize,
        /// The limit, in cells.
        limit: usize,
    },
    /// A CSV has more cells than
    /// [`Limits::file_cells`](crate::Limits::file_cells), all its rows
    /// together.
    TooManyFileCells {
        /// The limit, in cells.
        limit: usize,
    },
    /// The file holds more entries than
    /// [`Limits::entries`](crate::Limits::entries).
    TooManyEntries {
        /// The limit, in entries.
        limit: usize,
    },
    /// The XML nests deeper than [`Limits::depth`](crate::Limits::depth).
    TooDeep {
        /// The limit, in elements.
        limit: usize,
    },
    /// The stream the input came from failed while it was read.
    Unreadable(io::ErrorKind),
    /// The input is not text in the encoding its format requires.
    NotText,
    /// The XML declares a document type. No statement needs one, and a
    /// document type is where an entity that expands or reaches outside the
    /// file is declared, so the reader stops at the declaration.
    Dtd {
        /// The line the declaration is on.
        line: usize,
    },
    /// The XML refers to an entity XML itself does not define. It is never
    /// looked up.
    Entity {
        /// The line the reference is on.
        line: usize,
    },
    /// The input is not the format it was read as: the signature every file
    /// of that format carries is missing.
    NotThisFormat,
    /// The file is the format, and a part of it is not shaped as the format
    /// requires.
    Malformed {
        /// The line the reader stopped on.
        line: usize,
    },
    /// The totals a file states of itself are not those of its records, so
    /// a part of it was lost or changed on the way.
    BadTotal {
        /// The line the totals are on.
        line: usize,
    },
    /// An amount is not a number in the notation its format writes.
    BadAmount {
        /// The line the amount is on.
        line: usize,
    },
    /// An amount is a number, and it is larger than
    /// [`Money::MOST_MINOR`](crate::Money::MOST_MINOR).
    AmountOutOfRange {
        /// The line the amount is on.
        line: usize,
    },
    /// A date is not a day of the calendar, or is not written as its format
    /// writes one.
    BadDate {
        /// The line the date is on.
        line: usize,
    },
    /// A currency is not three letters.
    BadCurrency {
        /// The line the currency is on.
        line: usize,
    },
    /// What says whether money came in or went out is neither.
    BadDirection {
        /// The line the indicator is on.
        line: usize,
    },
    /// An entry arrived before the file named the account it belongs to.
    NoAccount {
        /// The line of the entry.
        line: usize,
    },
    /// An entry arrived before the file said which currency it is in.
    NoCurrency {
        /// The line of the entry.
        line: usize,
    },
    /// An entry states no day at all.
    NoDate {
        /// The line of the entry.
        line: usize,
    },
    /// The header does not name a column the profile reads.
    MissingColumn {
        /// The column, as the profile spells it. It is never a cell of the
        /// file.
        name: String,
    },
    /// The header names one column twice, so a cell could belong to either.
    DuplicateColumn,
    /// A row has more or fewer cells than the header names. One unescaped
    /// delimiter shifts every column after it, so the row is refused rather
    /// than read through.
    RaggedRow {
        /// The line the row starts on.
        line: usize,
    },
    /// A PayPal row is of an event the language profile does not know.
    UnknownEvent {
        /// The line the row starts on.
        line: usize,
    },
    /// The header of a PayPal export matches no language profile.
    UnsupportedLanguage,
}

impl Error {
    /// The name of this failure, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::LineTooLong { .. } => "line_too_long",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::FieldTooLong { .. } => "field_too_long",
            Self::TooManyCells { .. } => "too_many_cells",
            Self::TooManyFileCells { .. } => "too_many_file_cells",
            Self::TooManyEntries { .. } => "too_many_entries",
            Self::TooDeep { .. } => "too_deep",
            Self::Unreadable(_) => "unreadable",
            Self::NotText => "not_text",
            Self::Dtd { .. } => "dtd",
            Self::Entity { .. } => "entity",
            Self::NotThisFormat => "not_this_format",
            Self::Malformed { .. } => "malformed",
            Self::BadTotal { .. } => "bad_total",
            Self::BadAmount { .. } => "bad_amount",
            Self::AmountOutOfRange { .. } => "amount_out_of_range",
            Self::BadDate { .. } => "bad_date",
            Self::BadCurrency { .. } => "bad_currency",
            Self::BadDirection { .. } => "bad_direction",
            Self::NoAccount { .. } => "no_account",
            Self::NoCurrency { .. } => "no_currency",
            Self::NoDate { .. } => "no_date",
            Self::MissingColumn { .. } => "missing_column",
            Self::DuplicateColumn => "duplicate_column",
            Self::RaggedRow { .. } => "ragged_row",
            Self::UnknownEvent { .. } => "unknown_event",
            Self::UnsupportedLanguage => "unsupported_language",
        }
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        match self {
            Self::TooLarge { limit } => messages::kind_too_large(*limit),
            Self::LineTooLong { line, limit } => messages::kind_line_too_long(*line, *limit),
            Self::TooManyLines { limit } => messages::kind_too_many_lines(*limit),
            Self::FieldTooLong { line, limit } => messages::kind_field_too_long(*line, *limit),
            Self::TooManyCells { line, limit } => messages::kind_too_many_cells(*line, *limit),
            Self::TooManyFileCells { limit } => messages::kind_too_many_file_cells(*limit),
            Self::TooManyEntries { limit } => messages::kind_too_many_entries(*limit),
            Self::TooDeep { limit } => messages::kind_too_deep(*limit),
            Self::Unreadable(kind) => messages::kind_unreadable(&kind.to_string()).into_owned(),
            Self::NotText => messages::kind_not_text(),
            Self::Dtd { line } => messages::kind_dtd(*line),
            Self::Entity { line } => messages::kind_entity(*line),
            Self::NotThisFormat => messages::kind_not_this_format(),
            Self::Malformed { line } => messages::kind_malformed(*line),
            Self::BadTotal { line } => messages::kind_bad_total(*line),
            Self::BadAmount { line } => messages::kind_bad_amount(*line),
            Self::AmountOutOfRange { line } => messages::kind_amount_out_of_range(*line),
            Self::BadDate { line } => messages::kind_bad_date(*line),
            Self::BadCurrency { line } => messages::kind_bad_currency(*line),
            Self::BadDirection { line } => messages::kind_bad_direction(*line),
            Self::NoAccount { line } => messages::kind_no_account(*line),
            Self::NoCurrency { line } => messages::kind_no_currency(*line),
            Self::NoDate { line } => messages::kind_no_date(*line),
            Self::MissingColumn { name } => messages::kind_missing_column(name),
            Self::DuplicateColumn => messages::kind_duplicate_column(),
            Self::RaggedRow { line } => messages::kind_ragged_row(*line),
            Self::UnknownEvent { line } => messages::kind_unknown_event(*line),
            Self::UnsupportedLanguage => messages::kind_unsupported_language(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

/// What is wrong with one value, before the reader that holds the line
/// number turns it into an [`Error`].
///
/// The parsers of amounts and dates are handed a cell and know
/// nothing of where it stood, so they answer with a flaw and the reader says
/// where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flaw {
    /// Not a number in the expected notation.
    Amount,
    /// A number past [`Money::MOST_MINOR`](crate::Money::MOST_MINOR).
    OutOfRange,
    /// Not a day of the calendar.
    Date,
}

impl Flaw {
    /// The error for this flaw on `line`.
    pub(crate) const fn at(self, line: usize) -> Error {
        match self {
            Self::Amount => Error::BadAmount { line },
            Self::OutOfRange => Error::AmountOutOfRange { line },
            Self::Date => Error::BadDate { line },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Case = (Error, &'static str, &'static str);

    #[test]
    fn a_limit_of_one_is_said_in_the_singular() {
        let ones: [Case; 8] = [
            (
                Error::TooLarge { limit: 1 },
                "too_large",
                "the file is larger than 1 byte",
            ),
            (
                Error::LineTooLong { line: 3, limit: 1 },
                "line_too_long",
                "line 3 is longer than 1 byte",
            ),
            (
                Error::TooManyLines { limit: 1 },
                "too_many_lines",
                "the file has more than 1 line",
            ),
            (
                Error::FieldTooLong { line: 3, limit: 1 },
                "field_too_long",
                "the field ending on line 3 is longer than 1 byte",
            ),
            (
                Error::TooManyCells { line: 3, limit: 1 },
                "too_many_cells",
                "the row on line 3 has more than 1 cell",
            ),
            (
                Error::TooManyFileCells { limit: 1 },
                "too_many_file_cells",
                "the file has more than 1 cell",
            ),
            (
                Error::TooManyEntries { limit: 1 },
                "too_many_entries",
                "the file holds more than 1 entry",
            ),
            (
                Error::TooDeep { limit: 1 },
                "too_deep",
                "the XML nests deeper than 1 element",
            ),
        ];
        for (error, kind, sentence) in ones {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), sentence);
        }
    }

    fn of_the_input() -> Vec<Case> {
        vec![
            (
                Error::TooLarge { limit: 9 },
                "too_large",
                "the file is larger than 9 bytes",
            ),
            (
                Error::LineTooLong { line: 3, limit: 9 },
                "line_too_long",
                "line 3 is longer than 9 bytes",
            ),
            (
                Error::TooManyLines { limit: 9 },
                "too_many_lines",
                "the file has more than 9 lines",
            ),
            (
                Error::FieldTooLong { line: 3, limit: 9 },
                "field_too_long",
                "the field ending on line 3 is longer than 9 bytes",
            ),
            (
                Error::TooManyCells { line: 3, limit: 9 },
                "too_many_cells",
                "the row on line 3 has more than 9 cells",
            ),
            (
                Error::TooManyFileCells { limit: 9 },
                "too_many_file_cells",
                "the file has more than 9 cells",
            ),
            (
                Error::TooManyEntries { limit: 9 },
                "too_many_entries",
                "the file holds more than 9 entries",
            ),
            (
                Error::TooDeep { limit: 9 },
                "too_deep",
                "the XML nests deeper than 9 elements",
            ),
            (
                Error::Unreadable(io::ErrorKind::TimedOut),
                "unreadable",
                "the file could not be read (timed out)",
            ),
            (
                Error::NotText,
                "not_text",
                "the file is not text in the encoding its format uses",
            ),
            (
                Error::Dtd { line: 3 },
                "dtd",
                "line 3 declares a document type",
            ),
            (
                Error::Entity { line: 3 },
                "entity",
                "line 3 refers to an entity XML does not define",
            ),
            (
                Error::NotThisFormat,
                "not_this_format",
                "the file is not the format it was read as",
            ),
        ]
    }

    fn of_a_value() -> Vec<Case> {
        vec![
            (
                Error::Malformed { line: 3 },
                "malformed",
                "line 3 is not shaped as the format requires",
            ),
            (
                Error::BadTotal { line: 3 },
                "bad_total",
                "the totals on line 3 are not those of the records before it",
            ),
            (
                Error::BadAmount { line: 3 },
                "bad_amount",
                "the amount on line 3 is not a number",
            ),
            (
                Error::AmountOutOfRange { line: 3 },
                "amount_out_of_range",
                "the amount on line 3 is too large",
            ),
            (
                Error::BadDate { line: 3 },
                "bad_date",
                "the date on line 3 is not a day",
            ),
            (
                Error::BadCurrency { line: 3 },
                "bad_currency",
                "the currency on line 3 is not three letters",
            ),
            (
                Error::BadDirection { line: 3 },
                "bad_direction",
                "line 3 does not say whether the money came in or went out",
            ),
            (
                Error::NoAccount { line: 3 },
                "no_account",
                "the entry on line 3 comes before any account is named",
            ),
            (
                Error::NoCurrency { line: 3 },
                "no_currency",
                "the entry on line 3 comes before any currency is stated",
            ),
            (
                Error::NoDate { line: 3 },
                "no_date",
                "the entry on line 3 states no day",
            ),
            (
                Error::MissingColumn {
                    name: "Datum".to_owned(),
                },
                "missing_column",
                "the header has no `Datum` column",
            ),
            (
                Error::DuplicateColumn,
                "duplicate_column",
                "the header names a column twice",
            ),
            (
                Error::RaggedRow { line: 3 },
                "ragged_row",
                "the row on line 3 is not as wide as the header",
            ),
            (
                Error::UnknownEvent { line: 3 },
                "unknown_event",
                "the row on line 3 is of an event the profile does not know",
            ),
            (
                Error::UnsupportedLanguage,
                "unsupported_language",
                "the header matches no language the reader has a profile for",
            ),
        ]
    }

    fn every() -> Vec<Case> {
        of_the_input().into_iter().chain(of_a_value()).collect()
    }

    #[test]
    fn every_error_has_its_own_kind_and_a_sentence_without_the_files_content() {
        let mut kinds = Vec::new();
        for (error, kind, sentence) in every() {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), sentence);
            let id = format!("statement.kind.{kind}");
            assert_eq!(lunarlight_said::Says::said(&error).id(), id);
            kinds.push(kind);
        }
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), every().len());
    }

    #[test]
    fn an_error_is_a_standard_error() {
        let error: Box<dyn std::error::Error> = Box::new(Error::NotText);
        assert_eq!(error.to_string(), Error::NotText.to_string());
    }

    #[test]
    fn a_flaw_becomes_the_error_of_its_kind_on_the_line_it_was_found() {
        assert_eq!(Flaw::Amount.at(4), Error::BadAmount { line: 4 });
        assert_eq!(Flaw::OutOfRange.at(5), Error::AmountOutOfRange { line: 5 });
        assert_eq!(Flaw::Date.at(6), Error::BadDate { line: 6 });
    }
}
