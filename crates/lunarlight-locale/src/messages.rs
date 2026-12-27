//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A language tag, such as `nl-BE`, was longer than one is read.
///
/// `locale.tag.too_long`
pub(crate) fn tag_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the language tag is longer than {most} bytes");
    Message::new("locale.tag.too_long", english)
        .public("most", most)
}

/// The bytes of a language tag were not text. UTF-8 is a name and stays as it is.
///
/// `locale.tag.not_utf8`
pub(crate) const fn tag_not_utf8() -> Message<'static> {
    Message::plain("locale.tag.not_utf8", "the language tag is not UTF-8")
}

/// The subtag is a part of a language tag, such as `BE` of `nl-BE`, that stands where no such part may.
///
/// `locale.tag.malformed`
pub(crate) fn tag_malformed(subtag: &str) -> Message<'_> {
    let english = format!("{subtag:?} cannot be where it is in a language tag");
    Message::new("locale.tag.malformed", english)
        .private("subtag", subtag)
}

/// The subtag is a part of a language tag that is there two times.
///
/// `locale.tag.repeated`
pub(crate) fn tag_repeated(subtag: &str) -> Message<'_> {
    let english = format!("{subtag:?} is in the language tag twice");
    Message::new("locale.tag.repeated", english)
        .private("subtag", subtag)
}

/// The registry is the list of every part a language tag may have, kept by IANA.
///
/// `locale.tag.unregistered`
pub(crate) fn tag_unregistered(subtag: &str) -> Message<'_> {
    let english = format!("{subtag:?} is not in the registry of language subtags");
    Message::new("locale.tag.unregistered", english)
        .private("subtag", subtag)
}

/// A language was read or written as another system spells it, such as `de_DE@euro`, and the part has no place in one of the two.
///
/// `locale.tag.unspellable`
pub(crate) fn tag_unspellable(part: &str) -> Message<'_> {
    let english = format!("{part:?} cannot be said both in a language tag and in that spelling");
    Message::new("locale.tag.unspellable", english)
        .private("part", part)
}

/// A script is how a language is written, such as Latin, and a region where it is spoken.
///
/// `locale.tag.no_likely_subtags`
pub(crate) fn tag_no_likely_subtags(language: &str) -> Message<'_> {
    let english = format!("no script or region is known to be likely for {language:?}");
    Message::new("locale.tag.no_likely_subtags", english)
        .private("language", language)
}

/// What happened, for every reason a language tag is refused.
///
/// `locale.explained.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("locale.explained.what", "The language tag cannot be used.")
}

/// It is the text that was given as a language tag.
///
/// `locale.explained.means.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unread() -> Sentence<'static> {
    Sentence::plain("locale.explained.means.unread", "No language can be read from it.")
}

/// The tag has the form of one, with a language, a script or a region in it that is none.
///
/// `locale.explained.means.unregistered`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unregistered() -> Sentence<'static> {
    Sentence::plain("locale.explained.means.unregistered", "The tag is written as one, and names something that does not exist.")
}

/// The other system spells a language its own way, such as POSIX or Android.
///
/// `locale.explained.means.unspellable`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unspellable() -> Sentence<'static> {
    Sentence::plain("locale.explained.means.unspellable", "The language tag and the other system cannot say the same thing.")
}

/// Neither its script nor its region is known.
///
/// `locale.explained.means.no_likely_subtags`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_no_likely_subtags() -> Sentence<'static> {
    Sentence::plain("locale.explained.means.no_likely_subtags", "Nothing is known of how or where the language is written.")
}

/// `nl` and `nl-BE` are examples of language tags and stay as they are.
///
/// `locale.explained.todo.too_long`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_too_long() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.too_long", "Use a shorter tag, such as nl or nl-BE.")
}

/// `nl` and `nl-BE` are examples of language tags and stay as they are.
///
/// `locale.explained.todo.not_utf8`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_not_utf8() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.not_utf8", "Send the tag as UTF-8 text, such as nl or nl-BE.")
}

/// `nl` and `nl-BE` are examples of language tags and stay as they are.
///
/// `locale.explained.todo.malformed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_malformed() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.malformed", "Write the tag with hyphens between its parts, such as nl or nl-BE.")
}

/// A part of the tag is there two times.
///
/// `locale.explained.todo.repeated`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_repeated() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.repeated", "Leave one of the two out.")
}

/// The part is the one the detail names.
///
/// `locale.explained.todo.unregistered`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unregistered() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.unregistered", "Check the spelling of that part of the tag.")
}

/// The part is the one the detail names.
///
/// `locale.explained.todo.unspellable`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unspellable() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.unspellable", "Leave that part out, or keep the language as a tag.")
}

/// `sr-Latn-RS` is an example of a language tag and stays as it is.
///
/// `locale.explained.todo.no_likely_subtags`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_likely_subtags() -> Sentence<'static> {
    Sentence::plain("locale.explained.todo.no_likely_subtags", "Write the tag with its script and region, such as sr-Latn-RS.")
}
