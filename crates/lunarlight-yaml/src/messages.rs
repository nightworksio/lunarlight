//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// YAML is a way to write settings as text.
///
/// `yaml.kind.syntax`
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("yaml.kind.syntax", "the text is not YAML")
}

/// YAML is a way to write settings as text. A document is one whole of it, and a text may hold several.
///
/// `yaml.kind.empty`
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("yaml.kind.empty", "the text holds no document")
}

/// YAML is a way to write settings as text. A document is one whole of it, and a text may hold several.
///
/// `yaml.kind.documents`
pub(crate) const fn kind_documents() -> Message<'static> {
    Message::plain("yaml.kind.documents", "the text holds more than one document")
}

/// A tag says of what type a value is, such as !!str.
///
/// `yaml.kind.tag`
pub(crate) const fn kind_tag() -> Message<'static> {
    Message::plain("yaml.kind.tag", "a value is written with a tag")
}

/// A mapping is a list of keys, each with a value. A merge key takes the keys of another mapping in.
///
/// `yaml.kind.merge_key`
pub(crate) const fn kind_merge_key() -> Message<'static> {
    Message::plain("yaml.kind.merge_key", "a mapping has a merge key")
}

/// A mapping is a list of keys, each with a value. A scalar is one value, such as a text or a number.
///
/// `yaml.kind.key`
pub(crate) const fn kind_key() -> Message<'static> {
    Message::plain("yaml.kind.key", "a key is not a scalar")
}

/// A mapping is a list of keys, each with a value.
///
/// `yaml.kind.duplicate_key`
pub(crate) const fn kind_duplicate_key() -> Message<'static> {
    Message::plain("yaml.kind.duplicate_key", "a mapping has a key twice")
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.kind.alias`
pub(crate) const fn kind_alias() -> Message<'static> {
    Message::plain("yaml.kind.alias", "an alias names the value it is inside")
}

/// YAML is a way to write settings as text. An integer is a whole number.
///
/// `yaml.kind.overflow`
pub(crate) const fn kind_overflow() -> Message<'static> {
    Message::plain("yaml.kind.overflow", "an integer is larger than 64 bits hold")
}

/// YAML is a way to write settings as text.
///
/// `yaml.kind.too_large`
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the text is longer than {limit} byte")
    } else {
        format!("the text is longer than {limit} bytes")
    };
    Message::new("yaml.kind.too_large", english)
        .public("limit", limit)
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.kind.too_deep`
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text nests deeper than {limit} once its aliases are expanded");
    Message::new("yaml.kind.too_deep", english)
        .public("limit", limit)
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.kind.too_many`
pub(crate) fn kind_too_many(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the text holds more than {limit} value once its aliases are expanded")
    } else {
        format!("the text holds more than {limit} values once its aliases are expanded")
    };
    Message::new("yaml.kind.too_many", english)
        .public("limit", limit)
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.kind.too_long`
pub(crate) fn kind_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the values say more than {limit} byte once the aliases are expanded")
    } else {
        format!("the values say more than {limit} bytes once the aliases are expanded")
    };
    Message::new("yaml.kind.too_long", english)
        .public("limit", limit)
}

/// The path names a setting in the file by the keys that lead to it.
///
/// `yaml.kind.no_path`
pub(crate) const fn kind_no_path() -> Message<'static> {
    Message::plain("yaml.kind.no_path", "the path names no value")
}

/// The path names a setting in the file by the keys that lead to it.
///
/// `yaml.kind.mismatch`
pub(crate) const fn kind_mismatch() -> Message<'static> {
    Message::plain("yaml.kind.mismatch", "the path steps into a value of another kind")
}

/// The path names a setting in the file by the keys that lead to it. A sequence is a list. A mapping is a list of keys, each with a value.
///
/// `yaml.kind.not_scalar`
pub(crate) const fn kind_not_scalar() -> Message<'static> {
    Message::plain("yaml.kind.not_scalar", "the path names a sequence or a mapping")
}

/// The path names a setting in the file by the keys that lead to it. An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.kind.shared`
pub(crate) const fn kind_shared() -> Message<'static> {
    Message::plain("yaml.kind.shared", "the path reaches its value through an alias or an anchor")
}

/// A mapping is a list of keys, each with a value. A flow mapping is one written between braces.
///
/// `yaml.kind.flow`
pub(crate) const fn kind_flow() -> Message<'static> {
    Message::plain("yaml.kind.flow", "a key would be added to a flow mapping")
}

/// An item is one of a list in the file.
///
/// `yaml.kind.layout`
pub(crate) const fn kind_layout() -> Message<'static> {
    Message::plain("yaml.kind.layout", "the item cannot be added or taken out with the rest as it is")
}

/// YAML is a way to write settings as text.
///
/// `yaml.explained.what.syntax`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_syntax() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.syntax", "The YAML cannot be read.")
}

/// YAML is a way to write settings as text. A document is one whole of it.
///
/// `yaml.explained.what.empty`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_empty() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.empty", "The YAML holds no document.")
}

/// YAML is a way to write settings as text. The application reads the plain part of it.
///
/// `yaml.explained.what.beyond`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_beyond() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.beyond", "The YAML says more than this application reads.")
}

/// YAML is a way to write settings as text.
///
/// `yaml.explained.what.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_larger() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.larger", "The YAML is larger than this application takes.")
}

/// YAML is a way to write settings as text.
///
/// `yaml.explained.what.no_setting`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_no_setting() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.no_setting", "The YAML holds no setting where this application writes one.")
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.explained.what.shared`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_shared() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.shared", "The setting is shared with others through an anchor.")
}

/// YAML is a way to write settings as text. The braces are those around a mapping.
///
/// `yaml.explained.what.flow`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_flow() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.flow", "The setting would be added inside braces.")
}

/// A comment is a note in the file that begins with #.
///
/// `yaml.explained.what.layout`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_layout() -> Sentence<'static> {
    Sentence::plain("yaml.explained.what.layout", "The list cannot be changed with its comments as they are.")
}

/// A comment is a note in the file that begins with #.
///
/// `yaml.explained.todo.empty`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_empty() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.empty", "Check that it is the file you meant: it is empty, or comments alone.")
}

/// What is in backquotes begins a document in the file and stays as it is.
///
/// `yaml.explained.todo.documents`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_documents() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.documents", "Keep one document in the file: take out every `---` after the first.")
}

/// A tag says of what type a value is, such as !!str.
///
/// `yaml.explained.todo.tag`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_tag() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.tag", "Take the tag out, and write a value that should be text in quotes.")
}

/// What is in backquotes is written so in the file and stays as it is.
///
/// `yaml.explained.todo.merge_key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_merge_key() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.merge_key", "Write the keys out where `<<` merges them in.")
}

/// A mapping is a list of keys, each with a value. An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.explained.todo.key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_key() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.key", "Write the key as text: a list, a mapping or an alias cannot be one.")
}

/// A mapping is a list of keys, each with a value.
///
/// `yaml.explained.todo.duplicate_key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_duplicate_key() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.duplicate_key", "Give each key of a mapping once.")
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.explained.todo.alias`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_alias() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.alias", "Take out the alias that names the value it is inside.")
}

/// It is said of a number that is too large.
///
/// `yaml.explained.todo.overflow`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_overflow() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.overflow", "Write the number in quotes, which keeps it as text.")
}

/// It is said to whoever keeps the file.
///
/// `yaml.explained.todo.no_setting`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_setting() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.no_setting", "Check that the file is the one the application expects, and set the value by hand.")
}

/// An anchor names a value, and an alias stands for the value so named.
///
/// `yaml.explained.todo.shared`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_shared() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.shared", "Write the value out where the alias names it, or set it by hand.")
}

/// A mapping is a list of keys, each with a value. A block is one written with a key on each line.
///
/// `yaml.explained.todo.flow`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_flow() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.flow", "Write the mapping as a block, a key on each line, or add the setting by hand.")
}

/// A comment is a note in the file that begins with #.
///
/// `yaml.explained.todo.layout`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_layout() -> Sentence<'static> {
    Sentence::plain("yaml.explained.todo.layout", "Move the comment beside the item to a line of its own, or change the list by hand.")
}
