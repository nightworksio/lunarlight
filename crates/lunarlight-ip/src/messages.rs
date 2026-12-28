//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// The text is one that should be an IP address or a range of them.
pub(crate) const fn empty() -> Message<'static> {
    Message::plain("ip.empty", "the text is empty")
}

/// The text is one that should be an IP address or a range of them.
pub(crate) const fn too_long() -> Message<'static> {
    Message::plain("ip.too_long", "the text is longer than any address or range is written in")
}

/// A zone is a name after an IPv6 address, as in `fe80::1%eth0`, for one network card of one machine.
pub(crate) const fn zone() -> Message<'static> {
    Message::plain("ip.zone", "the address names a zone, which means nothing off this machine")
}

/// IPv4 and IPv6 are the two kinds of address a machine has on a network.
pub(crate) const fn address() -> Message<'static> {
    Message::plain("ip.address", "the text is not an IPv4 or IPv6 address as one is written")
}

/// A range is an address and a prefix after a slash, as in 192.0.2.0/24: how many of its first bits every address of the range shares. An IPv4-mapped address is an IPv4 one written as IPv6.
pub(crate) const fn prefix() -> Message<'static> {
    Message::plain("ip.prefix", "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one")
}

/// A range is an address and a prefix after a slash, as in 192.0.2.0/24, and 192.0.2.1/24 is no range.
pub(crate) const fn host_bits() -> Message<'static> {
    Message::plain("ip.host_bits", "the range has a bit set past its prefix")
}
