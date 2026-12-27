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

/// A label is a part of a domain name between two dots.
///
/// `idna.name.disallowed`
pub(crate) const fn name_disallowed() -> Message<'static> {
    Message::plain("idna.name.disallowed", "a label holds a character no label may hold")
}

/// A label is a part of a domain name between two dots. Punycode writes a label of any script in plain letters, after `xn--`.
///
/// `idna.name.punycode`
pub(crate) const fn name_punycode() -> Message<'static> {
    Message::plain("idna.name.punycode", "a label that starts with xn-- writes no label in Punycode")
}

/// A label is a part of a domain name between two dots.
///
/// `idna.name.hyphen`
pub(crate) const fn name_hyphen() -> Message<'static> {
    Message::plain("idna.name.hyphen", "a label's hyphens are where no label holds them")
}

/// A label is a part of a domain name between two dots. A combining mark is put on the character before it, as an accent.
///
/// `idna.name.mark`
pub(crate) const fn name_mark() -> Message<'static> {
    Message::plain("idna.name.mark", "a label begins with a combining mark")
}

/// A label is a part of a domain name between two dots. The form is one of the ways Unicode writes the same text.
///
/// `idna.name.normalization`
pub(crate) const fn name_normalization() -> Message<'static> {
    Message::plain("idna.name.normalization", "a label is not in Normalization Form C")
}

/// A label is a part of a domain name between two dots. A joiner is an invisible character that joins or parts two letters.
///
/// `idna.name.joiner`
pub(crate) const fn name_joiner() -> Message<'static> {
    Message::plain("idna.name.joiner", "a joiner is where its rule does not take it")
}

/// A label is a part of a domain name between two dots. The Bidi rule says how scripts of two directions may be mixed.
///
/// `idna.name.bidi`
pub(crate) const fn name_bidi() -> Message<'static> {
    Message::plain("idna.name.bidi", "a label of a name written right to left breaks the Bidi rule")
}

/// A label is a part of a domain name between two dots. STD3 is a standard that allows letters, digits and hyphens.
///
/// `idna.name.std3`
pub(crate) const fn name_std3() -> Message<'static> {
    Message::plain("idna.name.std3", "a label holds ASCII that STD3 does not take")
}

/// A label is a part of a domain name between two dots. DNS is the system that looks names up.
///
/// `idna.name.length`
pub(crate) const fn name_length() -> Message<'static> {
    Message::plain("idna.name.length", "the name or a label is longer or shorter than DNS takes")
}

/// A label is a part of a domain name between two dots.
///
/// `idna.name.too_long`
pub(crate) const fn name_too_long() -> Message<'static> {
    Message::plain("idna.name.too_long", "a label holds more characters than are read")
}
