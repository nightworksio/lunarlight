//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Sentence, Whole};

/// The text is one a program reads or shows, and a place in it is a byte, a line or a column.
pub(crate) fn place_past_end(offset: impl Into<Whole>, length: impl Into<Whole>) -> Sentence<'static> {
    let offset: Whole = offset.into();
    let length: Whole = length.into();
    let english = if length.get() == 1 {
        format!("byte {offset} is past the end of a text of 1 byte")
    } else {
        format!("byte {offset} is past the end of a text of {length} bytes")
    };
    Sentence::new("lines.place.past_end", english)
        .public("offset", offset)
        .public("length", length)
}

/// The text is one a program reads or shows, and a place in it is a byte, a line or a column.
pub(crate) fn place_inside_character(start: impl Into<Whole>) -> Sentence<'static> {
    let start: Whole = start.into();
    let english = format!("the place is inside the character at byte {start}");
    Sentence::new("lines.place.inside_character", english)
        .public("start", start)
}

/// The text is one a program reads or shows, and a place in it is a byte, a line or a column.
pub(crate) fn place_no_line(line: impl Into<Whole>, lines: impl Into<Whole>) -> Sentence<'static> {
    let line: Whole = line.into();
    let lines: Whole = lines.into();
    let english = format!("the text has no line {line}, only {lines}");
    Sentence::new("lines.place.no_line", english)
        .public("line", line)
        .public("lines", lines)
}

/// The text is one a program reads or shows, and a place in it is a byte, a line or a column.
pub(crate) fn place_no_column(line: impl Into<Whole>, column: impl Into<Whole>) -> Sentence<'static> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line} has no column {column}");
    Sentence::new("lines.place.no_column", english)
        .public("line", line)
        .public("column", column)
}

/// The text is one a program reads or shows, and a range of it is the bytes from one place to another, each range taken after the one before it.
pub(crate) fn place_out_of_order(start: impl Into<Whole>, after: impl Into<Whole>) -> Sentence<'static> {
    let start: Whole = start.into();
    let after: Whole = after.into();
    let english = format!("byte {start} comes before byte {after}, which it follows");
    Sentence::new("lines.place.out_of_order", english)
        .public("start", start)
        .public("after", after)
}

/// The bytes are of a file or a message that is read as text.
pub(crate) fn decode_too_large(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("there is more than 1 byte, which is more than is read")
    } else {
        format!("there are more than {most} bytes, which is more than is read")
    };
    Sentence::new("lines.decode.too_large", english)
        .public("most", most)
}

/// The bytes are of a file or a message that is read as text. UTF-8 is the name of an encoding and stays as it is.
pub(crate) fn decode_not_utf8(at: impl Into<Whole>) -> Sentence<'static> {
    let at: Whole = at.into();
    let english = format!("byte {at} is not UTF-8");
    Sentence::new("lines.decode.not_utf8", english)
        .public("at", at)
}

/// The bytes are of a file or a message that is read as text. UTF-16 is an encoding that writes some characters as a pair of halves, a surrogate pair.
pub(crate) fn decode_lone_surrogate(at: impl Into<Whole>) -> Sentence<'static> {
    let at: Whole = at.into();
    let english = format!("the UTF-16 code unit at byte {at} is half of a surrogate pair without its other half");
    Sentence::new("lines.decode.lone_surrogate", english)
        .public("at", at)
}

/// The bytes are of a file or a message that is read as text. UTF-16 is an encoding of two bytes a unit.
pub(crate) fn decode_odd_length(at: impl Into<Whole>) -> Sentence<'static> {
    let at: Whole = at.into();
    let english = format!("byte {at} is the last, and half of a UTF-16 code unit");
    Sentence::new("lines.decode.odd_length", english)
        .public("at", at)
}

/// The line the fault is on, and then the fault, a message of its own.
pub(crate) fn placed<'m>(line: impl Into<Whole>, fault: &'m Sentence<'m>) -> Sentence<'m> {
    let line: Whole = line.into();
    let english = format!("line {line}: {fault}");
    Sentence::new("lines.placed", english)
        .public("line", line)
        .public("fault", fault)
}

/// The line a reader found a fault on, and then the fault, a message of the reader's own that may hold what only whoever runs the program may read.
pub(crate) fn on_line(line: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let english = format!("line {line}: {fault}");
    Message::new("lines.on_line", english)
        .public("line", line)
        .public("fault", fault.said())
}
