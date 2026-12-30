//! The types the tests describe their operations with.

use lunarlight_typed::{Typed, Types};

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
