//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.kind.too_large`
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("csv.kind.too_large", "the file is larger than is read")
}

/// CSV is a table written as text: a row on each line, its cells split by commas. An encoding is a way to write characters as bytes.
///
/// `csv.kind.not_text`
pub(crate) const fn kind_not_text() -> Message<'static> {
    Message::plain("csv.kind.not_text", "a byte is not text in an encoding that is read")
}

/// CSV is a table written as text: a row on each line, its cells split by commas. A cell that holds a comma stands between quotes.
///
/// `csv.kind.unclosed`
pub(crate) const fn kind_unclosed() -> Message<'static> {
    Message::plain("csv.kind.unclosed", "a quoted cell has no closing quote")
}

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.kind.too_many_rows`
pub(crate) const fn kind_too_many_rows() -> Message<'static> {
    Message::plain("csv.kind.too_many_rows", "the file has more rows than are read")
}

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.kind.row_too_long`
pub(crate) const fn kind_row_too_long() -> Message<'static> {
    Message::plain("csv.kind.row_too_long", "a row is longer than is read")
}

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.kind.too_many_cells`
pub(crate) const fn kind_too_many_cells() -> Message<'static> {
    Message::plain("csv.kind.too_many_cells", "a row has more cells than are read")
}

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.kind.too_many_file_cells`
pub(crate) const fn kind_too_many_file_cells() -> Message<'static> {
    Message::plain("csv.kind.too_many_file_cells", "the file has more cells than are read")
}

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.kind.cell_too_long`
pub(crate) const fn kind_cell_too_long() -> Message<'static> {
    Message::plain("csv.kind.cell_too_long", "a cell is longer than is read")
}

/// What is one of the messages under `kind`. The bytes are those of the file, counted from 0.
///
/// `csv.part.at`
pub(crate) fn part_at(what: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{what}, at byte {at}");
    Message::new("csv.part.at", english)
        .public("what", what.said())
        .public("at", at)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `csv.part.bytes`
pub(crate) fn part_bytes(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("csv.part.bytes", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `csv.part.rows`
pub(crate) fn part_rows(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} row")
    } else {
        format!("{what}, which is {most} rows")
    };
    Message::new("csv.part.rows", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `csv.part.cells`
pub(crate) fn part_cells(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} cell")
    } else {
        format!("{what}, which is {most} cells")
    };
    Message::new("csv.part.cells", english)
        .public("what", what.said())
        .public("most", most)
}

/// CSV is a table written as text: a row on each line, its cells split by commas.
///
/// `csv.explained.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("csv.explained.what", "The CSV file cannot be read.")
}

/// UTF-8 is the name of an encoding, which a program asks for when it saves a file.
///
/// `csv.explained.todo.not_text`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_not_text() -> Sentence<'static> {
    Sentence::plain("csv.explained.todo.not_text", "Save the file as UTF-8, and send it again.")
}
