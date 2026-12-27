//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// An archive holds many files in one, and an entry is one of them.
///
/// `tar.kind.too_many_entries`
pub(crate) fn kind_too_many_entries(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the archive holds more entries than {most}");
    Message::new("tar.kind.too_many_entries", english)
        .public("most", most)
}

/// An archive holds many files in one, and an entry is one of them.
///
/// `tar.kind.entry_too_large`
pub(crate) fn kind_entry_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("an entry holds more bytes than {most}");
    Message::new("tar.kind.entry_too_large", english)
        .public("most", most)
}

/// An archive holds many files in one, and an entry is one of them.
///
/// `tar.kind.too_large`
pub(crate) fn kind_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the entries hold more bytes together than {most}");
    Message::new("tar.kind.too_large", english)
        .public("most", most)
}

/// A path says where in a directory an entry goes.
///
/// `tar.kind.path_too_long`
pub(crate) fn kind_path_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a path is longer in bytes than {most}");
    Message::new("tar.kind.path_too_long", english)
        .public("most", most)
}

/// A path says where in a directory an entry goes. A segment is a part of it between two slashes.
///
/// `tar.kind.too_deep`
pub(crate) fn kind_too_deep(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a path has more segments than {most}");
    Message::new("tar.kind.too_deep", english)
        .public("most", most)
}

/// A path says where in a directory an entry goes.
///
/// `tar.kind.absolute`
pub(crate) const fn kind_absolute() -> Message<'static> {
    Message::plain("tar.kind.absolute", "a path starts at the root of a file system")
}

/// A path says where in a directory an entry goes. What is in backquotes means the directory above.
///
/// `tar.kind.parent`
pub(crate) const fn kind_parent() -> Message<'static> {
    Message::plain("tar.kind.parent", "a path climbs through `..`")
}

/// A path says where in a directory an entry goes.
///
/// `tar.kind.backslash`
pub(crate) const fn kind_backslash() -> Message<'static> {
    Message::plain("tar.kind.backslash", "a path holds a backslash")
}

/// A path says where in a directory an entry goes. A NUL is the character of the number 0.
///
/// `tar.kind.nul`
pub(crate) const fn kind_nul() -> Message<'static> {
    Message::plain("tar.kind.nul", "a path holds a NUL")
}

/// A path says where in a directory an entry goes.
///
/// `tar.kind.empty_path`
pub(crate) const fn kind_empty_path() -> Message<'static> {
    Message::plain("tar.kind.empty_path", "a path names nothing")
}

/// A path says where in a directory an entry goes. UTF-8 is the name of an encoding.
///
/// `tar.kind.not_text`
pub(crate) const fn kind_not_text() -> Message<'static> {
    Message::plain("tar.kind.not_text", "a path is not UTF-8")
}

/// A header stands before each entry and says what it is. The checksum shows whether it was changed.
///
/// `tar.kind.checksum`
pub(crate) const fn kind_checksum() -> Message<'static> {
    Message::plain("tar.kind.checksum", "a header's checksum is not the sum of its bytes")
}

/// A header stands before each entry and says what it is.
///
/// `tar.kind.header`
pub(crate) const fn kind_header() -> Message<'static> {
    Message::plain("tar.kind.header", "a header is not written as tar writes one")
}

/// An archive holds many files in one, and an entry is one of them.
///
/// `tar.kind.truncated`
pub(crate) const fn kind_truncated() -> Message<'static> {
    Message::plain("tar.kind.truncated", "the archive ends before its end is marked")
}

/// An archive holds many files in one, and an entry is one of them.
///
/// `tar.kind.unsupported`
pub(crate) const fn kind_unsupported() -> Message<'static> {
    Message::plain("tar.kind.unsupported", "an entry is of a type that is not read")
}

/// A header stands before each entry and says what it is. They are counted from 0. The fault is one of the messages under `kind`.
///
/// `tar.at_header`
pub(crate) fn at_header(header: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let header: Whole = header.into();
    let english = format!("header {header}: {fault}");
    Message::new("tar.at_header", english)
        .public("header", header)
        .public("fault", fault.said())
}

/// An archive holds many files in one, and an entry is one of them.
///
/// `tar.explained.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("tar.explained.what", "The tar archive cannot be read.")
}

/// The archive is cut short, or is not written as one.
///
/// `tar.explained.todo.whole`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_whole() -> Sentence<'static> {
    Sentence::plain("tar.explained.todo.whole", "Ask for a copy of the archive that is whole.")
}

/// Such an archive may be made to overwrite another file.
///
/// `tar.explained.todo.distrust`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_distrust() -> Sentence<'static> {
    Sentence::plain("tar.explained.todo.distrust", "Do not unpack it by other means: it names a file outside the directory it is unpacked into.")
}

/// It is said to whoever made the archive. A sparse file is one whose empty parts are left out.
///
/// `tar.explained.todo.repack`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_repack() -> Sentence<'static> {
    Sentence::plain("tar.explained.todo.repack", "Pack it again without sparse files and without a format of the writer's own.")
}
