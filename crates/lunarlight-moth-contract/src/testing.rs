//! The types the tests describe their operations with.

use crate::typed::{Typed, Types};
use crate::{Contract, Operation};

/// A note, which names its owner.
pub(crate) struct Note;

impl Typed for Note {
    const NAME: &'static str = "Note";
    const SCHEMA: &'static str = r##"{
        "description": "A note.",
        "type": "object",
        "properties": {
            "text": {"type": "string"},
            "owner": {"$ref": "#/$defs/Owner"},
            "tags": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["text"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}

/// A note's owner, which names a note it pinned: two types that name each
/// other.
pub(crate) struct Owner;

impl Typed for Owner {
    const NAME: &'static str = "Owner";
    const SCHEMA: &'static str = r##"{
        "type": "object",
        "properties": {"id": {"type": "string"}, "pinned": {"$ref": "#/$defs/Note"}},
        "required": ["id"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Note>();
    }
}

/// What a note is written from.
pub(crate) struct NewNote;

impl Typed for NewNote {
    const NAME: &'static str = "NewNote";
    const SCHEMA: &'static str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A shape, a tagged union.
pub(crate) struct Shape;

impl Typed for Shape {
    const NAME: &'static str = "Shape";
    const SCHEMA: &'static str = r#"{
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}}, "required": ["kind", "radius"]},
            {"type": "object", "properties": {"kind": {"const": "square"}, "side": {"type": "number"}}, "required": ["kind", "side"]}
        ]
    }"#;
}

/// A list of notes, which is no object.
pub(crate) struct Notes;

impl Typed for Notes {
    const NAME: &'static str = "Notes";
    const SCHEMA: &'static str = r##"{"type": "array", "items": {"$ref": "#/$defs/Note"}}"##;

    fn uses(types: &mut Types) {
        types.add::<Note>();
    }
}

/// The contract of a service of notes: one of each kind of operation.
pub(crate) fn notes() -> Contract {
    let operations = [
        Operation::get("show note", "/notes/{id}")
            .doc("The note of this id.")
            .query("version", false)
            .answers::<Note>(200),
        Operation::post("write note", "/notes")
            .body::<NewNote>()
            .query("draft", true)
            .answers::<Note>(201),
        Operation::delete("forget note", "/notes/{id}"),
        Operation::put("draw", "/shapes/{name}:draw").body::<Shape>(),
    ];
    operations
        .into_iter()
        .try_fold(Contract::new(), Contract::with)
        .unwrap()
}
