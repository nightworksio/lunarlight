//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.empty`
pub(crate) const fn host_empty() -> Message<'static> {
    Message::plain("idna.host.empty", "the host name is empty")
}

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.too_long`
pub(crate) const fn host_too_long() -> Message<'static> {
    Message::plain("idna.host.too_long", "the host name is longer than a name is")
}

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.empty_label`
pub(crate) const fn host_empty_label() -> Message<'static> {
    Message::plain("idna.host.empty_label", "the host name has an empty label")
}

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.label_too_long`
pub(crate) const fn host_label_too_long() -> Message<'static> {
    Message::plain("idna.host.label_too_long", "the host name has a label longer than a label is")
}

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.character`
pub(crate) const fn host_character() -> Message<'static> {
    Message::plain("idna.host.character", "the host name holds a character other than a letter, digit, hyphen or dot")
}

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.hyphen`
pub(crate) const fn host_hyphen() -> Message<'static> {
    Message::plain("idna.host.hyphen", "the host name has a label that begins or ends with a hyphen")
}

/// The name is that of a host, such as example.org; a label is a part of it between two dots.
///
/// `idna.host.numeric`
pub(crate) const fn host_numeric() -> Message<'static> {
    Message::plain("idna.host.numeric", "the host name ends in a number, which is read as an address")
}
