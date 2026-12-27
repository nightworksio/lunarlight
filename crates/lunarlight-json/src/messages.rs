//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Sentence, Whole};

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.end`
pub(crate) const fn kind_end() -> Sentence<'static> {
    Sentence::plain("json.kind.end", "the text ends before the value does")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.unexpected`
pub(crate) const fn kind_unexpected() -> Sentence<'static> {
    Sentence::plain("json.kind.unexpected", "a character stands where JSON allows none")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.number`
pub(crate) const fn kind_number() -> Sentence<'static> {
    Sentence::plain("json.kind.number", "a number is not written as JSON writes one")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.escape`
pub(crate) const fn kind_escape() -> Sentence<'static> {
    Sentence::plain("json.kind.escape", "a string holds a backslash that starts no escape")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.surrogate`
pub(crate) const fn kind_surrogate() -> Sentence<'static> {
    Sentence::plain("json.kind.surrogate", "an escape names half of a character")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.control`
pub(crate) const fn kind_control() -> Sentence<'static> {
    Sentence::plain("json.kind.control", "a string holds a control character unescaped")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.trailing`
pub(crate) const fn kind_trailing() -> Sentence<'static> {
    Sentence::plain("json.kind.trailing", "something follows the value")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.too_large`
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the text is longer than 1 byte")
    } else {
        format!("the text is longer than {limit} bytes")
    };
    Sentence::new("json.kind.too_large", english)
        .public("limit", limit)
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.too_deep`
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text nests deeper than {limit}");
    Sentence::new("json.kind.too_deep", english)
        .public("limit", limit)
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.no_path`
pub(crate) const fn kind_no_path() -> Sentence<'static> {
    Sentence::plain("json.kind.no_path", "the path names no value")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.mismatch`
pub(crate) const fn kind_mismatch() -> Sentence<'static> {
    Sentence::plain("json.kind.mismatch", "the path steps into a value of another kind")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.key_exists`
pub(crate) const fn kind_key_exists() -> Sentence<'static> {
    Sentence::plain("json.kind.key_exists", "the object has that key already")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.duplicate_key`
pub(crate) const fn kind_duplicate_key() -> Sentence<'static> {
    Sentence::plain("json.kind.duplicate_key", "the object has that key more than once")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.spelling`
pub(crate) const fn kind_spelling() -> Sentence<'static> {
    Sentence::plain("json.kind.spelling", "the new value is not spelled as JSON spells one")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.range`
pub(crate) const fn kind_range() -> Sentence<'static> {
    Sentence::plain("json.kind.range", "a replacement does not fit the text")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.repeated`
pub(crate) const fn kind_repeated() -> Sentence<'static> {
    Sentence::plain("json.kind.repeated", "an object has a key more than once")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.overflow`
pub(crate) const fn kind_overflow() -> Sentence<'static> {
    Sentence::plain("json.kind.overflow", "a number is past the largest double")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.inexact`
pub(crate) const fn kind_inexact() -> Sentence<'static> {
    Sentence::plain("json.kind.inexact", "an integer reads as a double written otherwise")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
///
/// `json.kind.not_an_object`
pub(crate) const fn kind_not_an_object() -> Sentence<'static> {
    Sentence::plain("json.kind.not_an_object", "the value is no object")
}
