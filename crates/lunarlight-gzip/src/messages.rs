//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A gzip file holds one or more members, each a packed file.
pub(crate) fn kind_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("more bytes come out than {most}");
    Message::new("gzip.kind.too_large", english)
        .public("most", most)
}

/// A file made to do harm unpacks into far more than it is.
pub(crate) fn kind_ratio(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("more than {most} bytes come out for each that went in");
    Message::new("gzip.kind.ratio", english)
        .public("most", most)
}

/// A gzip file holds one or more members, each a packed file.
pub(crate) fn kind_too_many_members(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("there are more members than {most}");
    Message::new("gzip.kind.too_many_members", english)
        .public("most", most)
}

/// A member is packed in blocks.
pub(crate) fn kind_too_many_empty_blocks(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("more blocks hold nothing than {most}");
    Message::new("gzip.kind.too_many_empty_blocks", english)
        .public("most", most)
}

/// The header of a member names what it holds.
pub(crate) fn kind_name_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a name is longer in bytes than {most}");
    Message::new("gzip.kind.name_too_long", english)
        .public("most", most)
}

/// The header of a member names what it holds.
pub(crate) fn kind_comment_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a comment is longer in bytes than {most}");
    Message::new("gzip.kind.comment_too_long", english)
        .public("most", most)
}

/// The header of a member names what it holds.
pub(crate) fn kind_extra_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("an extra field is longer in bytes than {most}");
    Message::new("gzip.kind.extra_too_long", english)
        .public("most", most)
}

/// A gzip file holds one or more members, each a packed file.
pub(crate) const fn kind_magic() -> Message<'static> {
    Message::plain("gzip.kind.magic", "a member does not start as gzip does")
}

/// A gzip file holds one or more members, each a packed file. Deflate is the name of the way.
pub(crate) const fn kind_method() -> Message<'static> {
    Message::plain("gzip.kind.method", "a member is not packed by deflate")
}

/// The header of a member names what it holds. A flag is one bit that says yes or no.
pub(crate) const fn kind_flags() -> Message<'static> {
    Message::plain("gzip.kind.flags", "a header has a flag set that means nothing")
}

/// The header of a member names what it holds. The checksum shows whether it was changed.
pub(crate) const fn kind_header_checksum() -> Message<'static> {
    Message::plain("gzip.kind.header_checksum", "a header's checksum is not its own")
}

/// A member is packed in blocks.
pub(crate) const fn kind_block_type() -> Message<'static> {
    Message::plain("gzip.kind.block_type", "a block is of no type deflate has")
}

/// A member is packed in blocks. A stored one is not packed, and its length is written twice.
pub(crate) const fn kind_stored_length() -> Message<'static> {
    Message::plain("gzip.kind.stored_length", "a stored block's length and its complement do not agree")
}

/// Deflate is the way the bytes are packed: a short code of bits stands for each symbol.
pub(crate) const fn kind_lengths() -> Message<'static> {
    Message::plain("gzip.kind.lengths", "a block's code lengths are not written as deflate's")
}

/// Deflate is the way the bytes are packed: a short code of bits stands for each symbol.
pub(crate) const fn kind_over_subscribed() -> Message<'static> {
    Message::plain("gzip.kind.over_subscribed", "a block's code lengths give more codes than their bits hold")
}

/// Deflate is the way the bytes are packed: a short code of bits stands for each symbol.
pub(crate) const fn kind_incomplete() -> Message<'static> {
    Message::plain("gzip.kind.incomplete", "a block's code lengths leave codes of no symbol")
}

/// Deflate is the way the bytes are packed: a short code of bits stands for each symbol.
pub(crate) const fn kind_symbol() -> Message<'static> {
    Message::plain("gzip.kind.symbol", "the bits are the code of no symbol")
}

/// A match says how far back the same bytes were.
pub(crate) const fn kind_distance() -> Message<'static> {
    Message::plain("gzip.kind.distance", "a match starts before its member does")
}

/// A CRC-32 is a number worked out from the bytes, which shows whether they were changed.
pub(crate) const fn kind_checksum() -> Message<'static> {
    Message::plain("gzip.kind.checksum", "the bytes are not the ones the CRC-32 is of")
}

/// A gzip file holds one or more members, each a packed file.
pub(crate) const fn kind_size() -> Message<'static> {
    Message::plain("gzip.kind.size", "the bytes are not as many as the member says")
}

/// A gzip file holds one or more members, each a packed file.
pub(crate) const fn kind_truncated() -> Message<'static> {
    Message::plain("gzip.kind.truncated", "the bytes end before the member does")
}

/// The bytes are those of the file, counted from 0. The fault is one of the messages under `kind`.
pub(crate) fn at_byte(at: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("byte {at}: {fault}");
    Message::new("gzip.at_byte", english)
        .public("at", at)
        .public("fault", fault.said())
}

/// A gzip file holds one or more members, each a packed file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("gzip.explained.what", "The gzip file cannot be read.")
}

/// The file is cut short, or is not packed as one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_whole() -> Sentence<'static> {
    Sentence::plain("gzip.explained.todo.whole", "Ask for a copy of the file that is whole.")
}
