//! What a model rarely holds: null and `false` among values, and names that are one name cased.

use super::*;

/// A schema of what [`EVERY`] leaves out: null and `false` among values,
/// names that are one name cased, a name of no word, a doc on a type of no
/// members, a tag named apart from the member it is, unions that hold
/// null and every kind of type, and aliases that reach one another.
const EDGES: &str = r##"{
    "$defs": {
        "Colour": {"enum": ["red", "red", "green"]},
        "a-b": {"type": "string"},
        "a_b": {"type": "integer"},
        "a b": {"type": "boolean"},
        "Note": {"type": "string", "description": "A note."},
        "Notes": {"type": "array", "items": {"$ref": "#/$defs/Note"}},
        "Shapes": {"type": "array", "items": {"$ref": "#/$defs/Shape"}},
        "Pair": {"type": "array", "prefixItems": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Note"}], "items": false},
        "Again": {"$ref": "#/$defs/Note"},
        "Either": {"anyOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Again"}]},
        "Empty": {"type": "object", "properties": {}, "additionalProperties": false, "description": "Nothing at all."},
        "Mixed": {"anyOf": [
            {"anyOf": [{"type": "null"}]},
            {},
            {"type": "string"},
            {"type": "boolean"},
            {"type": ["integer", "null"]},
            {"type": "number"},
            {"type": "array"},
            {"type": "array", "prefixItems": [{}], "items": false},
            {"type": "object", "additionalProperties": {"type": "string"}}
        ]},
        "Shape": {"oneOf": [
            {"properties": {"kind-of": {"const": "a"}}, "required": ["kind-of"]},
            {"properties": {"kind-of": {"const": "b"}}, "required": ["kind-of"]}
        ]},
        "Loose": {"type": "object", "properties": {"any": {}}, "additionalProperties": {"type": "string"}}
    },
    "type": "object",
    "properties": {
        "_": {"type": "null"},
        "flags": {"enum": [true, false, 1]},
        "none": {"enum": [null]},
        "maybes": {"type": "array", "items": {"type": ["string", "null"]}},
        "colour": {"$ref": "#/$defs/Colour"},
        "ab": {"$ref": "#/$defs/a-b"},
        "ab2": {"$ref": "#/$defs/a_b"},
        "ab3": {"$ref": "#/$defs/a b"},
        "notes": {"$ref": "#/$defs/Notes"},
        "shapes": {"$ref": "#/$defs/Shapes"},
        "pair": {"$ref": "#/$defs/Pair"},
        "either": {"$ref": "#/$defs/Either"},
        "empty": {"$ref": "#/$defs/Empty"},
        "mixed": {"$ref": "#/$defs/Mixed"},
        "shape": {"$ref": "#/$defs/Shape"},
        "loose": {"$ref": "#/$defs/Loose"}
    }
}"##;

#[test]
fn every_file_of_the_edges_is_read_back_by_its_grammar() {
    let model = model(EDGES);
    let kept = Generator::new(Language::Rust).numbered().kept(&model, rust);
    assert!(kept.is_ok(), "{:?}", kept.err());
    let kept = Generator::new(Language::TypeScript)
        .numbered()
        .kept(&model, typescript);
    assert!(kept.is_ok(), "{:?}", kept.err());
    let kept = Generator::new(Language::Php).numbered().kept(&model, php);
    assert!(kept.is_ok(), "{:?}", kept.err());
}

#[test]
fn null_and_false_are_written_as_each_language_writes_them() {
    let rust = files(Language::Rust, EDGES);
    let root = text(&rust, "root.rs");
    assert!(root.contains("    pub field: ::std::option::Option<()>,\n"));
    assert!(root.contains("::std::vec::Vec<::std::option::Option<::std::string::String>>"));
    let mixed = text(&rust, "mixed.rs");
    for variant in [
        "    Null,\n",
        "    Value(::serde_json::Value),\n",
        "    String(::std::string::String),\n",
        "    Boolean(bool),\n",
        "    Integer(::std::option::Option<i64>),\n",
        "    Number(f64),\n",
        "    List(::std::vec::Vec<::serde_json::Value>),\n",
        "    Tuple((::serde_json::Value,)),\n",
        "    Map(::std::collections::BTreeMap<::std::string::String, ::std::string::String>),\n",
    ] {
        assert!(mixed.contains(variant), "{variant}");
    }
    let typescript = files(Language::TypeScript, EDGES);
    let root = text(&typescript, "root.ts");
    assert!(root.contains("  _?: null;\n"));
    assert!(root.contains("  flags?: true | false | 1;\n"));
    assert!(root.contains("  maybes?: (string | null)[];\n"));
    assert!(text(&typescript, "loose.ts").contains("  [key: string]: unknown;\n"));
    let python = files(Language::Python, EDGES);
    let root = text(&python, "root.py");
    assert!(root.contains("field: None | _Unset"));
    assert!(root.contains("_typing.Literal[True, False, 1]"));
    let php = files(Language::Php, EDGES);
    let root = text(&php, "Root.php");
    assert!(root.contains("true|false|1|_Unset $flags"));
    assert!(root.contains("public ?_Unset $field = _Unset::Unset,\n"));
}

#[test]
fn names_that_case_alike_are_numbered_and_a_name_of_no_word_falls_back() {
    let python = files(Language::Python, EDGES);
    for path in ["ab.py", "ab2.py", "ab3.py"] {
        assert!(paths(&python).contains(&path), "{path}");
    }
    let colour = text(&python, "colour.py");
    assert!(colour.contains("type Colour = _typing.Literal[\"red\", \"green\"]\n"));
    let php = files(Language::Php, EDGES);
    assert!(
        text(&php, "Colour.php").contains("    case Red = 'red';\n    case Green = 'green';\n")
    );
}

/// Two fields, and two words of a set, that differ in case alone.
const CASED: &str = r#"{"$defs": {
    "Owner": {"type": "object", "properties": {
        "userId": {"type": "string"}, "userid": {"type": "string"}
    }},
    "Mode": {"enum": ["userId", "userid"]}
}}"#;

#[test]
fn names_that_differ_in_case_alone_are_two_names_where_the_language_reads_two() {
    // A variant of Rust and a variable or a case of PHP are read by every
    // byte: neither is numbered, and nothing collided where none may be.
    let rust = files(Language::Rust, CASED);
    assert!(text(&rust, "mode.rs").contains(
        "    #[serde(rename = \"userId\")]\n    UserId,\n    #[serde(rename = \"userid\")]\n    Userid,\n}\n"
    ));
    let php = files(Language::Php, CASED);
    assert!(text(&php, "Owner.php").contains(
        "        public string|_Unset $userId = _Unset::Unset,\n        public string|_Unset $userid = _Unset::Unset,\n"
    ));
    assert!(
        text(&php, "Mode.php")
            .contains("    case UserId = 'userId';\n    case Userid = 'userid';\n")
    );
    for language in Generator::LANGUAGES {
        let strict = Generator::new(language).files(&model(CASED));
        assert!(strict.is_ok(), "{language:?}");
    }
}

#[test]
fn names_that_differ_in_case_alone_are_one_name_of_a_type_in_php() {
    let mut types = plan::Members::new(Language::Php, Place::Type, &[]);
    assert_eq!(
        types.take_cased("userId", "x", Casing::Pascal).name,
        "UserId"
    );
    assert_eq!(
        types.take_cased("userid", "x", Casing::Pascal).name,
        "Userid2"
    );
    let mut exact = plan::Members::new(Language::Rust, Place::Type, &[]);
    assert_eq!(
        exact.take_cased("userId", "x", Casing::Pascal).name,
        "UserId"
    );
    assert_eq!(
        exact.take_cased("userid", "x", Casing::Pascal).name,
        "Userid"
    );
    let mut cases = plan::Members::new(Language::Php, Place::Member, &[]);
    assert_eq!(
        cases.take_cased("userId", "x", Casing::Pascal).name,
        "UserId"
    );
    assert_eq!(
        cases.take_cased("userid", "x", Casing::Pascal).name,
        "Userid"
    );
}

#[test]
fn a_doc_follows_a_python_type_and_opens_a_class_of_no_members() {
    let python = files(Language::Python, EDGES);
    assert!(text(&python, "note.py").contains("type Note = str\n\"\"\"A note.\"\"\"\n"));
    assert!(text(&python, "empty.py").contains("class Empty:\n    \"\"\"Nothing at all.\"\"\"\n"));
    let shape = text(&python, "shape_a.py");
    assert!(shape.contains("_dataclasses.field(default=\"a\", metadata={\"json\": \"kind-of\"})"));
}
