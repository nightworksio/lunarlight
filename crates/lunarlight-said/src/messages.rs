//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Sentence, Whole};

/// What is a message of its own, such as that a key was refused, and the reason another, which says why.
pub(crate) fn joined_because<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("said.joined.because", english)
        .public("what", what.said())
        .public("reason", reason.said())
}

/// What is a message of its own, such as that a key was refused, and the reason another, which says why. The reason may name what the reader is not shown.
pub(crate) fn joined_because_withheld<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("said.joined.because_withheld", english)
        .public("what", what.said())
        .private("reason", reason.said())
}

/// What is a message of its own, such as that a document was not fetched. The reason is the words of another program, such as an HTTP client, in English.
pub(crate) fn joined_because_words<'m>(what: &'m dyn Says, reason: &'m str) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("said.joined.because_words", english)
        .public("what", what.said())
        .private("reason", reason)
}

/// What is a message of its own, which says what is wrong, and the byte where in what was read it is, counted from 0.
pub(crate) fn joined_at_byte(what: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{what}, at byte {at}");
    Message::new("said.joined.at_byte", english)
        .public("what", what.said())
        .public("at", at)
}

/// What is a message of its own, which says what is wrong. The line and the column are where in a file it is, each counted from 1; the column is the place of the character on its line.
pub(crate) fn joined_at_line(line: impl Into<Whole>, column: impl Into<Whole>, what: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line}, column {column}: {what}");
    Message::new("said.joined.at_line", english)
        .public("line", line)
        .public("column", column)
        .public("what", what.said())
}

/// The file is one a program was handed to read, such as one of settings.
pub(crate) fn refused_file_too_long(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file is longer than {limit} byte")
    } else {
        format!("the file is longer than {limit} bytes")
    };
    Sentence::new("said.refused.file_too_long", english)
        .public("limit", limit)
}

/// The text is one a program was handed to read, such as a feed or a document.
pub(crate) fn refused_text_too_long(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the text is longer than {limit} byte")
    } else {
        format!("the text is longer than {limit} bytes")
    };
    Sentence::new("said.refused.text_too_long", english)
        .public("limit", limit)
}

/// The file is one a program was handed to read, such as a table or a calendar, and the program holds it to a size.
pub(crate) const fn refused_file_too_large() -> Sentence<'static> {
    Sentence::plain("said.refused.file_too_large", "the file is larger than is read")
}

/// The text is one a program was handed to read, whose parts stand within each other, such as the lists and objects of JSON.
pub(crate) fn refused_too_deep(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text nests deeper than {limit}");
    Sentence::new("said.refused.too_deep", english)
        .public("limit", limit)
}

/// The text is one a program was handed to read. UTF-8 is the name of an encoding of text and stays as it is.
pub(crate) const fn refused_not_utf8() -> Sentence<'static> {
    Sentence::plain("said.refused.not_utf8", "the text is not UTF-8")
}

/// Something was to be made of random bytes, so that nobody can guess it.
pub(crate) const fn refused_unrandom() -> Sentence<'static> {
    Sentence::plain("said.refused.unrandom", "no random bytes could be drawn")
}

/// The host is the machine or the platform the program runs on.
pub(crate) const fn refused_host_unrandom() -> Sentence<'static> {
    Sentence::plain("said.refused.host_unrandom", "the host gave no random bytes")
}

/// Something was to be made of random bytes. The reason is a message of its own, which says why the source of the random bytes gave none.
pub(crate) fn unrandom_because(reason: &dyn Says) -> Message<'_> {
    let english = format!("no random bytes could be drawn: {reason}");
    Message::new("said.unrandom.because", english)
        .private("reason", reason.said())
}

/// Something was to be made of random bytes. The reason is what the source of the random bytes threw, in English.
pub(crate) fn unrandom_thrown(reason: &str) -> Message<'_> {
    let english = format!("no random bytes could be drawn: {reason}");
    Message::new("said.unrandom.thrown", english)
        .private("reason", reason)
}

/// Something was to be made of random bytes, so that nobody can guess it.
pub(crate) const fn explained_unrandom() -> Sentence<'static> {
    Sentence::plain("said.explained.unrandom", "No random bytes could be drawn.")
}
