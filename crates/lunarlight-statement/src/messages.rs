//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.too_large`
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file is larger than {limit} byte")
    } else {
        format!("the file is larger than {limit} bytes")
    };
    Message::new("statement.kind.too_large", english)
        .public("limit", limit)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.line_too_long`
pub(crate) fn kind_line_too_long(line: impl Into<Whole>, limit: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("line {line} is longer than {limit} byte")
    } else {
        format!("line {line} is longer than {limit} bytes")
    };
    Message::new("statement.kind.line_too_long", english)
        .public("line", line)
        .public("limit", limit)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.too_many_lines`
pub(crate) fn kind_too_many_lines(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file has more than {limit} line")
    } else {
        format!("the file has more than {limit} lines")
    };
    Message::new("statement.kind.too_many_lines", english)
        .public("limit", limit)
}

/// The file is a bank's export of what came into and went out of an account. A field is one value in it.
///
/// `statement.kind.field_too_long`
pub(crate) fn kind_field_too_long(line: impl Into<Whole>, limit: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the field ending on line {line} is longer than {limit} byte")
    } else {
        format!("the field ending on line {line} is longer than {limit} bytes")
    };
    Message::new("statement.kind.field_too_long", english)
        .public("line", line)
        .public("limit", limit)
}

/// The file is a table, a row on each line, and the header names its columns.
///
/// `statement.kind.too_many_cells`
pub(crate) fn kind_too_many_cells(line: impl Into<Whole>, limit: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the row on line {line} has more than {limit} cell")
    } else {
        format!("the row on line {line} has more than {limit} cells")
    };
    Message::new("statement.kind.too_many_cells", english)
        .public("line", line)
        .public("limit", limit)
}

/// The file is a table, a row on each line, and the header names its columns.
///
/// `statement.kind.too_many_file_cells`
pub(crate) fn kind_too_many_file_cells(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file has more than {limit} cell")
    } else {
        format!("the file has more than {limit} cells")
    };
    Message::new("statement.kind.too_many_file_cells", english)
        .public("limit", limit)
}

/// An entry is one payment to or from the account.
///
/// `statement.kind.too_many_entries`
pub(crate) fn kind_too_many_entries(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file holds more than {limit} entry")
    } else {
        format!("the file holds more than {limit} entries")
    };
    Message::new("statement.kind.too_many_entries", english)
        .public("limit", limit)
}

/// XML is a way to write a document with tags. One element may be in another.
///
/// `statement.kind.too_deep`
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the XML nests deeper than {limit} element")
    } else {
        format!("the XML nests deeper than {limit} elements")
    };
    Message::new("statement.kind.too_deep", english)
        .public("limit", limit)
}

/// The file is a bank's export of what came into and went out of an account. The reason is what the system said, in English.
///
/// `statement.kind.unreadable`
pub(crate) fn kind_unreadable(reason: &str) -> Message<'_> {
    let english = format!("the file could not be read ({reason})");
    Message::new("statement.kind.unreadable", english)
        .private("reason", reason)
}

/// The file is a bank's export of what came into and went out of an account. An encoding is a way to write characters as bytes.
///
/// `statement.kind.not_text`
pub(crate) const fn kind_not_text() -> Message<'static> {
    Message::plain("statement.kind.not_text", "the file is not text in the encoding its format uses")
}

/// XML is a way to write a document with tags. A document type is a part of a file that describes the rest.
///
/// `statement.kind.dtd`
pub(crate) fn kind_dtd(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("line {line} declares a document type");
    Message::new("statement.kind.dtd", english)
        .public("line", line)
}

/// XML is a way to write a document with tags. An entity is a name that stands for a character.
///
/// `statement.kind.entity`
pub(crate) fn kind_entity(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("line {line} refers to an entity XML does not define");
    Message::new("statement.kind.entity", english)
        .public("line", line)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.not_this_format`
pub(crate) const fn kind_not_this_format() -> Message<'static> {
    Message::plain("statement.kind.not_this_format", "the file is not the format it was read as")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.malformed`
pub(crate) fn kind_malformed(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("line {line} is not shaped as the format requires");
    Message::new("statement.kind.malformed", english)
        .public("line", line)
}

/// The file is a bank's export of what came into and went out of an account. A total counts or adds up the lines before it.
///
/// `statement.kind.bad_total`
pub(crate) fn kind_bad_total(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the totals on line {line} are not those of the records before it");
    Message::new("statement.kind.bad_total", english)
        .public("line", line)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.bad_amount`
pub(crate) fn kind_bad_amount(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the amount on line {line} is not a number");
    Message::new("statement.kind.bad_amount", english)
        .public("line", line)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.amount_out_of_range`
pub(crate) fn kind_amount_out_of_range(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the amount on line {line} is too large");
    Message::new("statement.kind.amount_out_of_range", english)
        .public("line", line)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.bad_date`
pub(crate) fn kind_bad_date(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the date on line {line} is not a day");
    Message::new("statement.kind.bad_date", english)
        .public("line", line)
}

/// A currency is written as three letters, such as EUR.
///
/// `statement.kind.bad_currency`
pub(crate) fn kind_bad_currency(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the currency on line {line} is not three letters");
    Message::new("statement.kind.bad_currency", english)
        .public("line", line)
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.kind.bad_direction`
pub(crate) fn kind_bad_direction(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("line {line} does not say whether the money came in or went out");
    Message::new("statement.kind.bad_direction", english)
        .public("line", line)
}

/// An entry is one payment to or from the account.
///
/// `statement.kind.no_account`
pub(crate) fn kind_no_account(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the entry on line {line} comes before any account is named");
    Message::new("statement.kind.no_account", english)
        .public("line", line)
}

/// An entry is one payment to or from the account. A currency is such as EUR.
///
/// `statement.kind.no_currency`
pub(crate) fn kind_no_currency(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the entry on line {line} comes before any currency is stated");
    Message::new("statement.kind.no_currency", english)
        .public("line", line)
}

/// An entry is one payment to or from the account.
///
/// `statement.kind.no_date`
pub(crate) fn kind_no_date(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the entry on line {line} states no day");
    Message::new("statement.kind.no_date", english)
        .public("line", line)
}

/// The file is a table, a row on each line, and the header names its columns.
///
/// `statement.kind.missing_column`
pub(crate) fn kind_missing_column(name: &str) -> Message<'_> {
    let english = format!("the header has no `{name}` column");
    Message::new("statement.kind.missing_column", english)
        .public("name", name)
}

/// The file is a table, a row on each line, and the header names its columns.
///
/// `statement.kind.duplicate_column`
pub(crate) const fn kind_duplicate_column() -> Message<'static> {
    Message::plain("statement.kind.duplicate_column", "the header names a column twice")
}

/// The file is a table, a row on each line, and the header names its columns.
///
/// `statement.kind.ragged_row`
pub(crate) fn kind_ragged_row(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the row on line {line} is not as wide as the header");
    Message::new("statement.kind.ragged_row", english)
        .public("line", line)
}

/// The file is a table, a row on each line, and the header names its columns. The event says what the row is, such as a payment or a refund.
///
/// `statement.kind.unknown_event`
pub(crate) fn kind_unknown_event(line: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let english = format!("the row on line {line} is of an event the profile does not know");
    Message::new("statement.kind.unknown_event", english)
        .public("line", line)
}

/// The file is a table, a row on each line, and the header names its columns. The columns are named in the language of the account.
///
/// `statement.kind.unsupported_language`
pub(crate) const fn kind_unsupported_language() -> Message<'static> {
    Message::plain("statement.kind.unsupported_language", "the header matches no language the reader has a profile for")
}

/// The opening balance and the entries give the closing balance. The currency is three letters, such as EUR.
///
/// `statement.unbalanced`
pub(crate) fn unbalanced(difference: impl Into<Whole>, currency: &str) -> Message<'_> {
    let difference: Whole = difference.into();
    let english = format!("the statement closes {difference} minor units of {currency} away from its opening balance and entries");
    Message::new("statement.unbalanced", english)
        .private("difference", difference)
        .public("currency", currency)
}

/// A program that reads such files is written with it; nobody who uses the program sees it. The name is the one that was given.
///
/// `statement.unmade.no_such_format`
pub(crate) fn unmade_no_such_format(name: &str) -> Message<'_> {
    let english = format!("there is no format {name:?}");
    Message::new("statement.unmade.no_such_format", english)
        .private("name", name)
}

/// A program that reads such files is written with it; nobody who uses the program sees it. The first name is the one that was given, and the second one there is.
///
/// `statement.unmade.no_such_format_meant`
pub(crate) fn unmade_no_such_format_meant<'m>(name: &'m str, meant: &'m str) -> Message<'m> {
    let english = format!("there is no format {name:?}; did you mean {meant:?}?");
    Message::new("statement.unmade.no_such_format_meant", english)
        .private("name", name)
        .public("meant", meant)
}

/// A program that reads such files is written with it; nobody who uses the program sees it. The name is the one that was given.
///
/// `statement.unmade.no_such_limit`
pub(crate) fn unmade_no_such_limit(name: &str) -> Message<'_> {
    let english = format!("there is no limit {name:?}");
    Message::new("statement.unmade.no_such_limit", english)
        .private("name", name)
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.unmade.not_a_limit`
pub(crate) const fn unmade_not_a_limit() -> Message<'static> {
    Message::plain("statement.unmade.not_a_limit", "a limit is a whole number of zero or more")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.unmade.year_out_of_reach`
pub(crate) const fn unmade_year_out_of_reach() -> Message<'static> {
    Message::plain("statement.unmade.year_out_of_reach", "the year is outside what a reader reads")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.explained.unread.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.what", "The statement file could not be read.")
}

/// To book an entry is to write it into the accounts.
///
/// `statement.explained.unread.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_means() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.means", "Nothing of it was read, so nothing of it was booked.")
}

/// A period is such as a month. The limit is one of the application.
///
/// `statement.explained.unread.shorter`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_shorter() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.shorter", "Export a shorter period, or raise the limit if a file of this size is expected.")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.explained.unread.which`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_which() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.which", "Check which export of the bank this file is, and read it as that.")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.explained.unread.again`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_again() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.again", "Export the file from the bank again, and report the line if it is refused again.")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.explained.unread.retry`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_retry() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.retry", "Try again, and check where the file is kept if it fails again.")
}

/// A program that opens and saves the file may change it.
///
/// `statement.explained.unread.as_written`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_as_written() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.as_written", "Hand the file over as the bank wrote it, without opening and saving it.")
}

/// XML is a way to write a document with tags. A document type and an entity are parts of it that a bank does not write.
///
/// `statement.explained.unread.undeclared`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_undeclared() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.undeclared", "Export the file from the bank again. A statement declares no document type and no entity of its own.")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.explained.unread.changed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_changed() -> Sentence<'static> {
    Sentence::plain("statement.explained.unread.changed", "Download the file from the bank again. A part of it was lost or changed on the way.")
}

/// The file is a bank's export of what came into and went out of an account.
///
/// `statement.explained.unbalanced.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unbalanced_what() -> Sentence<'static> {
    Sentence::plain("statement.explained.unbalanced.what", "A statement does not add up.")
}

/// An entry is one payment to or from the account.
///
/// `statement.explained.unbalanced.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unbalanced_means() -> Sentence<'static> {
    Sentence::plain("statement.explained.unbalanced.means", "Its opening balance and its entries do not give its closing balance, so an entry is missing or is there twice.")
}

/// To book a statement is to write it into the accounts.
///
/// `statement.explained.unbalanced.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unbalanced_todo() -> Sentence<'static> {
    Sentence::plain("statement.explained.unbalanced.todo", "Download the statement again, and compare it with the bank's own before it is booked.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_means() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.means", "No reader is made with it, so no file is read.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.format.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_format_what() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.format.what", "There is no reader of the statement format named.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.format.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_format_todo() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.format.todo", "Name one of the formats this application reads.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.limit.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_limit_what() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.limit.what", "There is no limit of a statement reader by the name given.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it. The names after the colon are written so in a program and stay as they are.
///
/// `statement.explained.unmade.limit.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_limit_todo() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.limit.todo", "Name one of the limits: bytes, line, lines, field, entries or depth.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.number.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_number_what() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.number.what", "A limit of a statement reader is not a whole number.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.number.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_number_todo() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.number.todo", "Give it as a whole number of zero or more.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.year.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_year_what() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.year.what", "The year a statement is read in is out of reach.")
}

/// A program that reads such files is written with it; nobody who uses the program sees it.
///
/// `statement.explained.unmade.year.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade_year_todo() -> Sentence<'static> {
    Sentence::plain("statement.explained.unmade.year.todo", "Give a year from -32768 to 32767.")
}
