//! The shared vectors of `vectors/facts/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` is a source and the language it is in:
//!
//! ```text
//! { "language": "php", "source": "<?php …" }
//! ```
//!
//! `expect` is `{ "ok": <facts> }`, with the lists of `Facts` under their own
//! names. A list, a field or a flag that says nothing (empty, absent, false)
//! is left out, so a vector holds what is there and nothing else. Every kind
//! is in `snake_case`.
//!
//! - A location, `at`, is `[start, end, line, column]`: two bytes from 0 and
//!   two counts from 1. The column counts characters.
//! - A value is an object with its `at` and one more key, which says its
//!   kind: `"text"`, `"array"`, `"boolean"`, `"joined"` and `"choice"` with
//!   the values in them, `"parameter"` with its `declaration` and `index`,
//!   or `"is"` for a kind that holds nothing.
//! - A text is `{ "quote": …, "pieces": [ … ] }`, and a piece is a string, a
//!   list of bytes, or the location of an expression as `{ "at": … }`.
//! - A step of the path of a binding is `{ "property": … }`, `{ "index": … }`
//!   or `{ "back": … }`, or the name of a step that holds nothing.
//! - A comment is its `kind`, its `text` between its marks, its `at` with
//!   its marks, and the declaration it is `within`.
//! - An error is its `kind`, its `at`, and as `parser` the word its parser
//!   has for it, where it has one. Its sentence may be reworded.
//!
//! An input with a `tool` asks for the directives of that tool in the
//! comments, and `expect` is `{ "ok": { "directives": [ … ] } }` alone. A
//! directive is the index of its `comment`, its `form` (`ignore`,
//! `ignore_next_line`, `ignore_file`, `disable` or `enable`), what it
//! `covers`, and the fact it is `on`, as `{ "<list>": <index> }` with the
//! list named as `Facts` names it. What it covers is `{ "lines": [first,
//! last], "rules" }`, `{ "unclosed": first, "rules" }`, `"file"`,
//! `{ "ends": [[region, rule], …] }`, `{ "narrows": [region, …] }`, or
//! `{ "nothing": "past_the_end" }` or `{ "nothing": "unmatched" }`, with
//! `rules` the `[rule, last line]` of each rule whose own span is told, as
//! `vectors/directive/` writes them.

use lunarlight_directive::{Form, Nothing};
use lunarlight_facts::{
    Argument, Covers, Element, Exit, Fact, Facts, Kind, Location, Piece, Position, Step, Text,
    Value, blade, php, rust, script,
};
use lunarlight_testkit::vectors::Vector;
use script::Dialect;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

/// The source a vector reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    language: Language,
    source: String,
    tool: Option<String>,
}

/// The language of a source.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Language {
    Blade,
    JavaScript,
    Php,
    Rust,
    Tsx,
    TypeScript,
    Vue,
}

/// The facts of a source, as a vector holds them.
fn answer(input: &Input) -> Json {
    let source = &input.source;
    let facts = match input.language {
        Language::Blade => blade::read(source),
        Language::JavaScript => script::read(source, Dialect::JavaScript),
        Language::Php => php::read(source),
        Language::Rust => rust::read(source),
        Language::Tsx => script::read(source, Dialect::Tsx),
        Language::TypeScript => script::read(source, Dialect::TypeScript),
        Language::Vue => script::read(source, Dialect::Vue),
    };
    match &input.tool {
        Some(tool) => json!({ "ok": { "directives": directives(&facts, source, tool) } }),
        None => json!({ "ok": written(&facts) }),
    }
}

/// The directives for `tool` in the comments of `source`, read as `facts`.
fn directives(facts: &Facts, source: &str, tool: &str) -> Json {
    let directed = facts.directives(source, tool);
    each(&directed, |found| {
        let form = match found.directive.form {
            Form::Ignore => "ignore",
            Form::IgnoreNextLine => "ignore_next_line",
            Form::IgnoreFile => "ignore_file",
            Form::Disable => "disable",
            Form::Enable => "enable",
            _ => "a form the vectors do not name",
        };
        let covers = match &found.covers {
            Covers::Lines { first, last, rules } => {
                object([("lines", json!([first, last])), ("rules", json!(rules))])
            }
            Covers::Unclosed { first, rules } => {
                object([("unclosed", json!(first)), ("rules", json!(rules))])
            }
            Covers::File => json!("file"),
            Covers::Ends(ended) => json!({ "ends": ended }),
            Covers::Narrows(regions) => json!({ "narrows": regions }),
            Covers::Nothing(Nothing::PastTheEnd) => json!({ "nothing": "past_the_end" }),
            Covers::Nothing(Nothing::Unmatched) => json!({ "nothing": "unmatched" }),
            _ => json!("a reach the vectors do not name"),
        };
        let on = found.on.map_or(Json::Null, |fact| match fact {
            Fact::Declaration(index) => json!({ "declarations": index }),
            Fact::Call(index) => json!({ "calls": index }),
            Fact::Attribute(index) => json!({ "attributes": index }),
            Fact::Literal(index) => json!({ "strings": index }),
            Fact::Exit(index) => json!({ "exits": index }),
            Fact::Binding(index) => json!({ "bindings": index }),
            Fact::Import(index) => json!({ "imports": index }),
            _ => json!("a list the vectors do not name"),
        });
        object([
            ("comment", json!(found.comment)),
            ("form", json!(form)),
            ("covers", covers),
            ("on", on),
        ])
    })
}

/// An object of `fields`, without those that say nothing.
fn object<const COUNT: usize>(fields: [(&str, Json); COUNT]) -> Json {
    let silent = |value: &Json| {
        value.is_null() || value == &json!([]) || value == &json!({}) || value == &json!(false)
    };
    let said = fields.into_iter().filter(|(_, value)| !silent(value));
    let said: Map<_, _> = said.map(|(key, value)| (key.to_owned(), value)).collect();
    Json::Object(said)
}

/// The name of a kind, as a vector spells it.
fn kind(kind: impl std::fmt::Debug) -> Json {
    let mut spelled = String::new();
    for character in format!("{kind:?}").chars() {
        if character.is_uppercase() && !spelled.is_empty() {
            spelled.push('_');
        }
        spelled.push(character.to_ascii_lowercase());
    }
    Json::from(spelled)
}

/// Every one of `items`, written by `write`.
fn each<Item>(items: &[Item], write: impl Fn(&Item) -> Json) -> Json {
    items.iter().map(write).collect()
}

fn at(at: &Location) -> Json {
    json!([at.start, at.end, at.position.line, at.position.column])
}

fn text(text: &Text) -> Json {
    let pieces = each(&text.pieces, |piece| match piece {
        Piece::Text(text) => Json::from(text.as_str()),
        Piece::Bytes(bytes) => Json::from(bytes.as_slice()),
        piece => inserted(piece),
    });
    json!({ "quote": kind(text.quote), "pieces": pieces })
}

fn inserted(piece: &Piece) -> Json {
    let Piece::Expression(location) = piece else {
        return Json::Null;
    };
    json!({ "at": at(location) })
}

fn value(value: &Value) -> Json {
    let (key, held) = match &value.kind {
        Kind::Text(held) => ("text", text(held)),
        Kind::Array(elements) => ("array", each(elements, element)),
        Kind::Boolean(held) => ("boolean", Json::from(*held)),
        Kind::Joined(values) => ("joined", each(values, self::value)),
        Kind::Choice(values) => ("choice", each(values, self::value)),
        Kind::Parameter { declaration, index } => (
            "parameter",
            json!({ "declaration": declaration, "index": index }),
        ),
        other => ("is", Json::from(other.name())),
    };
    json!({ "at": at(&value.at), key: held })
}

fn element(element: &Element) -> Json {
    object([
        ("at", at(&element.at)),
        ("key", element.key.as_ref().map(value).into()),
        ("value", value(&element.value)),
        ("spread", element.spread.into()),
    ])
}

fn argument(argument: &Argument) -> Json {
    object([
        ("name", argument.name.clone().into()),
        ("value", value(&argument.value)),
        ("spread", argument.spread.into()),
    ])
}

fn position(position: Position) -> Json {
    match position {
        Position::Argument { call, index } => json!({ "call": call, "index": index }),
        Position::Attribute { attribute, index } => {
            json!({ "attribute": attribute, "index": index })
        }
        other => kind(other),
    }
}

fn step(step: &Step) -> Json {
    match step {
        Step::Property(name) => json!({ "property": name }),
        Step::Index(index) => json!({ "index": index }),
        Step::Back(back) => json!({ "back": back }),
        other => kind(other),
    }
}

fn exit(exit: &Exit) -> Json {
    object([
        ("kind", Json::from(exit.kind.name())),
        ("value", exit.value.as_ref().map(value).into()),
        ("at", at(&exit.at)),
        ("within", exit.within.into()),
    ])
}

fn written(facts: &Facts) -> Json {
    let declarations = each(&facts.declarations, |declared| {
        let parents = each(
            &declared.parents,
            |parent| json!({ "kind": Json::from(parent.kind.name()), "name": parent.name, "at": at(&parent.at) }),
        );
        let parameters = each(&declared.parameters, |parameter| {
            object([
                ("name", parameter.name.clone().into()),
                ("default", parameter.default.as_ref().map(value).into()),
                ("reference", parameter.reference.into()),
                ("variadic", parameter.variadic.into()),
                ("at", at(&parameter.at)),
            ])
        });
        object([
            ("kind", Json::from(declared.kind.name())),
            ("name", declared.name.clone().into()),
            ("parents", parents),
            ("parameters", parameters),
            ("at", at(&declared.at)),
            ("within", declared.within.into()),
        ])
    });
    let calls = each(&facts.calls, |call| {
        object([
            ("kind", Json::from(call.kind.name())),
            ("name", call.name.clone().into()),
            ("on", call.on.as_ref().map(at).into()),
            ("arguments", each(&call.arguments, argument)),
            ("at", at(&call.at)),
            ("within", call.within.into()),
        ])
    });
    let attributes = each(&facts.attributes, |attribute| {
        object([
            ("name", attribute.name.clone().into()),
            ("arguments", each(&attribute.arguments, argument)),
            ("at", at(&attribute.at)),
            ("within", attribute.within.into()),
        ])
    });
    let strings = each(&facts.strings, |literal| {
        object([
            ("text", text(&literal.text)),
            ("position", position(literal.position)),
            ("partial", literal.partial.into()),
            ("at", at(&literal.at)),
            ("within", literal.within.into()),
        ])
    });
    let imports = each(&facts.imports, |import| {
        object([
            ("path", import.path.clone().into()),
            ("from", import.from.clone().into()),
            ("alias", import.alias.clone().into()),
            ("kind", Json::from(import.kind.name())),
            ("at", at(&import.at)),
        ])
    });
    let bindings = each(&facts.bindings, |bound| {
        object([
            ("name", bound.name.clone().into()),
            ("path", each(&bound.path, step)),
            ("value", bound.value.as_ref().map(value).into()),
            ("default", bound.default.as_ref().map(value).into()),
            ("at", at(&bound.at)),
            ("within", bound.within.into()),
        ])
    });
    let comments = each(&facts.comments, |comment| {
        object([
            ("kind", Json::from(comment.kind.name())),
            ("text", comment.text.clone().into()),
            ("at", at(&comment.at)),
            ("within", comment.within.into()),
        ])
    });
    let errors = each(&facts.errors, |error| {
        object([
            ("kind", Json::from(error.kind())),
            ("parser", error.parser_code().into()),
            ("at", at(error.at())),
        ])
    });
    object([
        ("declarations", declarations),
        ("calls", calls),
        ("attributes", attributes),
        ("strings", strings),
        ("exits", each(&facts.exits, exit)),
        ("bindings", bindings),
        ("imports", imports),
        ("comments", comments),
        ("errors", errors),
    ])
}

/// The stack the vectors are read on, as `tests/stack.rs` has it for an
/// unoptimised build. Some vectors nest past what a reader takes, and the
/// frames of such a build are several times as large as those the readers'
/// bounds are measured with, so a test's own two megabytes do not hold them.
const STACK: usize = 16 * 1024 * 1024;

#[test]
fn every_vector_is_answered_as_it_expects() {
    let answering = std::thread::Builder::new().stack_size(STACK).spawn(|| {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/facts"),
            "facts",
            |vector: Vector<Input>| {
                let answer = answer(&vector.input);
                (vector.expect, answer)
            },
        )
    });
    let answered = answering.unwrap().join().unwrap().unwrap();
    assert!(answered > 20, "{answered}");
}
