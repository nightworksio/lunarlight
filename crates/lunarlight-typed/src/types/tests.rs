use super::*;

/// A note, which names its owner.
struct Note;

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
struct Owner;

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
struct NewNote;

impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A type named as `Note` is, of another schema.
struct OtherNote;

impl Typed for OtherNote {
    const NAME: &str = "Note";
    const SCHEMA: &str = r#"{"type": "object"}"#;
}

#[test]
fn a_type_is_added_with_the_types_it_uses_each_once() {
    let mut types = Types::default();
    types.add::<Note>();
    types.add::<Owner>();
    types.add::<NewNote>();
    let names: Vec<&str> = types.held.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Note", "Owner", "NewNote"]);
    assert_eq!(types.held[0].1, Note::SCHEMA);
    assert_eq!(types.doubled(), None);
}

#[test]
fn a_name_added_with_another_schema_is_doubled_once() {
    let mut types = Types::default();
    types.add::<Note>();
    types.add::<OtherNote>();
    types.add::<OtherNote>();
    assert_eq!(types.doubled, ["Note"]);
    assert_eq!(types.doubled(), Some("Note"));
    assert_eq!(types.held.len(), 2);
}

#[test]
fn a_type_that_uses_none_adds_itself_alone() {
    let mut types = Types::default();
    types.add::<OtherNote>();
    assert_eq!(
        types.held,
        [("Note".to_owned(), OtherNote::SCHEMA.to_owned())]
    );
}

/// Each type `types` holds, by its name and its schema.
fn held(types: &Types) -> Vec<(&str, &str)> {
    types.each().collect()
}

#[test]
fn a_schema_s_own_definitions_are_types_beside_it() {
    let mut types = Types::default();
    types.insert(
        "Tree",
        r##"{
            "type": "object",
            "properties": {"under": {"$ref": "#"}, "leaf": {"$ref": "#/$defs/Leaf"}, "$defs": {}},
            "default": {"$ref": "#"},
            "$defs": {"Leaf": {"type": "object", "properties": {"of": {"$ref": "#"}}}}
        }"##,
    );
    assert_eq!(
        held(&types),
        [
            (
                "Tree",
                r##"{"type":"object","properties":{"under":{"$ref":"#/$defs/Tree"},"leaf":{"$ref":"#/$defs/Leaf"},"$defs":{}},"default":{"$ref":"#"}}"##
            ),
            (
                "Leaf",
                r##"{"type":"object","properties":{"of":{"$ref":"#/$defs/Tree"}}}"##
            ),
        ]
    );
}

#[test]
fn a_schema_that_names_itself_and_defines_nothing_is_moved_too() {
    let mut types = Types::default();
    types.insert("Tree", r##"{"items": {"$ref": "#"}}"##);
    assert_eq!(
        held(&types),
        [("Tree", r##"{"items":{"$ref":"#/$defs/Tree"}}"##)]
    );
}

#[test]
fn a_schema_with_nothing_to_move_is_as_it_is_written_and_so_is_one_that_is_none() {
    let mut types = Types::default();
    types.insert("Note", " {\"type\": \"object\"} ");
    types.insert("Broken", "{");
    assert_eq!(
        held(&types),
        [("Note", " {\"type\": \"object\"} "), ("Broken", "{")]
    );
}

#[test]
fn a_type_described_uses_what_another_holds() {
    let owner = Described::of::<Owner>();
    assert_eq!(owner.name(), "Owner");
    let other = Described::new("Note", OtherNote::SCHEMA);
    let both = Described::new("Both", "{}").using(&owner).using(&other);
    assert_eq!(both.name(), "Both");
    let names: Vec<&str> = held(&both.types)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["Both", "Owner", "Note"]);
    // A type another holds twice under one name is not made whole by a third.
    let again = Described::new("Again", "{}").using(&both);
    assert_eq!(
        [both.types.doubled, again.types.doubled],
        [["Note"], ["Note"]]
    );
}

#[test]
fn a_document_stands_by_itself_with_each_type_it_names() {
    let owner = Described::new("Owner", r#"{"type":"object"}"#);
    assert_eq!(owner.document().unwrap(), r#"{"type":"object"}"#);

    let note = r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Owner"}}}"##;
    let noted = Described::new("Note", note).using(&owner);
    assert_eq!(
        noted.document().unwrap(),
        r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Owner"}},"$defs":{"Owner":{"type":"object"}}}"##
    );

    // A type that names itself is held beside itself.
    let tree = r##"{"type":"object","properties":{"under":{"$ref":"#/$defs/Tree"}}}"##;
    assert_eq!(
        Described::new("Tree", tree).document().unwrap(),
        format!(
            r##"{{"type":"object","properties":{{"under":{{"$ref":"#/$defs/Tree"}}}},"$defs":{{"Tree":{tree}}}}}"##
        )
    );
}

#[test]
fn a_document_is_refused_for_what_keeps_it_from_being_one() {
    let refused = |described: &Described| {
        let error = described.document().unwrap_err();
        (error.kind(), error.at().to_owned())
    };
    let named = |schema: &str| Described::new("Note", schema);
    let note = named(r#"{"type":"object"}"#);
    let other = Described::new("Note", r#"{"type":"object","properties":{}}"#);
    assert_eq!(refused(&note.using(&other)), ("conflict", "Note".into()));
    assert_eq!(
        refused(&named(
            r#"{"type":"object","properties":{"at":{"type":"string","format":"emali"}}}"#
        )),
        ("format", "Note".into())
    );
    for schema in [r#"{"type":"string"}"#, r#"{"type":["object"]}"#, "{}"] {
        assert_eq!(refused(&named(schema)), ("shape", "Note".into()));
    }
    for schema in [
        "{",
        r#"{"type":"object","minimun":1}"#,
        r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Owner"}}}"##,
    ] {
        assert_eq!(
            refused(&named(schema)),
            ("schema", "Note".into()),
            "{schema}"
        );
    }
}

#[test]
fn a_name_is_written_into_a_reference_as_a_token_of_a_pointer() {
    assert_eq!(Types::reference("Owner"), "#/$defs/Owner");
    assert_eq!(Types::reference("a/b~c"), "#/$defs/a~1b~0c");
    // `~1` is read as `/` and `~01` as `~1`, so the order of the two is
    // the one RFC 6901 gives.
    assert_eq!(Types::reference("~1"), "#/$defs/~01");
    // What a fragment cannot hold is percent-encoded, a `%` among it, as
    // the reader decodes the fragment before it reads the pointer.
    assert_eq!(Types::reference("a b%\"é"), "#/$defs/a%20b%25%22%C3%A9");
    assert_eq!(Types::reference("a:b@c?"), "#/$defs/a:b@c?");
}

#[test]
fn a_type_whose_name_holds_a_slash_names_itself_and_is_found() {
    let mut types = Types::default();
    types.insert("a/b~c", r##"{"items": {"$ref": "#"}}"##);
    assert_eq!(
        held(&types),
        [("a/b~c", r##"{"items":{"$ref":"#/$defs/a~1b~0c"}}"##)]
    );
    // The reference resolves to the type, so the document is a schema.
    let tree = r##"{"type":"object","properties":{"under":{"$ref":"#/$defs/a~1b"}}}"##;
    assert_eq!(
        Described::new("a/b", tree).document().unwrap(),
        format!(
            r##"{{"type":"object","properties":{{"under":{{"$ref":"#/$defs/a~1b"}}}},"$defs":{{"a/b":{tree}}}}}"##
        )
    );
}
