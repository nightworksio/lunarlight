//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};

/// The name is the one a text is found by.
pub(crate) const fn no_name() -> Message<'static> {
    Message::plain("textmark.no_name", "a text is marked with a name, and this one is empty")
}

/// The name is the one a text is found by.
pub(crate) fn name_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a name is {most} bytes at most");
    Message::new("textmark.name_too_long", english)
        .public("most", most)
}

/// The parts are pieces of one text, each marked with a name by itself.
pub(crate) const fn part_out_of_place() -> Message<'static> {
    Message::plain("textmark.part_out_of_place", "the parts to mark are in order, within the text and between its characters")
}
