use serde_json::json;

use super::*;

const README_HEAD: &str = "\
# Vectors

## The components

| Component | Its shapes are written in | A case's kind is told by |
|-----------|---------------------------|--------------------------|
| `backoff` | the head of `crates/lunarlight-backoff/tests/vectors.rs` | the directory: `wait/` or `share/` |
| `aws` | [`aws/README.md`](aws/README.md) | the key of `input`: `sign` or `endpoint` |
| `statement` | [`statement/README.md`](statement/README.md) | `input.op`: `detect` or `read` |
| `doctor` | the head of `crates/lunarlight-doctor/tests/vectors.rs` | one kind: a report |
| `short` | a row of two cells |

## Passing

| `not` | a | row |
";

fn directories(kinds: &[&str]) -> Told {
    Told::Directories(kinds.iter().map(|kind| (*kind).to_owned()).collect())
}

#[test]
fn the_rows_are_read_from_the_table_of_components_alone() {
    let read = rows(README_HEAD);
    let names: Vec<&str> = read.iter().map(|row| row.component.as_str()).collect();
    assert_eq!(names, ["backoff", "aws", "statement", "doctor"]);
    assert_eq!(read[0].told, Some(directories(&["wait/", "share/"])));
    assert_eq!(
        read[1].told,
        Some(Told::Keys(vec!["sign".to_owned(), "endpoint".to_owned()]))
    );
    assert_eq!(
        read[2].told,
        Some(Told::Field {
            name: "op".to_owned(),
            values: vec!["detect".to_owned(), "read".to_owned()],
        })
    );
    assert_eq!(read[3].told, Some(Told::One));
    assert_eq!(read[1].shapes, "[`aws/README.md`](aws/README.md)");
    assert_eq!(rows("no table here"), Vec::<Row>::new());
}

#[test]
fn a_kind_is_told_in_one_of_four_forms_or_none() {
    assert_eq!(
        Told::read("the directories: `a/b/`, or `c/`, which `d.md` cites"),
        Some(directories(&["a/b/", "c/"]))
    );
    assert_eq!(
        Told::read("the key beside `rules`: `text` or `value`"),
        Some(Told::Keys(vec!["text".to_owned(), "value".to_owned()]))
    );
    assert!(Told::read("the directories, such as `message/base/`").is_some());
    assert_eq!(
        Told::read("the directory: none"),
        None,
        "no directory listed"
    );
    assert_eq!(Told::read("the key of `input`"), None, "no key listed");
    assert_eq!(Told::read("`input.language`"), None, "no value listed");
    assert_eq!(Told::read("`input.language: `a`"), None, "an unclosed key");
    assert_eq!(Told::read("its first directory"), None);
}

#[test]
fn a_runner_names_the_parts_of_each_kind() {
    assert_eq!(
        directories(&["webfinger/request/", "id/"]).words(),
        ["id", "request", "webfinger"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );
    let field = Told::Field {
        name: "op".to_owned(),
        values: vec!["read".to_owned()],
    };
    assert_eq!(field.words().len(), 2);
    assert_eq!(Told::Keys(vec!["sign".to_owned()]).words().len(), 1);
    assert!(Told::One.words().is_empty());
}

#[test]
fn a_runner_s_words_are_its_code_and_not_its_docs() {
    let words = code_words(
        "//! `hidden/…` is described here.\n\
         #[derive(Debug)]\n\
         struct Input { id_token: String }\n\
         /// So is `unseen`.\n\
         fn kind(case: &str) { match case { \"message-id/x\" => Op::RetryAfter, _ => panic!() } }\n\
         fn listed() -> Vec<u8> { vec![doc, listing] }\n",
    )
    .expect("it is Rust");
    for word in ["idtoken", "messageid", "retryafter", "derive", "x"] {
        assert!(words.contains(word), "{word}");
    }
    // A macro's `!` before a group that starts with `doc` is no inner
    // attribute: what the group holds is code.
    assert!(words.contains("listing"));
    assert!(!words.contains("hidden"));
    assert!(!words.contains("unseen"));
    assert_eq!(code_words("fn a( {"), None);
    assert_eq!(folded("Message-Id_X"), "messageidx");
}

#[test]
fn the_places_of_a_row_s_shapes_are_its_head_and_its_links() {
    assert_eq!(
        places("the head of `crates/lunarlight-lines/tests/vectors.rs`"),
        ["crates/lunarlight-lines/tests/vectors.rs"]
    );
    assert_eq!(
        places("[`a/README.md`](a/README.md) and [b](b/x.md)"),
        ["vectors/a/README.md", "vectors/b/x.md"]
    );
    assert_eq!(places("[broken](link"), Vec::<String>::new());
    assert_eq!(places("somewhere"), Vec::<String>::new());
    assert_eq!(
        plain("[`a/README.md`](a/README.md), or [b](b/x.md)."),
        "`vectors/a/README.md`, or `vectors/b/x.md`."
    );
    assert_eq!(plain("[unclosed"), "[unclosed");
    assert_eq!(plain("[a](unclosed"), "[a](unclosed");
}

fn row(component: &str, told: Option<Told>) -> Row {
    Row {
        component: component.to_owned(),
        shapes: format!("[`{component}/README.md`]({component}/README.md)"),
        told,
    }
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("a schema is JSON")
}

#[test]
fn a_schema_is_written_from_its_row() {
    let written = parsed(&schema(&row(
        "backoff",
        Some(directories(&["wait/", "a.b/"])),
    )));
    assert_eq!(
        written["allOf"],
        json!([{ "$ref": "../vector.schema.json" }])
    );
    assert_eq!(
        written["properties"]["component"],
        json!({ "const": "backoff" })
    );
    assert_eq!(
        written["properties"]["case"]["pattern"],
        json!("^(?:wait/|a\\.b/)")
    );
    let description = written["description"].as_str().expect("described");
    assert!(description.contains("`vectors/backoff/README.md`"));
    assert!(description.contains("vector-schema backoff"));

    let keys = parsed(&schema(&row(
        "aws",
        Some(Told::Keys(vec!["sign".to_owned(), "endpoint".to_owned()])),
    )));
    assert_eq!(
        keys["properties"]["input"]["oneOf"],
        json!([{ "required": ["sign"] }, { "required": ["endpoint"] }])
    );

    let field = parsed(&schema(&row(
        "statement",
        Some(Told::Field {
            name: "op".to_owned(),
            values: vec!["read".to_owned()],
        }),
    )));
    assert_eq!(field["properties"]["input"]["required"], json!(["op"]));
    assert_eq!(
        field["properties"]["input"]["properties"]["op"],
        json!({ "enum": ["read"] })
    );

    for told in [Some(Told::One), None] {
        let one = parsed(&schema(&row("doctor", told)));
        assert_eq!(
            one["properties"].as_object().map(serde_json::Map::len),
            Some(1)
        );
    }
    assert!(schema(&row("doctor", None)).ends_with("}\n"));
}

fn case(path: &str, input: Value) -> (String, Option<Value>) {
    (path.to_owned(), Some(input))
}

#[test]
fn every_case_is_of_exactly_one_kind_and_every_kind_has_a_case() {
    let told = directories(&["wait/", "wait/long/", "share/", "jitter/"]);
    let cases = [
        case("wait/a", json!({})),
        case("wait/long/b", json!({})),
        case("other/c", json!({})),
    ];
    assert_eq!(
        held("backoff", &told, &cases),
        [
            "vectors/backoff/wait/long/b.json is of more than one kind the row of `backoff` in vectors/README.md names: `wait/`, `wait/long/`",
            "vectors/backoff/other/c.json is of no kind the row of `backoff` in vectors/README.md names",
            "vectors/README.md: the row of `backoff` names `wait/long/`, which no case of vectors/backoff is",
            "vectors/README.md: the row of `backoff` names `share/`, which no case of vectors/backoff is",
            "vectors/README.md: the row of `backoff` names `jitter/`, which no case of vectors/backoff is",
        ]
    );
}

#[test]
fn a_case_told_by_a_key_holds_exactly_one() {
    let told = Told::Keys(vec!["sign".to_owned(), "endpoint".to_owned()]);
    let cases = [
        case("a", json!({ "sign": {}, "now": 1 })),
        case("b", json!({ "sign": {}, "endpoint": {} })),
        case("c", json!({ "now": 1 })),
        case("d", json!("not an object")),
        ("e".to_owned(), None),
    ];
    let found = held("aws", &told, &cases);
    assert_eq!(found.len(), 5);
    assert!(found[0].starts_with("vectors/aws/b.json is of more than one kind"));
    assert!(found[1].starts_with("vectors/aws/c.json is of no kind"));
    assert!(found[2].starts_with("vectors/aws/d.json is of no kind"));
    assert!(found[3].starts_with("vectors/aws/e.json is of no kind"));
    assert!(found[4].ends_with("names `endpoint`, which no case of vectors/aws is"));
}

#[test]
fn a_case_told_by_a_field_holds_one_of_its_texts() {
    let told = Told::Field {
        name: "op".to_owned(),
        values: vec!["read".to_owned(), "check".to_owned()],
    };
    let cases = [
        case("a", json!({ "op": "read" })),
        case("b", json!({ "op": "write" })),
        case("c", json!({ "op": 1 })),
        case("d", json!({})),
    ];
    let found = held("statement", &told, &cases);
    assert_eq!(found.len(), 4);
    assert!(found[2].starts_with("vectors/statement/d.json is of no kind"));
    assert!(found[3].ends_with("names `check`, which no case of vectors/statement is"));
    assert_eq!(
        held("doctor", &Told::One, &[case("anything", json!(null))]),
        Vec::<String>::new()
    );
}

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-kinds-{name}"))
                .expect("the directory is made"),
        )
    }

    fn write(&self, path: &str, contents: &str) {
        self.0.write(path, contents).expect("the file is written");
    }

    fn vector(&self, component: &str, case: &str, input: &Value) {
        let vector = json!({ "component": component, "case": case, "input": input, "expect": { "ok": null } });
        self.write(
            &format!("vectors/{component}/{case}.json"),
            &vector.to_string(),
        );
    }

    fn check(&self) -> Result<Vec<String>, String> {
        check(&crate::table::TABLE, &self.0).map_err(|error| error.to_string())
    }
}

const RUNNER: &str = "\
//! `wait/…` and `share/…`.
fn answer(case: &str) { match case.split('/').next() { Some(\"wait\") => {}, Some(\"share\") => {}, _ => panic!() } }
";

/// A workspace whose table, vectors, runner and schema agree.
fn agreeing(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    scratch.write("vectors/README.md", README_HEAD);
    scratch.write("crates/lunarlight-backoff/tests/vectors.rs", RUNNER);
    scratch.vector("backoff", "wait/a", &json!({}));
    scratch.vector("backoff", "share/b", &json!({}));
    scratch.write("vectors/backoff/README.md", "Not a vector.\n");
    scratch.write("vectors/notes.md", "Not a component.\n");
    let rows = rows(README_HEAD);
    scratch.write("schemas/vectors/backoff.schema.json", &schema(&rows[0]));
    for (component, input) in [
        ("aws", json!({ "sign": {} })),
        ("aws", json!({ "endpoint": {} })),
        ("statement", json!({ "op": "detect" })),
        ("statement", json!({ "op": "read" })),
        ("doctor", json!({})),
    ] {
        let case = input
            .as_object()
            .and_then(|input| input.keys().next().cloned())
            .unwrap_or_else(|| "one".to_owned());
        let case = input["op"].as_str().map_or(case, str::to_owned);
        scratch.vector(component, &case, &input);
    }
    scratch.write("vectors/aws/README.md", "Shapes.\n");
    scratch.write("vectors/statement/README.md", "Shapes.\n");
    scratch.write("crates/lunarlight-doctor/tests/vectors.rs", "fn a() {}\n");
    scratch.write(
        "crates/lunarlight-aws/tests/vectors.rs",
        "struct Input { sign: Option<u8>, endpoint: Option<u8> }\n",
    );
    scratch.write(
        "crates/lunarlight-statement/tests/vectors.rs",
        "struct Input { op: Op }\nenum Op { Detect, Read }\n",
    );
    for row in &rows[1..] {
        scratch.write(
            &format!("schemas/vectors/{}.schema.json", row.component),
            &schema(row),
        );
    }
    scratch
}

#[test]
fn a_table_that_agrees_with_everything_breaks_nothing() {
    let scratch = agreeing("agreeing");
    // A directory without vectors asks for no row.
    scratch.write("vectors/webhook/README.md", "To come.\n");
    assert_eq!(scratch.check(), Ok(Vec::new()));
}

#[test]
fn a_component_without_a_row_and_a_row_without_vectors_are_named() {
    let scratch = agreeing("unlisted");
    scratch.vector("lines", "map/a", &json!({}));
    scratch.write(
        "vectors/README.md",
        &README_HEAD.replace(
            "| `doctor` |",
            "| `pace` | the head of `crates/lunarlight-pace/tests/vectors.rs` | one kind: x |\n| `doctor` |",
        ),
    );
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "vectors/README.md: vectors/lines holds vectors, and the table of components has no row for it".to_owned(),
            "vectors/README.md: the row of `pace` is of no directory of vectors/ that holds a vector".to_owned(),
        ])
    );
}

#[test]
fn a_row_in_no_form_or_with_shapes_nowhere_is_named() {
    let scratch = agreeing("formless");
    scratch.write(
        "vectors/README.md",
        &README_HEAD
            .replace("one kind: a report", "a report")
            .replace(
                "[`aws/README.md`](aws/README.md)",
                "[`aws/SHAPES.md`](aws/SHAPES.md)",
            )
            .replace(
                "[`statement/README.md`](statement/README.md)",
                "its own README",
            ),
    );
    let found = scratch.check().expect("everything is read");
    assert_eq!(
        found,
        [
            "vectors/README.md: the row of `aws` writes its shapes in vectors/aws/SHAPES.md, which does not exist",
            "vectors/README.md: the row of `doctor` tells a case's kind in no form the rule reads; write \"the directories: …\", \"the key of `input`: …\", \"`input.<key>`: …\" or \"one kind: …\"",
            "vectors/README.md: the row of `statement` writes its shapes in no place the rule reads; name `the head of` its runner or link its README",
            "schemas/vectors/aws.schema.json is not what the row of `aws` in vectors/README.md gives; write it with `cargo run -p lunarlight-arch -- vector-schema aws > schemas/vectors/aws.schema.json`",
            "schemas/vectors/statement.schema.json is not what the row of `statement` in vectors/README.md gives; write it with `cargo run -p lunarlight-arch -- vector-schema statement > schemas/vectors/statement.schema.json`",
        ]
    );
}

#[test]
fn a_kind_the_runner_s_code_does_not_name_is_named() {
    let scratch = agreeing("unnamed");
    scratch.write(
        "crates/lunarlight-backoff/tests/vectors.rs",
        &RUNNER.replace("Some(\"share\") => {}, ", ""),
    );
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "crates/lunarlight-backoff/tests/vectors.rs does not name `share` in its code, and the row of `backoff` in vectors/README.md tells a kind by it".to_owned(),
        ])
    );
    // A module of the runner that names it is part of the runner's code.
    scratch.write(
        "crates/lunarlight-backoff/tests/vectors/share.rs",
        "pub fn answer(case: &str) -> bool { case == \"share\" }\n",
    );
    assert_eq!(scratch.check(), Ok(Vec::new()));
    std::fs::remove_file(
        scratch
            .0
            .join("crates/lunarlight-backoff/tests/vectors/share.rs"),
    )
    .expect("removed");
    // A runner that is not Rust, or not there, holds the kinds to nothing,
    // and is named.
    scratch.write("crates/lunarlight-backoff/tests/vectors.rs", "fn a( {");
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "crates/lunarlight-backoff/tests/vectors.rs is not Rust this rule can read, so no runner's code tells apart the kinds the row of `backoff` in vectors/README.md names".to_owned(),
        ])
    );
    std::fs::remove_file(scratch.0.join("crates/lunarlight-backoff/tests/vectors.rs"))
        .expect("removed");
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "vectors/README.md: the row of `backoff` writes its shapes in crates/lunarlight-backoff/tests/vectors.rs, which does not exist".to_owned(),
            "crates/lunarlight-backoff/tests/vectors.rs does not exist, so no runner's code tells apart the kinds the row of `backoff` in vectors/README.md names".to_owned(),
        ])
    );
}

#[test]
fn a_schema_that_is_stale_missing_or_of_no_component_is_named() {
    let scratch = agreeing("schemas");
    scratch.write("schemas/vectors/backoff.schema.json", "{}\n");
    scratch.write("schemas/vectors/payments.schema.json", "{}\n");
    let found = scratch.check().expect("everything is read");
    assert_eq!(found.len(), 2);
    assert!(found[0].starts_with("schemas/vectors/backoff.schema.json is not what the row"));
    assert_eq!(
        found[1],
        "schemas/vectors/payments.schema.json is the schema of no component in the table of vectors/README.md"
    );
    let bare = Scratch::new("bare");
    bare.write("vectors/README.md", README_HEAD);
    bare.vector("doctor", "one", &json!({}));
    bare.write("crates/lunarlight-doctor/tests/vectors.rs", "fn a() {}\n");
    let found = bare.check().expect("everything is read");
    assert_eq!(
        found.len(),
        4,
        "three rows of no directory, and no schema: {found:?}"
    );
}

#[test]
fn what_cannot_be_read_is_an_error() {
    let scratch = Scratch::new("unread");
    assert!(scratch.check().is_err(), "there is no vectors directory");
    scratch.write("vectors/README.md", README_HEAD);
    std::fs::create_dir_all(scratch.0.join("vectors/doctor")).expect("made");
    std::fs::write(scratch.0.join("vectors/doctor/a.json"), [0xff_u8]).expect("written");
    assert!(scratch.check().is_err(), "a vector that is not text");
}
