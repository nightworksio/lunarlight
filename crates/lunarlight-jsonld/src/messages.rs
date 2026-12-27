//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A duration is a length of time, written such as `PT1H30M`. ISO 8601 is the standard that says how.
///
/// `jsonld.duration.syntax`
pub(crate) const fn duration_syntax() -> Message<'static> {
    Message::plain("jsonld.duration.syntax", "the text is not written as ISO 8601 writes a duration")
}

/// A duration is a length of time, written such as `PT1H30M`.
///
/// `jsonld.duration.calendar`
pub(crate) const fn duration_calendar() -> Message<'static> {
    Message::plain("jsonld.duration.calendar", "the duration counts years or months, which have no one length")
}

/// A duration is a length of time, written such as `PT1H30M`.
///
/// `jsonld.duration.too_long`
pub(crate) const fn duration_too_long() -> Message<'static> {
    Message::plain("jsonld.duration.too_long", "the duration is longer than is read")
}

/// A page of a site is read for the data it holds for machines.
///
/// `jsonld.stop.too_large`
pub(crate) fn stop_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the page is larger than {limit} byte")
    } else {
        format!("the page is larger than {limit} bytes")
    };
    Message::new("jsonld.stop.too_large", english)
        .public("limit", limit)
}

/// A page of a site is read for the data it holds for machines. An element of a page may hold other elements.
///
/// `jsonld.stop.too_deep`
pub(crate) fn stop_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the page nests its elements deeper than {limit}");
    Message::new("jsonld.stop.too_deep", english)
        .public("limit", limit)
}

/// A page of a site is read for the data it holds for machines. A tag is what opens or closes an element.
///
/// `jsonld.stop.syntax`
pub(crate) const fn stop_syntax() -> Message<'static> {
    Message::plain("jsonld.stop.syntax", "the page ends inside a tag")
}

/// A duration is a length of time, written such as `PT1H30M`.
///
/// `jsonld.explained.duration.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duration_what() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.duration.what", "The duration is not valid.")
}

/// A duration is a length of time, written such as `PT1H30M`.
///
/// `jsonld.explained.duration.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duration_means() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.duration.means", "No length of time was taken from it.")
}

/// A duration is a length of time, written such as `PT1H30M`. ISO 8601 is the standard that says how.
///
/// `jsonld.explained.duration.syntax`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duration_syntax() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.duration.syntax", "Write it as ISO 8601 writes a duration, such as PT1H30M or P1DT2H.")
}

/// A duration is a length of time, written such as `PT1H30M`.
///
/// `jsonld.explained.duration.calendar`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duration_calendar() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.duration.calendar", "Give it in weeks, days, hours, minutes and seconds, which each have one length.")
}

/// A duration is a length of time, written such as `PT1H30M`.
///
/// `jsonld.explained.duration.too_long`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duration_too_long() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.duration.too_long", "Give a duration shorter than 292 billion years.")
}

/// A page of a site is read for the data it holds for machines.
///
/// `jsonld.explained.stop.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_stop_what() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.stop.what", "The page was not read to its end.")
}

/// A page of a site is read for the data it holds for machines.
///
/// `jsonld.explained.stop.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_stop_unread() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.stop.unread", "None of the page was read.")
}

/// A page of a site is read for the data it holds for machines.
///
/// `jsonld.explained.stop.cut`
#[cfg(feature = "problem")]
pub(crate) const fn explained_stop_cut() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.stop.cut", "The data the page holds before that point was read, and none after it.")
}

/// A page of a site is read for the data it holds for machines. The limit is one of the application.
///
/// `jsonld.explained.stop.too_large`
#[cfg(feature = "problem")]
pub(crate) const fn explained_stop_too_large() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.stop.too_large", "Check that the address is the page you meant, or raise the limit of its bytes if it is.")
}

/// A page of a site is read for the data it holds for machines. The limit is one of the application.
///
/// `jsonld.explained.stop.too_deep`
#[cfg(feature = "problem")]
pub(crate) const fn explained_stop_too_deep() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.stop.too_deep", "Check that the address is the page you meant, or raise the limit of its depth if it is.")
}

/// A page of a site is read for the data it holds for machines. A tag is what opens or closes an element.
///
/// `jsonld.explained.stop.syntax`
#[cfg(feature = "problem")]
pub(crate) const fn explained_stop_syntax() -> Sentence<'static> {
    Sentence::plain("jsonld.explained.stop.syntax", "Fetch the page again, whole: it ends inside a tag.")
}
