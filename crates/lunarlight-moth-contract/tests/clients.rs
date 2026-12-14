//! The clients in Python and PHP, which no Rust parser reads, as their own
//! programs take them: every file compiled, and the client run over a
//! transport that answers as the round trip in `tests/clients/` says, so
//! the reader and the writer of the types' JSON are run and not only
//! written. Each needs its language's program and node, which drives it,
//! so each is ignored unless it is asked for, as `just contract-clients`
//! asks.

use lunarlight_json::New;
use lunarlight_moth_contract::{Client, Contract, Error, Language, Operation, Typed, Types};

/// A note, with a member whose JSON name is no identifier and a map.
struct Note;

impl Typed for Note {
    const NAME: &'static str = "Note";
    const SCHEMA: &'static str = r##"{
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
struct Owner;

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
struct NewNote;

impl Typed for NewNote {
    const NAME: &'static str = "NewNote";
    const SCHEMA: &'static str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A shape, a tagged union, which is sent and answered.
struct Shape;

impl Typed for Shape {
    const NAME: &'static str = "Shape";
    const SCHEMA: &'static str = r#"{
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}}, "required": ["kind", "radius"]},
            {"type": "object", "properties": {"kind": {"const": "square"}, "side": {"type": "number"}}, "required": ["kind", "side"]}
        ]
    }"#;
}

/// The contract the round trips call: one operation of each kind.
fn notes() -> Result<Contract, Error> {
    [
        Operation::get("show note", "/notes/{id}")
            .query("version", false)
            .answers::<Note>(200),
        Operation::post("write note", "/notes")
            .body::<NewNote>()
            .query("draft", true)
            .answers::<Note>(201),
        Operation::delete("forget note", "/notes/{id}"),
        Operation::put("draw", "/shapes/{name}:draw").body::<Shape>(),
        Operation::get("show shape", "/shapes/{name}").answers::<Shape>(200),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
}

/// The files of the client in `language`, as the JSON array of their paths
/// and texts that `tests/clients.mjs` writes out.
fn files(language: Language) -> Result<String, Error> {
    let files = Client::new(language).files(&notes()?)?;
    let each = files.iter().map(|file| {
        New::Object(vec![
            ("path", New::String(&file.path)),
            ("text", New::String(&file.text)),
        ])
    });
    Ok(New::Array(each.collect()).compact())
}

#[test]
#[ignore = "it needs node and python3"]
fn the_python_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "python",
        files(Language::Python).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node and php 8.4"]
fn the_php_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "php",
        files(Language::Php).unwrap()
    )
    .unwrap();
}
