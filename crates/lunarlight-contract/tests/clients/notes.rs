//! The contract the round trips of the clients call, and its types: one
//! description for the test that runs each client and for the test that
//! holds the client in Rust to what its generator writes.

use lunarlight_contract::{Carrier, Contract, Error, Held, Keyed, Operation, Typed};
use lunarlight_typed::Types;

/// A note, with a member whose JSON name is no identifier and a map.
pub struct Note;

impl Typed for Note {
    const NAME: &str = "Note";
    const SCHEMA: &str = r##"{
        "type": "object",
        "properties": {
            "text": {"type": "string"},
            "created-at": {"type": "string"},
            "owner": {"$ref": "#/$defs/Owner"},
            "tags": {"type": "array", "items": {"type": "string"}},
            "meta": {"type": "object", "additionalProperties": {"type": "integer"}}
        },
        "required": ["text"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}

/// A note's owner, which names a note it pinned: two types that name each
/// other.
pub struct Owner;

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
pub struct NewNote;

impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A shape, a tagged union, which is sent and answered.
pub struct Shape;

impl Typed for Shape {
    const NAME: &str = "Shape";
    const SCHEMA: &str = r#"{
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}}, "required": ["kind", "radius"]},
            {"type": "object", "properties": {"kind": {"const": "square"}, "side": {"type": "number"}}, "required": ["kind", "side"]}
        ]
    }"#;
}

/// The contract the round trips call: one operation of each kind, each
/// but a public one sent with a credential in a header of its own, two
/// that name the problems they refuse with, one of which declines with an
/// answer too, one that streams events,
/// two that answer a file, in memory and streamed, one that answers a
/// list, one that reads a list and answers one or nothing, one that
/// answers a file of one content type, and two asked with a key, one that
/// always is and one that may be.
pub fn notes() -> Result<Contract, Error> {
    [
        Operation::get("show note", "/notes/{id}")
            .query("version", false)
            .answers::<Note>(200),
        Operation::post("write note", "/notes")
            .body::<NewNote>()
            .query("draft", true)
            .answers::<Note>(201)
            .refuses("NOTE_TAKEN", 409),
        Operation::delete("forget note", "/notes/{id}").public(),
        Operation::put("draw", "/shapes/{name}:draw").body::<Shape>(),
        Operation::get("show shape", "/shapes/{name}").answers::<Shape>(200),
        Operation::post("archive note", "/notes/{id}/archive")
            .answers::<Note>(200)
            .answers::<Owner>(202)
            .answers_nothing(204)
            .declines::<Note>(409)
            .refuses("NOTE_SHIPPED", 409)
            .refuses("NOTE_GONE", 410),
        Operation::get("find notes", "/notes")
            .query_repeated("tag", true)
            .query_repeated("not", false)
            .answers::<Note>(200),
        Operation::get("follow note", "/notes/{id}/events")
            .streams::<Note>(200)
            .refuses("NOTE_GONE", 410),
        Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory),
        Operation::get("download note", "/notes/{id}/download").answers_file(200, Held::Stream),
        Operation::get("list notes", "/notebook").answers_list::<Note>(200),
        Operation::put("replace notes", "/notebook")
            .body_list::<NewNote>()
            .answers_list::<Note>(200)
            .answers_nothing(202),
        Operation::get("show picture", "/notes/{id}/picture").answers_file_of(
            200,
            Held::Memory,
            "image/png",
        ),
        Operation::post("ship note", "/notes/{id}/ship").keyed(Keyed::Required),
        Operation::post("copy note", "/notes/{id}/copy")
            .doc("Copies a note.")
            .query("to", false)
            .answers::<Note>(201)
            .keyed(Keyed::Optional),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)?
    .guarded_by(Carrier::header("X-Token"))
}
