//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A keyword is a word of the language schemas are written in.
pub(crate) const fn kind_untaken() -> Message<'static> {
    Message::plain("schema.kind.untaken", "the keyword is not one this reader takes")
}

/// The number names the edition of JSON Schema and stays as it is.
pub(crate) const fn kind_dialect() -> Message<'static> {
    Message::plain("schema.kind.dialect", "the schema is of another dialect than 2020-12")
}

/// Each keyword takes a value of its own kind, such as a number.
pub(crate) const fn kind_invalid() -> Message<'static> {
    Message::plain("schema.kind.invalid", "the keyword holds what it does not take")
}

/// A pattern is a regular expression a text is matched by.
pub(crate) const fn kind_pattern() -> Message<'static> {
    Message::plain("schema.kind.pattern", "the pattern is not one this reader takes")
}

/// A reference names another schema. Nothing is fetched from the network.
pub(crate) const fn kind_remote() -> Message<'static> {
    Message::plain("schema.kind.remote", "the reference names a document that was not handed over")
}

/// A reference names another schema by its place in a document.
pub(crate) const fn kind_unresolved() -> Message<'static> {
    Message::plain("schema.kind.unresolved", "the reference names no schema of its document")
}

/// The name is that of a document, a schema, a key or a type.
pub(crate) const fn kind_duplicate() -> Message<'static> {
    Message::plain("schema.kind.duplicate", "the name is given twice")
}

/// The value is the one that is checked; a check of this schema would never end.
pub(crate) const fn kind_cycle() -> Message<'static> {
    Message::plain("schema.kind.cycle", "the schema reaches itself without reading into the value")
}

/// The limits are set by the application. The limit is a count of bytes, documents, schemas, instructions of a pattern or digits.
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the schema or the text is past its limit of {limit}");
    Message::new("schema.kind.too_large", english)
        .public("limit", limit)
}

/// The limit is how many arrays and objects a text holds within each other, or how many schemas a check or a model applies within each other.
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the schema or the text nests past its limit of {limit}");
    Message::new("schema.kind.too_deep", english)
        .public("limit", limit)
}

/// The work of a check is counted, and the limits hold it.
pub(crate) fn kind_too_much(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the check does more work than its limit of {limit}");
    Message::new("schema.kind.too_much", english)
        .public("limit", limit)
}

/// A model of types is what code is written from.
pub(crate) const fn kind_unmodelled() -> Message<'static> {
    Message::plain("schema.kind.unmodelled", "the schema has no place in a model of types")
}

/// What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's, and the other text a place in it.
pub(crate) fn place_schema<'m>(what: &'m dyn Says, document: &'m str, at: &'m str) -> Message<'m> {
    let english = format!("{what}, in {document:?} at {at:?}");
    Message::new("schema.place.schema", english)
        .public("what", what.said())
        .private("document", document)
        .private("at", at)
}

/// What is one of the messages under `kind`, the first half of this sentence. The keyword is one of the schema's own, the document its name, and the last a place in it.
pub(crate) fn place_keyword<'m>(what: &'m dyn Says, keyword: &'m str, document: &'m str, at: &'m str) -> Message<'m> {
    let english = format!("{what}: `{keyword}`, in {document:?} at {at:?}");
    Message::new("schema.place.keyword", english)
        .public("what", what.said())
        .private("keyword", keyword)
        .private("document", document)
        .private("at", at)
}

/// What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's; its lines are counted from 1 and its bytes from 0.
pub(crate) fn place_schema_byte<'m>(what: &'m dyn Says, document: &'m str, line: impl Into<Whole>, byte: impl Into<Whole>) -> Message<'m> {
    let line: Whole = line.into();
    let byte: Whole = byte.into();
    let english = format!("{what}, in {document:?} on line {line} at byte {byte}");
    Message::new("schema.place.schema_byte", english)
        .public("what", what.said())
        .private("document", document)
        .public("line", line)
        .public("byte", byte)
}

/// What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked; its lines are counted from 1 and its bytes from 0.
pub(crate) fn place_value_byte(what: &dyn Says, line: impl Into<Whole>, byte: impl Into<Whole>) -> Message<'_> {
    let line: Whole = line.into();
    let byte: Whole = byte.into();
    let english = format!("{what}, in the value checked on line {line} at byte {byte}");
    Message::new("schema.place.value_byte", english)
        .public("what", what.said())
        .public("line", line)
        .public("byte", byte)
}

/// What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked.
pub(crate) fn place_value(what: &dyn Says) -> Message<'_> {
    let english = format!("{what}, in the value checked");
    Message::new("schema.place.value", english)
        .public("what", what.said())
}

/// It is said of a schema that is not taken: it checks nothing, rather than a part.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchecked() -> Sentence<'static> {
    Sentence::plain("schema.explained.unchecked", "Nothing was checked against the schema.")
}

/// The value is the document that was checked; the check stopped before its end.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfinished() -> Sentence<'static> {
    Sentence::plain("schema.explained.unfinished", "The value was neither taken nor refused.")
}

/// It is said of a schema that no code can be written from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untyped() -> Sentence<'static> {
    Sentence::plain("schema.explained.untyped", "No types were read from the schema.")
}

/// It is said of the document that is checked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_json_value() -> Sentence<'static> {
    Sentence::plain("schema.explained.json.value", "The JSON cannot be read.")
}

/// It is said of the schema, which is JSON too.
#[cfg(feature = "problem")]
pub(crate) const fn explained_json_schema() -> Sentence<'static> {
    Sentence::plain("schema.explained.json.schema", "The schema cannot be read.")
}

/// A keyword is a word of the language schemas are written in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untaken_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.untaken.what", "The schema uses a keyword that is not taken.")
}

/// JSON Schema is the name of the language, and 2020-12 its edition.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untaken_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.untaken.todo", "Spell the keyword as JSON Schema 2020-12 does, or write the schema without it.")
}

/// A dialect is an edition of the language schemas are written in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_dialect_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.dialect.what", "The schema is of another dialect.")
}

/// JSON Schema is the name of the language, and 2020-12 its edition. What is in backquotes is written so and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_dialect_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.dialect.todo", "Write the schema in JSON Schema 2020-12, and say so in `$schema` or leave it out.")
}

/// Each keyword takes a value of its own kind, such as a number.
#[cfg(feature = "problem")]
pub(crate) const fn explained_invalid_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.invalid.what", "The schema holds a keyword it cannot.")
}

/// The detail beside it names the place.
#[cfg(feature = "problem")]
pub(crate) const fn explained_invalid_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.invalid.todo", "Correct the keyword at that place.")
}

/// A schema can refer to another by its address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_remote_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.remote.what", "The schema refers to a document that was not given.")
}

/// Nothing is fetched from the network.
#[cfg(feature = "problem")]
pub(crate) const fn explained_remote_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.remote.todo", "Hand over every document the schema refers to; nothing is fetched.")
}

/// A schema can refer to a place in a document.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unresolved_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.unresolved.what", "The schema refers to a place that is not a schema.")
}

/// A schema can refer to a place in a document.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unresolved_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.unresolved.todo", "Point the reference at a schema of its document.")
}

/// The name is that of a document, a schema, a key or a type.
#[cfg(feature = "problem")]
pub(crate) const fn explained_duplicate_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.duplicate.what", "The schema gives one name twice.")
}

/// What is in backquotes is written so in a schema and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_duplicate_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.duplicate.todo", "Give each document, `$id`, `$anchor`, key and type a name of its own.")
}

/// A check of this schema would never end.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cycle_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.cycle.what", "The schema reaches itself.")
}

/// To read into the value is to go on to a part of it, such as a member.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cycle_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.cycle.todo", "Read into the value before a schema refers back to itself.")
}

/// How large a schema may be is set by the application.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.too_large.what", "The schema is larger than this application takes.")
}

/// The value is the document that was checked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.too_much.what", "The value is larger than this application checks.")
}

/// The limits are set by the application.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.too_much.todo", "Check a smaller value, or raise the limits.")
}

/// A model of types is what code is written from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmodelled_what() -> Sentence<'static> {
    Sentence::plain("schema.explained.unmodelled.what", "The schema has no model of types.")
}

/// The names are those of kinds of type; a closed set is a type of a few fixed values.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmodelled_todo() -> Sentence<'static> {
    Sentence::plain("schema.explained.unmodelled.todo", "Write the type at that place as a struct, a union, a list, a map or a closed set.")
}
