//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The limits are how large and how deeply nested a text may be.
///
/// `schema.kind.json`
pub(crate) const fn kind_json() -> Message<'static> {
    Message::plain("schema.kind.json", "the text is not JSON within the limits")
}

/// A keyword is a word of the language schemas are written in.
///
/// `schema.kind.untaken`
pub(crate) const fn kind_untaken() -> Message<'static> {
    Message::plain("schema.kind.untaken", "the keyword is not one this reader takes")
}

/// The number names the edition of JSON Schema and stays as it is.
///
/// `schema.kind.dialect`
pub(crate) const fn kind_dialect() -> Message<'static> {
    Message::plain("schema.kind.dialect", "the schema is of another dialect than 2020-12")
}

/// Each keyword takes a value of its own kind, such as a number.
///
/// `schema.kind.invalid`
pub(crate) const fn kind_invalid() -> Message<'static> {
    Message::plain("schema.kind.invalid", "the keyword holds what it does not take")
}

/// A pattern is a regular expression a text is matched by.
///
/// `schema.kind.pattern`
pub(crate) const fn kind_pattern() -> Message<'static> {
    Message::plain("schema.kind.pattern", "the pattern is not one this reader takes")
}

/// A reference names another schema. Nothing is fetched from the network.
///
/// `schema.kind.remote`
pub(crate) const fn kind_remote() -> Message<'static> {
    Message::plain("schema.kind.remote", "the reference names a document that was not handed over")
}

/// A reference names another schema by its place in a document.
///
/// `schema.kind.unresolved`
pub(crate) const fn kind_unresolved() -> Message<'static> {
    Message::plain("schema.kind.unresolved", "the reference names no schema of its document")
}

/// The name is that of a document, a schema, a key or a type.
///
/// `schema.kind.duplicate`
pub(crate) const fn kind_duplicate() -> Message<'static> {
    Message::plain("schema.kind.duplicate", "the name is given twice")
}

/// The value is the one that is checked; a check of this schema would never end.
///
/// `schema.kind.cycle`
pub(crate) const fn kind_cycle() -> Message<'static> {
    Message::plain("schema.kind.cycle", "the schema reaches itself without reading into the value")
}

/// The limits are set by the application.
///
/// `schema.kind.too_large`
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("schema.kind.too_large", "the schema is larger than the limits take")
}

/// The check applies schemas within each other.
///
/// `schema.kind.too_deep`
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("schema.kind.too_deep", "the check nests deeper than the limits take")
}

/// The work of a check is counted, and the limits hold it.
///
/// `schema.kind.too_much`
pub(crate) const fn kind_too_much() -> Message<'static> {
    Message::plain("schema.kind.too_much", "the check does more work than the limits take")
}

/// A model of types is what code is written from.
///
/// `schema.kind.unmodelled`
pub(crate) const fn kind_unmodelled() -> Message<'static> {
    Message::plain("schema.kind.unmodelled", "the schema has no place in a model of types")
}

/// What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's, and the other text a place in it.
///
/// `schema.place.schema`
pub(crate) fn place_schema<'m>(what: &'m dyn Says, document: &'m str, at: &'m str) -> Message<'m> {
    let english = format!("{what}, in {document:?} at {at:?}");
    Message::new("schema.place.schema", english)
        .public("what", what.said())
        .private("document", document)
        .private("at", at)
}

/// What is one of the messages under `kind`, the first half of this sentence. The keyword is one of the schema's own, the document its name, and the last a place in it.
///
/// `schema.place.keyword`
pub(crate) fn place_keyword<'m>(what: &'m dyn Says, keyword: &'m str, document: &'m str, at: &'m str) -> Message<'m> {
    let english = format!("{what}: `{keyword}`, in {document:?} at {at:?}");
    Message::new("schema.place.keyword", english)
        .public("what", what.said())
        .private("keyword", keyword)
        .private("document", document)
        .private("at", at)
}

/// What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's; its bytes are counted from 0.
///
/// `schema.place.schema_byte`
pub(crate) fn place_schema_byte<'m>(what: &'m dyn Says, document: &'m str, byte: impl Into<Whole>) -> Message<'m> {
    let byte: Whole = byte.into();
    let english = format!("{what}, in {document:?} at byte {byte}");
    Message::new("schema.place.schema_byte", english)
        .public("what", what.said())
        .private("document", document)
        .public("byte", byte)
}

/// What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked; its bytes are counted from 0.
///
/// `schema.place.value_byte`
pub(crate) fn place_value_byte(what: &dyn Says, byte: impl Into<Whole>) -> Message<'_> {
    let byte: Whole = byte.into();
    let english = format!("{what}, in the value checked at byte {byte}");
    Message::new("schema.place.value_byte", english)
        .public("what", what.said())
        .public("byte", byte)
}

/// What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked.
///
/// `schema.place.value`
pub(crate) fn place_value(what: &dyn Says) -> Message<'_> {
    let english = format!("{what}, in the value checked");
    Message::new("schema.place.value", english)
        .public("what", what.said())
}

/// It is said of a schema that is not taken: it checks nothing, rather than a part.
///
/// `schema.explained.unchecked`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchecked() -> Sentence<'static> {
    Sentence::plain("schema.explained.unchecked", "Nothing was checked against the schema.")
}

/// The value is the document that was checked; the check stopped before its end.
///
/// `schema.explained.unfinished`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfinished() -> Sentence<'static> {
    Sentence::plain("schema.explained.unfinished", "The value was neither taken nor refused.")
}

/// It is said of a schema that no code can be written from.
///
/// `schema.explained.untyped`
#[cfg(feature = "problem")]
pub(crate) const fn explained_untyped() -> Sentence<'static> {
    Sentence::plain("schema.explained.untyped", "No types were read from the schema.")
}

/// It is said of the document that is checked.
///
/// `schema.explained.json.value`
#[cfg(feature = "problem")]
pub(crate) const fn explained_json_value() -> Sentence<'static> {
    Sentence::plain("schema.explained.json.value", "The JSON cannot be read.")
}

/// It is said of the schema, which is JSON too.
///
/// `schema.explained.json.schema`
#[cfg(feature = "problem")]
pub(crate) const fn explained_json_schema() -> Sentence<'static> {
    Sentence::plain("schema.explained.json.schema", "The schema cannot be read.")
}

/// A keyword is a word of the language schemas are written in.
///
/// `schema.explained.untaken.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_untaken_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.untaken.what", "The schema uses a keyword that is not taken.")
}

/// JSON Schema is the name of the language, and 2020-12 its edition.
///
/// `schema.explained.untaken.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_untaken_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.untaken.todo", "Spell the keyword as JSON Schema 2020-12 does, or write the schema without it.")
}

/// A dialect is an edition of the language schemas are written in.
///
/// `schema.explained.dialect.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_dialect_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.dialect.what", "The schema is of another dialect.")
}

/// JSON Schema is the name of the language, and 2020-12 its edition. What is in backquotes is written so and stays as it is.
///
/// `schema.explained.dialect.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_dialect_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.dialect.todo", "Write the schema in JSON Schema 2020-12, and say so in `$schema` or leave it out.")
}

/// Each keyword takes a value of its own kind, such as a number.
///
/// `schema.explained.invalid.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_invalid_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.invalid.what", "The schema holds a keyword it cannot.")
}

/// The detail beside it names the place.
///
/// `schema.explained.invalid.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_invalid_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.invalid.todo", "Correct the keyword at that place.")
}

/// A schema can refer to another by its address.
///
/// `schema.explained.remote.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_remote_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.remote.what", "The schema refers to a document that was not given.")
}

/// Nothing is fetched from the network.
///
/// `schema.explained.remote.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_remote_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.remote.todo", "Hand over every document the schema refers to; nothing is fetched.")
}

/// A schema can refer to a place in a document.
///
/// `schema.explained.unresolved.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unresolved_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.unresolved.what", "The schema refers to a place that is not a schema.")
}

/// A schema can refer to a place in a document.
///
/// `schema.explained.unresolved.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unresolved_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.unresolved.todo", "Point the reference at a schema of its document.")
}

/// The name is that of a document, a schema, a key or a type.
///
/// `schema.explained.duplicate.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duplicate_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.duplicate.what", "The schema gives one name twice.")
}

/// What is in backquotes is written so in a schema and stays as it is.
///
/// `schema.explained.duplicate.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_duplicate_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.duplicate.todo", "Give each document, `$id`, `$anchor`, key and type a name of its own.")
}

/// A check of this schema would never end.
///
/// `schema.explained.cycle.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_cycle_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.cycle.what", "The schema reaches itself.")
}

/// To read into the value is to go on to a part of it, such as a member.
///
/// `schema.explained.cycle.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_cycle_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.cycle.todo", "Read into the value before a schema refers back to itself.")
}

/// How large a schema may be is set by the application.
///
/// `schema.explained.too_large.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.too_large.what", "The schema is larger than this application takes.")
}

/// The value is the document that was checked.
///
/// `schema.explained.too_much.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.too_much.what", "The value is larger than this application checks.")
}

/// The limits are set by the application.
///
/// `schema.explained.too_much.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.too_much.todo", "Check a smaller value, or raise the limits.")
}

/// A model of types is what code is written from.
///
/// `schema.explained.unmodelled.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmodelled_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.unmodelled.what", "The schema has no model of types.")
}

/// The names are those of kinds of type; a closed set is a type of a few fixed values.
///
/// `schema.explained.unmodelled.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmodelled_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.unmodelled.todo", "Write the type at that place as a struct, a union, a list, a map or a closed set.")
}
