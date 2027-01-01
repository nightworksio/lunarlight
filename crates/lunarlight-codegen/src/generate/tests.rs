use lunarlight_schema::{Schema, Shape};
use oxc_allocator::Allocator;
use oxc_parser::{Parser, ParserReturn};
use oxc_span::SourceType;

use super::*;

mod described;
mod fenced;
mod fieldless;

/// The model of the schema `text`.
fn model(text: &str) -> Model {
    Schema::read(text).unwrap().model().unwrap()
}

/// The files `language` writes for the schema `text`, each name taken twice
/// numbered.
fn files(language: Language, text: &str) -> Vec<File> {
    let generator = Generator::new(language).numbered();
    generator.files(&model(text)).unwrap()
}

/// Each collision of the names of `text` in `language`, as it says itself.
fn collisions(language: Language, text: &str) -> Vec<String> {
    let unkept = Generator::new(language).files(&model(text)).unwrap_err();
    let Unkept::Collided(collided) = unkept else {
        panic!("two names collide: {unkept}");
    };
    collided
        .collisions()
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// The text of the file at `path` among `files`.
fn text<'a>(files: &'a [File], path: &str) -> &'a str {
    files
        .iter()
        .find(|file| file.path() == path)
        .unwrap_or_else(|| panic!("no file {path} among {:?}", paths(files)))
        .text()
}

fn paths(files: &[File]) -> Vec<&str> {
    files.iter().map(File::path).collect()
}

/// Rust's grammar, as syn reads a file.
fn rust(file: &File) -> Result<(), String> {
    syn::parse_file(file.text())
        .map(drop)
        .map_err(|error| error.to_string())
}

/// TypeScript's grammar, as oxc reads a module.
fn typescript(file: &File) -> Result<(), String> {
    let allocator = Allocator::default();
    let ParserReturn {
        diagnostics,
        fatal_error,
        ..
    } = Parser::new(&allocator, file.text(), SourceType::ts()).parse();
    let wrong = diagnostics.iter().count();
    if fatal_error || wrong > 0 {
        return Err(format!("{wrong} diagnostics"));
    }
    Ok(())
}

/// PHP's grammar, as php-rs-parser reads a file.
fn php(file: &File) -> Result<(), String> {
    let parsed = php_rs_parser::parse(file.text());
    if parsed.errors.is_empty() {
        Ok(())
    } else {
        Err(format!("{} errors", parsed.errors.len()))
    }
}

/// A schema that holds every shape and type a model has, a name of each
/// kind that clashes with one a language or the generator keeps, and
/// types that hold themselves.
const EVERY: &str = r##"{
    "$defs": {
        "Pet": {
            "description": "A pet.\nIt says */ and \"\"\" and ?>.",
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "What it is called."},
                "tag": {"type": ["string", "null"]},
                "age": {"type": "integer"},
                "nickname": {"type": ["string", "null"]},
                "kind": {"enum": ["cat", "dog", "big cat"]},
                "mood": {"enum": ["calm", null]},
                "score": {"enum": [1, 2.5, "x", true, null]},
                "type": {"type": "string"},
                "int": {"type": "integer"},
                "x-y": {"type": "boolean"},
                "owner": {
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                },
                "toys": {"type": "array", "items": {"$ref": "#/$defs/Toy"}},
                "labels": {"type": "object", "additionalProperties": {"type": "string"}},
                "place": {"type": "array", "prefixItems": [{"type": "number"}, {"type": "number"}]},
                "friend": {"$ref": "#/$defs/Pet"},
                "anything": {}
            },
            "required": ["name", "tag", "kind"],
            "additionalProperties": false
        },
        "Toy": {
            "oneOf": [
                {
                    "type": "object",
                    "properties": {"kind": {"const": "ball"}, "size": {"type": "number"}},
                    "required": ["kind"]
                },
                {
                    "type": "object",
                    "description": "A stick.",
                    "properties": {"kind": {"const": "stick"}},
                    "required": ["kind"],
                    "additionalProperties": {"type": "integer"}
                }
            ]
        },
        "Id": {"oneOf": [{"type": "string"}, {"type": "integer"}, {"$ref": "#/$defs/Pet"}]},
        "Tree": {"type": "array", "items": {"$ref": "#/$defs/Tree"}},
        "Mod": {"type": "object", "properties": {}, "additionalProperties": false},
        "Index": {"type": "string"},
        "List": {"type": "object", "properties": {"unset": {"type": "integer"}}},
        "Unset": {"type": "integer"}
    },
    "type": "object",
    "properties": {"pets": {"type": "array", "items": {"$ref": "#/$defs/Pet"}}}
}"##;

#[test]
fn every_file_rust_writes_is_read_back_by_its_grammar() {
    let model = model(EVERY);
    let kept = Generator::new(Language::Rust)
        .numbered()
        .kept(&model, rust)
        .unwrap();
    assert!(paths(&kept).contains(&"mod.rs"));
}

#[test]
fn every_file_typescript_writes_is_read_back_by_its_grammar() {
    let model = model(EVERY);
    let kept = Generator::new(Language::TypeScript)
        .numbered()
        .kept(&model, typescript)
        .unwrap();
    assert!(paths(&kept).contains(&"index.ts"));
}

#[test]
fn every_file_php_writes_is_read_back_by_its_grammar() {
    let model = model(EVERY);
    let generator = Generator::new(Language::Php)
        .namespace("acme\\pet store")
        .numbered();
    let kept = generator.kept(&model, php).unwrap();
    assert!(paths(&kept).contains(&"_Unset.php"));
    assert!(text(&kept, "Pet.php").contains("namespace Acme\\PetStore;\n"));
}

#[test]
fn a_file_its_grammar_does_not_read_is_never_kept() {
    let model = model(EVERY);
    let unkept = Generator::new(Language::Python)
        .numbered()
        .kept(&model, |file| {
            if file.path() == "pet.py" {
                Err("no".to_owned())
            } else {
                Ok(())
            }
        })
        .unwrap_err();
    assert_eq!(unkept.kind(), "unread");
    assert_eq!(unkept.to_string(), "pet.py is not read back: no");
    let Unkept::Unread(refused) = unkept else {
        panic!("a grammar refused it: {unkept}");
    };
    assert_eq!(refused.path(), "pet.py");
    assert_eq!(refused.reason(), "no");
    assert_eq!(refused.to_string(), "pet.py is not read back: no");
    assert_eq!(refused.kind(), "unread");
}

#[test]
fn names_a_language_writes_alike_are_refused_each_with_where_it_is() {
    let schema = r#"{"$defs": {
        "a-b": {"type": "object", "properties": {"first-name": {}, "firstName": {}, "+": {}, "-": {}}},
        "a_b": {"enum": ["x y", "x-y"]},
        "Pet": {"type": "object", "properties": {"owner": {"type": "object", "properties": {"id": {}}}}},
        "petOwner": {"type": "string"}
    }}"#;
    let types = [
        "`AB` names both `a-b` and `a_b`",
        "`PetOwner` names both `petOwner` and `Pet owner`",
    ];
    assert_eq!(collisions(Language::TypeScript, schema), types);
    assert_eq!(
        collisions(Language::Python, schema),
        [
            types[0],
            types[1],
            "in `AB`, `first_name` names both `first-name` and `firstName`",
            "in `AB`, `field` names both `+` and `-`",
        ]
    );
    assert_eq!(
        collisions(Language::Php, schema),
        [
            types[0],
            types[1],
            "in `AB`, `firstName` names both `first-name` and `firstName`",
            "in `AB`, `field` names both `+` and `-`",
            "in `AB2`, `XY` names both `x y` and `x-y`",
        ]
    );
    assert_eq!(collisions(Language::Rust, schema).len(), 5);
}

#[test]
fn a_name_whose_file_is_the_generator_s_own_collides_with_it() {
    let schema = r#"{"$defs": {"Mod": {}, "index": {}}}"#;
    let own = |name: &str, text: &str| {
        format!("`{name}`, which names `{text}`, is written to a file the generator keeps")
    };
    assert_eq!(collisions(Language::Rust, schema), [own("Mod", "Mod")]);
    assert_eq!(
        collisions(Language::TypeScript, schema),
        [own("Index", "index")]
    );
    let model = model(schema);
    assert!(Generator::new(Language::Php).files(&model).is_ok());
}

#[test]
fn what_collides_is_answered_in_parts_and_said_in_one_line() {
    let schema = r#"{"$defs": {
        "A": {"type": "object", "properties": {"b-c": {}, "b_c": {}}}, "Mod": {}, "a": {}
    }}"#;
    let refused = Generator::new(Language::Rust)
        .files(&model(schema))
        .unwrap_err();
    let Unkept::Collided(collided) = refused else {
        panic!("two names collide: {refused}");
    };
    assert_eq!(collided.kind(), "collided");
    assert_eq!(
        collided.to_string(),
        "`Mod`, which names `Mod`, is written to a file the generator keeps; \
         `A` names both `A` and `a`; in `A`, `b_c` names both `b-c` and `b_c`"
    );
    let parts: Vec<_> = collided
        .collisions()
        .iter()
        .map(|one| (one.name(), one.within(), one.first(), one.second()))
        .collect();
    assert_eq!(
        parts,
        [
            ("Mod", None, None, "Mod"),
            ("A", None, Some("A"), "a"),
            ("b_c", Some("A"), Some("b-c"), "b_c"),
        ]
    );
    let unkept = Generator::new(Language::Rust)
        .kept(&model(schema), |_| Ok(()))
        .unwrap_err();
    assert_eq!(unkept.kind(), "collided");
    assert_eq!(unkept.to_string(), collided.to_string());
    assert_eq!(unkept, Unkept::from(collided));
}

#[test]
fn a_name_of_the_generator_s_own_yields_and_is_no_collision() {
    let schema = r#"{"$defs": {
        "Held": {"type": "object", "properties": {"rest": {}, "list": {}}, "additionalProperties": {"type": "string"}},
        "Many": {"oneOf": [{"type": "array", "items": {"type": "string"}}, {"type": "array", "items": {"type": "integer"}}]}
    }}"#;
    let model = model(schema);
    let rust = Generator::new(Language::Rust).files(&model).unwrap();
    assert!(text(&rust, "held.rs").contains("    pub rest_2: "));
    assert!(text(&rust, "many.rs").contains("    List2("));
    let python = Generator::new(Language::Python).files(&model).unwrap();
    assert!(text(&python, "held.py").contains("    list_: "));
}

#[test]
fn the_files_are_in_the_order_of_their_paths() {
    for language in Language::ALL {
        let written = files(language, EVERY);
        let mut sorted = paths(&written);
        sorted.sort_unstable();
        assert_eq!(paths(&written), sorted, "{language:?}");
    }
}

#[test]
fn a_name_the_generator_keeps_for_a_file_is_never_a_type_s() {
    let rust = files(Language::Rust, EVERY);
    assert!(text(&rust, "mod.rs").contains("mod mod2;\n"));
    assert!(text(&rust, "mod2.rs").contains("pub struct Mod2 {}"));
    let typescript = files(Language::TypeScript, EVERY);
    assert!(text(&typescript, "index2.ts").contains("export type Index2 = string;"));
    let index = text(&typescript, "index.ts");
    assert!(index.contains("export type { Index2 } from \"./index2.js\";"));
}

#[test]
fn a_type_named_as_a_reserved_word_is_kept_clear_of_it() {
    let php = files(Language::Php, EVERY);
    assert!(text(&php, "List_.php").contains("final readonly class List_\n"));
    let unset = "        public int|_Unset $unset = _Unset::Unset,\n";
    assert!(text(&php, "List_.php").contains(unset));
    assert!(!paths(&php).contains(&"Unset_.php"));
}

#[test]
fn a_type_written_in_place_is_named_by_where_it_is() {
    let rust = files(Language::Rust, EVERY);
    assert!(text(&rust, "pet_owner.rs").contains("pub struct PetOwner {"));
    assert!(text(&rust, "pet_kind.rs").contains("pub enum PetKind {"));
    assert!(text(&rust, "toy_ball.rs").contains("pub struct ToyBall {"));
    assert!(text(&rust, "root.rs").contains("pub struct Root {"));
    let named = Generator::new(Language::Rust)
        .root("pet list")
        .numbered()
        .files(&model(EVERY))
        .unwrap();
    assert!(text(&named, "pet_list.rs").contains("pub struct PetList {"));
}

#[test]
fn rust_tells_a_field_left_out_from_one_that_is_null() {
    let rust = files(Language::Rust, EVERY);
    let pet = text(&rust, "pet.rs");
    assert!(pet.contains(
        "    #[serde(deserialize_with = \"::serde::Deserialize::deserialize\")]\n    \
         pub tag: ::std::option::Option<::std::string::String>,\n"
    ));
    assert!(pet.contains(
        "    #[serde(default, skip_serializing_if = \"::std::option::Option::is_none\")]\n    \
         #[serde(deserialize_with = \"super::_some\")]\n    \
         pub nickname: ::std::option::Option<::std::option::Option<::std::string::String>>,\n"
    ));
    assert!(pet.contains(
        "    #[serde(default, skip_serializing_if = \"::std::option::Option::is_none\")]\n    \
         pub age: ::std::option::Option<i64>,\n"
    ));
    assert!(pet.contains("    pub r#type: ::std::option::Option<::std::string::String>,\n"));
    assert!(pet.contains("    #[serde(rename = \"x-y\")]\n"));
    assert!(pet.contains("#[serde(deny_unknown_fields)]\npub struct Pet {"));
    assert!(text(&rust, "mod.rs").contains("fn _some<'de, D, T>"));
}

#[test]
fn rust_boxes_what_holds_itself_by_value_and_names_an_alias_of_itself() {
    let rust = files(Language::Rust, EVERY);
    let pet = text(&rust, "pet.rs");
    assert!(pet.contains("pub friend: ::std::option::Option<::std::boxed::Box<super::Pet>>,"));
    assert!(pet.contains("pub toys: ::std::option::Option<::std::vec::Vec<super::Toy>>,"));
    let tree = text(&rust, "tree.rs");
    let newtype = "#[serde(transparent)]\npub struct Tree(pub ::std::vec::Vec<super::Tree>);";
    assert!(tree.contains(newtype));
    assert!(text(&rust, "index.rs").contains("pub type Index = ::std::string::String;"));
}

#[test]
fn rust_writes_unions_by_their_tag_and_by_what_they_hold() {
    let rust = files(Language::Rust, EVERY);
    let toy = text(&rust, "toy.rs");
    assert!(toy.contains("#[serde(tag = \"kind\")]\npub enum Toy {"));
    assert!(toy.contains("    #[serde(rename = \"ball\")]\n    Ball(super::ToyBall),\n"));
    assert!(!text(&rust, "toy_ball.rs").contains("pub kind"));
    let id = text(&rust, "id.rs");
    assert!(id.contains("#[serde(untagged)]\npub enum Id {"));
    let options = "    String(::std::string::String),\n    Integer(i64),\n    Pet(super::Pet),\n";
    assert!(id.contains(options));
    let stick = text(&rust, "toy_stick.rs");
    assert!(stick.contains(
        "#[serde(flatten)]\n    pub rest: ::std::collections::BTreeMap<::std::string::String, i64>,"
    ));
}

#[test]
fn typescript_writes_what_is_left_out_and_what_is_null() {
    let typescript = files(Language::TypeScript, EVERY);
    let pet = text(&typescript, "pet.ts");
    assert!(pet.contains("  tag: string | null;\n"));
    assert!(pet.contains("  nickname?: string | null;\n"));
    assert!(pet.contains("  \"x-y\"?: boolean;\n"));
    assert!(pet.contains("  score?: 1 | 2.5 | \"x\" | true | null;\n"));
    assert!(pet.contains("  place?: [number, number];\n"));
    assert!(pet.contains("  labels?: { [key: string]: string };\n"));
    assert!(pet.contains("import type { Toy } from \"./toy.js\";\n"));
    assert!(!pet.contains("import type { Pet }"));
    assert!(text(&typescript, "toy.ts").contains("export type Toy = ToyBall | ToyStick;"));
    let ball = text(&typescript, "toy-ball.ts");
    assert!(ball.contains("export interface ToyBall {\n  kind: \"ball\";\n"));
    assert!(text(&typescript, "toy-stick.ts").contains("  [key: string]: number | \"stick\";\n"));
    assert!(text(&typescript, "pet.ts").contains("It says \\*\\/ and \"\"\" and ?&gt;."));
}

#[test]
fn python_keeps_its_names_clear_of_the_generator_s_and_its_built_ins() {
    let python = files(Language::Python, EVERY);
    let pet = text(&python, "pet.py");
    let int =
        "    int_: int | _Unset = _dataclasses.field(default=_UNSET, metadata={\"json\": \"int\"})";
    assert!(pet.contains(int));
    assert!(pet.contains("    tag: str | None\n"));
    assert!(pet.contains("    nickname: str | None | _Unset = _UNSET\n"));
    assert!(
        pet.contains(
            "    score: _typing.Literal[1, \"x\", True] | float | None | _Unset = _UNSET\n"
        )
    );
    assert!(pet.contains("from ._unset import _UNSET, _Unset\n"));
    assert!(pet.contains("if _typing.TYPE_CHECKING:\n    from .pet_kind import PetKind\n"));
    let ball = text(&python, "toy_ball.py");
    assert!(ball.contains("    kind: _typing.Literal[\"ball\"] = \"ball\"\n"));
    assert!(text(&python, "tree.py").contains("type Tree = list[Tree]\n"));
    assert!(text(&python, "__init__.py").contains("from .pet import Pet as Pet\n"));
}

#[test]
fn php_writes_what_its_own_types_cannot_say_for_phpstan() {
    let php = files(Language::Php, EVERY);
    let pet = text(&php, "Pet.php");
    assert!(pet.contains("final readonly class Pet\n{\n"));
    assert!(pet.contains("        public ?string $tag,\n"));
    assert!(pet.contains("        public int|_Unset $age = _Unset::Unset,\n"));
    assert!(pet.contains("        public string|_Unset|null $nickname = _Unset::Unset,\n"));
    assert!(pet.contains("     * @param list<Toy>|_Unset $toys\n"));
    assert!(pet.contains("     * @param 1|float|'x'|true|_Unset|null $score\n"));
    let score = "        public int|float|string|bool|_Unset|null $score = _Unset::Unset,\n";
    assert!(pet.contains(score));
    assert!(pet.contains("        public mixed $anything = _Unset::Unset,\n"));
    let stick = text(&php, "ToyStick.php");
    assert!(stick.contains("final readonly class ToyStick implements Toy\n"));
    assert!(stick.contains("        public string $kind = 'stick',\n"));
    assert!(stick.contains("        public array $rest = [],\n"));
    assert!(stick.contains("     * @param array<string, int> $rest\n"));
    assert!(text(&php, "Toy.php").contains("interface Toy\n{\n}\n"));
    assert!(!paths(&php).contains(&"Id.php"));
    assert!(!paths(&php).contains(&"Tree.php"));
}

#[test]
fn php_writes_an_alias_that_names_itself_as_mixed_where_it_is_reached_again() {
    let php = files(
        Language::Php,
        r##"{
            "$defs": {"Tree": {"type": "array", "items": {"$ref": "#/$defs/Tree"}}},
            "type": "object",
            "properties": {"tree": {"$ref": "#/$defs/Tree"}},
            "required": ["tree"]
        }"##,
    );
    assert!(text(&php, "Root.php").contains("    /** @param list<mixed> $tree */\n"));
    assert!(text(&php, "Root.php").contains("        public array $tree,\n"));
}

#[test]
fn a_document_of_definitions_alone_is_its_named_types() {
    let rust = files(Language::Rust, r#"{"$defs": {"Note": {"type": "string"}}}"#);
    assert_eq!(paths(&rust), ["mod.rs", "note.rs"]);
    let empty = files(Language::Rust, "{}");
    assert_eq!(paths(&empty), ["mod.rs", "root.rs"]);
    assert!(text(&empty, "root.rs").contains("pub type Root = ::serde_json::Value;"));
}

#[test]
fn a_namespace_of_no_words_is_the_default() {
    let generator = Generator::new(Language::Php).namespace("\\-\\");
    let empty = model(r#"{"type": "object", "properties": {}, "additionalProperties": false}"#);
    let php = generator.files(&empty).unwrap();
    assert!(text(&php, "Root.php").contains("namespace Types;\n"));
    assert_eq!(generator.language(), Language::Php);
}

#[test]
fn rust_re_exports_each_type_through_its_own_module() {
    let rust = files(Language::Rust, EVERY);
    assert!(text(&rust, "mod.rs").contains("pub use self::index::Index;\n"));
    // A module named as a crate is, beside that crate, is read through
    // `self::` and no other way.
    let serde = files(
        Language::Rust,
        r#"{"$defs": {"Serde": {"type": "string"}}}"#,
    );
    assert!(text(&serde, "mod.rs").contains("mod serde;\n\npub use self::serde::Serde;\n"));
}

#[test]
fn a_type_named_from_a_digit_is_named_as_a_type() {
    let rust = files(Language::Rust, r#"{"$defs": {"2fa": {"type": "string"}}}"#);
    assert_eq!(paths(&rust), ["mod.rs", "type2fa.rs"]);
    assert!(text(&rust, "mod.rs").contains("pub use self::type2fa::Type2fa;\n"));
    let python = files(
        Language::Python,
        r#"{"$defs": {"2fa": {"type": "string"}}}"#,
    );
    assert!(text(&python, "type2fa.py").contains("type Type2fa = str\n"));
}

#[test]
fn a_description_is_plain_text_in_every_language() {
    let schema = r#"{"$defs": {"Pet": {"type": "object", "required": ["name"],
        "description": "A pet.\n\n```\nexit(1);\n```\n\n    exit(2);\n@var int\n>>> exit(3)",
        "properties": {"name": {"type": "string", "description": "See [`exit`] & <b>{@link a}</b>"}}}}}"#;
    let rust = files(Language::Rust, schema);
    let pet = text(&rust, "pet.rs");
    let doc = "/// A pet.\n///\n/// \\`\\`\\`\n/// exit(1);\n/// \\`\\`\\`\n///\n/// exit(2);\n\
               /// \\@var int\n/// &gt;&gt;&gt; exit(3)\n";
    assert!(pet.contains(doc), "{pet}");
    let field = "See \\[\\`exit\\`\\] &amp; &lt;b&gt;{\\@link a}&lt;/b&gt;";
    assert!(pet.contains(&format!("    /// {field}\n")), "{pet}");
    let typescript = files(Language::TypeScript, schema);
    let pet = text(&typescript, "pet.ts");
    assert!(
        pet.contains(" * \\@var int\n * &gt;&gt;&gt; exit(3)\n */\n"),
        "{pet}"
    );
    assert!(pet.contains(&format!("  /** {field} */\n")), "{pet}");
    let php = files(Language::Php, schema);
    let pet = text(&php, "Pet.php");
    assert!(
        pet.contains(" * \\@var int\n * &gt;&gt;&gt; exit(3)\n */\n"),
        "{pet}"
    );
    let python = files(Language::Python, schema);
    let pet = text(&python, "pet.py");
    assert!(
        pet.contains("    \\\\@var int\n    &gt;&gt;&gt; exit(3)\n"),
        "{pet}"
    );
    let doubled = field.replace('\\', "\\\\");
    assert!(
        pet.contains(&format!("    \"\"\"{doubled}\"\"\"\n")),
        "{pet}"
    );
}

#[test]
fn a_set_of_strings_and_null_is_its_words_or_null() {
    let schema = r#"{
        "type": "object",
        "properties": {"mood": {"enum": ["string", "calm", null]}},
        "required": ["mood"]
    }"#;
    let php = files(Language::Php, schema);
    let mood = text(&php, "RootMood.php");
    assert!(mood.contains("case String = 'string';"), "{mood}");
    assert!(mood.contains("case Calm = 'calm';"), "{mood}");
    let rust = files(Language::Rust, schema);
    assert!(paths(&rust).contains(&"root_mood.rs"), "{:?}", paths(&rust));
}

#[test]
fn typescript_writes_an_object_of_no_fields_as_an_empty_interface() {
    let typescript = files(
        Language::TypeScript,
        r#"{
            "type": "object",
            "properties": {"empty": {"type": "object", "additionalProperties": false}},
            "required": ["empty"]
        }"#,
    );
    assert!(text(&typescript, "root-empty.ts").contains("export interface RootEmpty {}\n"));
}
/// The item `name` of a plan built by hand, of `body`.
fn planned(name: &str, body: plan::Body) -> plan::Item {
    plan::Item {
        name: name.to_owned(),
        stem: name.to_ascii_lowercase(),
        doc: None,
        body,
        open: false,
        secret: false,
    }
}

#[test]
fn a_value_a_union_was_not_generated_with_is_any_in_rust() {
    // Rust's enum has a variant for it, so no plan it makes holds the type.
    let of = plan::Reference {
        id: 0,
        name: "Shape".to_owned(),
        stem: "shape".to_owned(),
    };
    let plan = Plan {
        collisions: Vec::new(),
        secret: false,
        named: std::collections::BTreeMap::new(),
        items: vec![planned(
            "Other",
            plan::Body::Unrecognised {
                of,
                tag: None,
                known: Vec::new(),
            },
        )],
    };
    let files = rust::files(&plan, Styled::default());
    assert!(text(&files, "other.rs").contains("pub type Other = ::serde_json::Value;\n"));
}

/// The item at `id` of a plan built by hand, named `name`.
fn named(id: usize, name: &str) -> plan::Planned {
    plan::Planned::Item(plan::Reference {
        id,
        name: name.to_owned(),
        stem: name.to_ascii_lowercase(),
    })
}

/// As many as `WIDE` of the item at `id`, named `name`. A walk of a cycle
/// that never stops, as one that takes no note of what it has seen, piles
/// up that many a turn, and so outgrows the memory a test is held to at
/// once rather than turn until the test times out.
fn wide(id: usize, name: &str) -> Vec<plan::Planned> {
    (0..WIDE).map(|_| named(id, name)).collect()
}

const WIDE: usize = 4096;

#[test]
fn typescript_writes_an_alias_that_names_itself_bare_as_unknown() {
    // A schema refuses an alias that names itself bare as a cycle before
    // it is a model, so the plan TypeScript would be handed is built here.
    let nullable = plan::Planned::Nullable(Box::new(named(0, "A")));
    let plan = Plan {
        collisions: Vec::new(),
        secret: false,
        named: std::collections::BTreeMap::new(),
        items: vec![
            planned("A", plan::Body::Alias(nullable)),
            planned(
                "B",
                plan::Body::Untagged(vec![named(2, "C"), plan::Planned::String]),
            ),
            planned(
                "C",
                plan::Body::Untagged(vec![
                    named(1, "B"),
                    plan::Planned::Integer(width::Width::of(None)),
                ]),
            ),
            planned("D", plan::Body::Alias(named(4, "E"))),
            planned("E", plan::Body::Untagged(wide(5, "F"))),
            planned("F", plan::Body::Alias(named(4, "E"))),
        ],
    };
    let written = typescript::files(&plan);
    assert!(text(&written, "a.ts").ends_with("export type A = unknown;\n"));
    assert!(text(&written, "b.ts").ends_with("export type B = unknown;\n"));
    assert!(!text(&written, "b.ts").contains("import"));
    // D reaches a cycle that does not pass through it, which is walked
    // once: D is written as what it names.
    assert!(text(&written, "d.ts").ends_with("export type D = E;\n"));
    assert!(text(&written, "e.ts").ends_with("export type E = unknown;\n"));
    let tree = files(
        Language::TypeScript,
        r##"{"$defs": {"Tree": {"type": "array", "items": {"$ref": "#/$defs/Tree"}}}}"##,
    );
    assert!(text(&tree, "tree.ts").ends_with("export type Tree = Tree[];\n"));
}

#[test]
fn rust_walks_a_cycle_of_aliases_an_alias_reaches_once() {
    // Forest reaches the cycle of Tree and Leaf, which does not pass
    // through it: Forest is an alias, and the two are newtypes.
    let list = plan::Planned::List(Box::new(named(1, "Tree")));
    let plan = Plan {
        collisions: Vec::new(),
        secret: false,
        named: std::collections::BTreeMap::new(),
        items: vec![
            planned("Forest", plan::Body::Alias(named(1, "Tree"))),
            planned(
                "Tree",
                plan::Body::Alias(plan::Planned::Tuple(wide(2, "Leaf"))),
            ),
            planned("Leaf", plan::Body::Alias(list)),
        ],
    };
    let written = rust::files(&plan, Styled::default());
    assert!(text(&written, "forest.rs").ends_with("pub type Forest = super::Tree;\n"));
    let newtype = "#[serde(transparent)]\npub struct Leaf(pub ::std::vec::Vec<super::Tree>);\n";
    assert!(text(&written, "leaf.rs").ends_with(newtype));
}

#[test]
fn php_keeps_a_field_s_json_name_where_it_is_named_apart() {
    let php = files(Language::Php, EVERY);
    let pet = text(&php, "Pet.php");
    let renamed = "        #[_Json('x-y')]\n        public bool|_Unset $xY = _Unset::Unset,\n";
    assert!(pet.contains(renamed));
    assert!(!pet.contains("#[_Json('type')]"));
    let json = text(&php, "_Json.php");
    assert!(json.contains(
        "#[\\Attribute(\\Attribute::TARGET_PARAMETER | \\Attribute::TARGET_PROPERTY)]\n\
         final readonly class _Json\n{\n    public function __construct(\n        \
         public string $name,\n    ) {\n    }\n}\n"
    ));
    let plain = files(
        Language::Php,
        r#"{"type": "object", "properties": {"name": {}}}"#,
    );
    assert!(!paths(&plain).contains(&"_Json.php"));
}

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
    for language in Language::ALL {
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

#[test]
fn what_is_opened_is_asked_of_the_parts_of_the_model() {
    let model = model(
        r##"{"$defs": {
            "Colour": {"enum": ["red", "blue"]},
            "Told": {"anyOf": [{"$ref": "#/$defs/Tone"}, {"type": "string"}]},
            "Tone": {"enum": ["red", "blue"]},
            "Reach": {"anyOf": [
                {"enum": ["all"]},
                {"type": "object", "properties": {"only": {"type": "string"}}, "required": ["only"]}
            ]},
            "Shape": {"oneOf": [
                {"type": "object", "properties": {"kind": {"const": "dot"}}, "required": ["kind"]},
                {"type": "object", "properties": {"kind": {"const": "line"}}, "required": ["kind"]}
            ]}
        }}"##,
    );
    let opened = Opened::of(&model);
    let found: Vec<(&str, bool, Option<Vec<&str>>)> = model
        .definitions()
        .iter()
        .map(|definition| {
            let any = match &definition.shape {
                Shape::Alias(ty) => opened.holds_any(ty),
                _ => false,
            };
            let known = opened.known(&definition.shape);
            let known = known.map(|known| known.iter().map(String::as_str).collect());
            (definition.name.as_str(), any, known)
        })
        .collect();
    // `Tone` is equal to `Colour`, and closed for `Told` to be read by.
    assert_eq!(
        found,
        [
            ("Colour", true, None),
            ("Reach", false, Some(vec!["all", "only"])),
            ("Shape", false, Some(vec!["dot", "line"])),
            ("Told", false, None),
            ("Tone", false, None),
        ]
    );
}

#[test]
fn a_language_with_no_shapes_of_its_own_writes_what_it_does_without_them() {
    let text =
        r#"{"type":"object","properties":{"id":{"type":"string"}},"additionalProperties":false}"#;
    for language in [Language::Rust, Language::TypeScript] {
        let plain = files(language, text);
        let shapes = Generator::new(language).numbered().shapes();
        assert_eq!(shapes.files(&model(text)), Ok(plain));
    }
}

/// The model of the schema `text`, whose secrets `x-secret` marks.
fn marked(text: &str) -> Model {
    let limits = lunarlight_schema::Limits::new();
    Schema::read_marking("", &[("", text)], limits, "x-secret")
        .unwrap()
        .model()
        .unwrap()
}

#[test]
fn a_shape_that_would_print_a_secret_is_refused_and_each_that_would_is_named() {
    let model = marked(
        r##"{"$defs": {
            "A": {"type": "string", "x-secret": true},
            "B": {"properties": {
                "a": {"$ref": "#/$defs/A"},
                "c": {"properties": {"d": {}}, "x-secret": true}
            }}
        }}"##,
    );
    for language in [Language::Php, Language::Python] {
        let refused = Generator::new(language).shapes().files(&model).unwrap_err();
        assert_eq!(refused.kind(), "shown");
        assert_eq!(
            refused.to_string(),
            "`A`, `B`, `BC` would print a secret as a shape"
        );
        let Unkept::Shown(shown) = refused else {
            panic!("a shape would show it: {refused}");
        };
        assert_eq!(shown.types(), ["A", "B", "BC"]);
    }
    let told = Generator::new(Language::Php).shapes_with_secrets();
    assert_eq!(told.files(&model).unwrap_err().kind(), "shown");
    // Whichever is asked last, what was asked by name is written.
    let told = Generator::new(Language::Python).shapes_with_secrets();
    let files = told.files(&model).unwrap();
    assert_eq!(told.shapes().files(&model), Ok(files));
    for language in Language::ALL {
        assert!(Generator::new(language).files(&model).is_ok());
    }
    for language in [Language::Rust, Language::TypeScript] {
        let plain = Generator::new(language).files(&model);
        assert!(plain.is_ok());
        assert_eq!(Generator::new(language).shapes().files(&model), plain);
        let told = Generator::new(language).shapes_with_secrets();
        assert_eq!(told.files(&model), plain);
    }
}

#[test]
fn what_a_field_of_every_kind_hides_is_found_through_each_name_it_goes_by() {
    // An alias that names itself ends where it is reached again.
    let model = marked(
        r##"{"$defs": {
            "Key": {"type": "string", "x-secret": true},
            "Keys": {"type": "array", "items": {"$ref": "#/$defs/Key"}},
            "Tree": {"type": "array", "items": {"$ref": "#/$defs/Tree"}},
            "Either": {"anyOf": [{"$ref": "#/$defs/Tree"}, {"$ref": "#/$defs/Keys"}]},
            "Plain": {"properties": {"tree": {"$ref": "#/$defs/Tree"}}},
            "Held": {"properties": {
                "either": {"$ref": "#/$defs/Either"}, "plain": {"$ref": "#/$defs/Plain"}
            }}
        }}"##,
    );
    let python = Generator::new(Language::Python).files(&model).unwrap();
    let held = text(&python, "held.py");
    assert!(held.contains(
        "    either: Either | _Unset = _dataclasses.field(default=_UNSET, repr=False)\n"
    ));
    assert!(held.contains("    plain: Plain | _Unset = _UNSET\n"));
    assert!(text(&python, "plain.py").contains("    tree: Tree | _Unset = _UNSET\n"));
}

#[test]
fn a_field_of_php_is_named_as_the_parameter_that_is_promoted_to_it() {
    // `$this` is no parameter, and `$class` is one, though no constant of a
    // class may be named `class`.
    let schema = r#"{"type": "object", "required": ["this", "class"],
        "properties": {"this": {"type": "string"}, "class": {"type": "string"}}}"#;
    let php = files(Language::Php, schema);
    let root = text(&php, "Root.php");
    assert!(root.contains("public string $this_,"), "{root}");
    assert!(root.contains("public string $class,"), "{root}");
}

#[test]
fn a_width_is_read_from_the_one_list_of_them() {
    let names: Vec<&str> = WIDTHS.iter().map(|(format, _)| *format).collect();
    assert_eq!(
        names,
        [
            "int8", "int16", "int32", "int64", "int", "uint8", "uint16", "uint32", "uint64", "uint"
        ]
    );
    for (format, held) in WIDTHS {
        assert_eq!(width::Width::of(Some(format)).rust(), held, "{format}");
    }
    // A format that names none of them, or none at all, is 64 bits with a
    // sign, whichever of them it is written like.
    for other in [None, Some("uint128"), Some("Int8"), Some("")] {
        assert_eq!(width::Width::of(other).rust(), "i64", "{other:?}");
    }
}
