//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};

/// The text is one that should be a size, such as 5 MB.
pub(crate) const fn size_empty() -> Message<'static> {
    Message::plain("units.size.empty", "the text holds no size")
}

/// The text is one that should be a size, such as 5 MB.
pub(crate) const fn size_too_long() -> Message<'static> {
    Message::plain("units.size.too_long", "the text is longer than any size is written in")
}

/// The number is that of a size, such as the 1.5 of 1.5 MB. A point stands before the decimals, and no comma.
pub(crate) const fn size_number() -> Message<'static> {
    Message::plain("units.size.number", "the number is not digits with at most one point between them")
}

/// The number is that of a size, such as the 1.5 of 1.5 MB. A point stands before the decimals.
pub(crate) const fn size_places() -> Message<'static> {
    Message::plain("units.size.places", "the number has more than 18 digits after its point")
}

/// It is said of a size such as 1.5 B.
pub(crate) const fn size_partial_byte() -> Message<'static> {
    Message::plain("units.size.partial_byte", "a count of bytes has no fraction")
}

/// The symbols are those of units of bytes, and stay as they are.
pub(crate) const fn size_unit() -> Message<'static> {
    Message::plain("units.size.unit", "the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB")
}

/// The unit is one such as KB. The symbols are those of units of bytes, and stay as they are.
pub(crate) const fn size_ambiguous() -> Message<'static> {
    Message::plain("units.size.ambiguous", "the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on")
}

/// The number is the most a program counts to.
pub(crate) const fn size_too_large() -> Message<'static> {
    Message::plain("units.size.too_large", "the size is more than 9223372036854775807 bytes")
}

/// The text is one that should be a length of time, such as 30m, or a rate, such as 5/m.
pub(crate) const fn time_empty() -> Message<'static> {
    Message::plain("units.time.empty", "the text holds no length of time or rate")
}

/// The text is one that should be a length of time, such as 30m, or a rate, such as 5/m.
pub(crate) const fn time_too_long() -> Message<'static> {
    Message::plain("units.time.too_long", "the text is longer than any length of time or rate is written in")
}

/// The number is that of a length of time or a rate, such as the 30 of 30m.
pub(crate) const fn time_number() -> Message<'static> {
    Message::plain("units.time.number", "the number is not decimal digits alone, with no sign and no point")
}

/// The symbols are those of units of time, and stay as they are.
pub(crate) const fn time_unit() -> Message<'static> {
    Message::plain("units.time.unit", "the unit is none of ms, s, m, h, d and w")
}

/// The unit is one such as M, which could be a minute or a month. The symbols stay as they are.
pub(crate) const fn time_ambiguous() -> Message<'static> {
    Message::plain("units.time.ambiguous", "the unit is written in another case and could mean another length: write ms, s, m, h, d or w")
}

/// The number is the most every language holds as a whole one.
pub(crate) const fn time_too_large() -> Message<'static> {
    Message::plain("units.time.too_large", "the length of time is more than 9007199254740991 milliseconds")
}

/// A rate says how often something may be done, and 5/m is one, five in each minute.
pub(crate) const fn time_rate() -> Message<'static> {
    Message::plain("units.time.rate", "a rate is a count, a slash and a unit, as 5/m")
}

/// A rate says how often something may be done, as 5/m does.
pub(crate) const fn time_zero() -> Message<'static> {
    Message::plain("units.time.zero", "a rate counts at least one")
}

/// A rate says how often something may be done, as 5/m does.
pub(crate) const fn time_too_many() -> Message<'static> {
    Message::plain("units.time.too_many", "a rate counts at most 4294967295")
}

/// What is `size.unit` or `time.unit`. The symbol is the one of a unit that the text most likely meant, such as MB.
pub(crate) fn meant<'m>(what: &'m dyn Says, symbol: &'m str) -> Message<'m> {
    let english = format!("{what}; did you mean `{symbol}`?");
    Message::new("units.meant", english)
        .public("what", what.said())
        .public("symbol", symbol)
}
