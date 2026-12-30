//! The types the tests describe their operations with.

use std::marker::PhantomData;

use lunarlight_typed::{Typed, Types};

use crate::{Contract, Operation, Ruling};

/// A note, which names its owner.
pub(crate) struct Note;

impl Typed for Note {
    const NAME: &str = "Note";
    const SCHEMA: &str = r##"{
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
    const NAME: &str = "Owner";
    const SCHEMA: &str = r##"{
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
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A shape, a tagged union.
pub(crate) struct Shape;

impl Typed for Shape {
    const NAME: &str = "Shape";
    const SCHEMA: &str = r#"{
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}}, "required": ["kind", "radius"]},
            {"type": "object", "properties": {"kind": {"const": "square"}, "side": {"type": "number"}}, "required": ["kind", "side"]}
        ]
    }"#;
}

/// A list of notes, which is no object.
pub(crate) struct Notes;

impl Typed for Notes {
    const NAME: &str = "Notes";
    const SCHEMA: &str = r##"{"type": "array", "items": {"$ref": "#/$defs/Note"}}"##;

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

/// A thing of one string field.
pub(crate) struct Leaf;

impl Typed for Leaf {
    const NAME: &str = "Leaf";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"id": {"type": "string"}}}"#;
}

/// A list of names, which is another type by a name of its own.
pub(crate) struct Names;

impl Typed for Names {
    const NAME: &str = "Names";
    const SCHEMA: &str = r#"{"type": "array", "items": {"type": "string"}}"#;
}

/// A string or a leaf, which no member tags.
pub(crate) struct Either;

impl Typed for Either {
    const NAME: &str = "Either";
    const SCHEMA: &str = r##"{"anyOf": [{"type": "string"}, {"$ref": "#/$defs/Leaf"}]}"##;

    fn uses(types: &mut Types) {
        types.add::<Leaf>();
    }
}

/// An object of a field of each kind of type, whose other members are
/// each an [`Either`].
pub(crate) struct Everything;

impl Typed for Everything {
    const NAME: &str = "Everything";
    const SCHEMA: &str = r##"{
        "type": "object",
        "properties": {
            "any": {},
            "nothing": {"type": "null"},
            "flag": {"type": "boolean"},
            "count": {"type": "integer"},
            "level": {"enum": [null, true, 1, "high"]},
            "pair": {"type": "array", "prefixItems": [{"$ref": "#/$defs/Names"}, {"type": "number"}], "items": false},
            "scores": {"type": "object", "additionalProperties": {"type": "integer"}},
            "maybe": {"type": ["string", "null"]},
            "inner": {"type": "object", "properties": {"leaf": {"$ref": "#/$defs/Leaf"}}}
        },
        "required": ["flag"],
        "additionalProperties": {"$ref": "#/$defs/Either"}
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Names>();
        types.add::<Leaf>();
        types.add::<Either>();
    }
}

/// A contract whose types are of every kind a schema is modelled as.
pub(crate) fn everything() -> Contract {
    let keep = Operation::post("keep", "/things")
        .body::<Everything>()
        .answers::<Everything>(200);
    Contract::new().with(keep).unwrap()
}

/// Rules of the kinds named, in that order, over a body of `T`: what a
/// server's own rules say of themselves.
pub(crate) struct Kinds<T>(pub(crate) Vec<&'static str>, PhantomData<T>);

impl<T> Kinds<T> {
    /// Rules of `kinds`.
    pub(crate) fn of(kinds: &[&'static str]) -> Self {
        Self(kinds.to_vec(), PhantomData)
    }
}

impl<T: Typed> Ruling for Kinds<T> {
    type Body = T;

    fn kinds(&self) -> impl Iterator<Item = &'static str> {
        self.0.iter().copied()
    }
}
