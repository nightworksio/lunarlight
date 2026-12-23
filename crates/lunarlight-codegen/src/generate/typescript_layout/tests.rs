use serde_json::Value;

use super::*;
use crate::{Generator, Language};

/// What Prettier writes for each case: a line at each side of every width
/// it breaks one at, written by Prettier itself.
const CASES: &str = include_str!("../../../tests/fixtures/layout.json");

/// The cases of `call`.
fn cases(call: &str) -> Vec<Value> {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let found: Vec<Value> = fixture["typescript"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["call"] == call)
        .cloned()
        .collect();
    assert!(!found.is_empty(), "no case of {call}");
    found
}

/// The text `case` holds under `key`.
fn text<'a>(case: &'a Value, key: &str) -> &'a str {
    case[key]
        .as_str()
        .unwrap_or_else(|| panic!("no {key} in {case}"))
}

/// The lines `case` is written as.
fn lines_of(case: &Value) -> Vec<String> {
    let lines = case["lines"].as_array().unwrap();
    lines
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .collect()
}

/// The type a case writes as `value`.
fn ty(value: &Value) -> Type {
    let each = |types: &Value| types.as_array().unwrap().iter().map(ty).collect();
    match value {
        Value::String(text) => Type::Atom(text.clone()),
        Value::Object(of) if of.contains_key("union") => Type::Union(each(&value["union"])),
        Value::Object(of) if of.contains_key("tuple") => Type::Tuple(each(&value["tuple"])),
        Value::Object(of) if of.contains_key("map") => Type::Map(Box::new(ty(&value["map"]))),
        other => Type::List(Box::new(ty(&other["list"]))),
    }
}

/// Fails with every case of `call` that `written` does not write as its
/// lines.
fn check(call: &str, written: impl Fn(&Value) -> Vec<String>) {
    let wrong: Vec<String> = cases(call)
        .iter()
        .filter(|case| written(case) != lines_of(case))
        .map(|case| format!("{}: {:#?}", text(case, "case"), written(case)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_alias_and_a_member_are_laid_out_as_prettier_writes_them() {
    check("statement", |case| {
        let stated = match text(case, "stated") {
            "alias" => Stated::Alias,
            "member" => Stated::Member,
            "index" => Stated::Index,
            "computed" => Stated::Computed,
            other => panic!("no {other}"),
        };
        let levels = usize::try_from(case["levels"].as_u64().unwrap()).unwrap();
        statement(text(case, "lead"), &ty(&case["type"]), levels, stated)
    });
}

#[test]
fn every_kind_of_line_has_a_case_that_is_left_to_prettier_and_one_that_is_not() {
    for stated in ["alias", "member", "index", "computed"] {
        let of: Vec<Value> = cases("statement")
            .into_iter()
            .filter(|case| case["stated"] == stated)
            .collect();
        let left = of.iter().filter(|case| case["lines"][0] == IGNORE).count();
        assert!(left > 0 && left < of.len(), "{stated}: {left}");
    }
}

#[test]
fn a_union_of_what_no_line_is_held_for_is_left_to_prettier() {
    let lead = "export type Name =";
    let string = Type::atom("string");
    let deep = Type::List(Box::new(Type::List(Box::new(string.clone()))));
    let name = |columns: usize| Type::Atom("N".repeat(columns));
    // Each is too wide for the line of `lead` and fits the line below it, so
    // the member nested deeper is all that leaves it to Prettier.
    for ty in [
        Type::Union(vec![deep.clone(), name(56)]),
        Type::Union(vec![Type::Map(Box::new(deep.clone())), name(36)]),
        Type::Union(vec![Type::Tuple(vec![string.clone(), deep]), name(46)]),
        // An array of a union is broken where each member is written whole.
        Type::List(Box::new(Type::Union(vec![
            name(56),
            Type::List(Box::new(string.clone())),
        ]))),
    ] {
        let flat = ty.flat();
        assert!((62..=77).contains(&width(&flat)), "{flat}");
        assert_eq!(
            statement(lead, &ty, 0, Stated::Alias),
            [IGNORE.to_owned(), format!("{lead} {flat};")]
        );
    }
    // An object and `null` are kept together where no other type is with them.
    let three = Type::Union(vec![
        Type::Map(Box::new(string)),
        Type::atom("null"),
        name(34),
    ]);
    assert_eq!(
        statement(lead, &three, 0, Stated::Alias),
        [lead.to_owned(), format!("  {};", three.flat())]
    );
}

#[test]
fn a_tuple_is_broken_an_element_to_a_line_where_prettier_breaks_within_none() {
    let lead = "export type Name =";
    let wide = "N".repeat(90);
    let (name, other) = (Type::atom(&wide), Type::atom("Other"));
    let (null, string) = (Type::atom("null"), Type::atom("string"));
    let of = |first: Type| Type::Tuple(vec![first, string.clone(), name.clone()]);
    // A type written whole and `null` are kept on a line, however wide.
    assert_eq!(
        statement(
            lead,
            &of(Type::Union(vec![name.clone(), null.clone()])),
            0,
            Stated::Alias
        ),
        [
            "export type Name = [".to_owned(),
            format!("  {wide} | null,"),
            "  string,".to_owned(),
            format!("  {wide},"),
            "];".to_owned(),
        ]
    );
    // Any other union is one Prettier breaks within, by rules this does not
    // hold: two types, two types and `null`, an array or `null`, and no type
    // at all.
    for first in [
        Type::Union(vec![null.clone(), null.clone()]),
        Type::Union(vec![name.clone(), other.clone()]),
        Type::Union(vec![name.clone(), other, null.clone()]),
        Type::Union(vec![Type::List(Box::new(name.clone())), null]),
    ] {
        let tuple = of(first);
        assert_eq!(
            statement(lead, &tuple, 0, Stated::Alias),
            [IGNORE.to_owned(), format!("{lead} {};", tuple.flat())]
        );
    }
}

#[test]
fn a_union_that_fits_a_line_is_laid_out_as_prettier_writes_it() {
    check("either", |case| {
        either(text(case, "lead"), text(case, "held"))
    });
}

#[test]
fn a_number_is_written_as_prettier_writes_one() {
    for (written, said) in [
        ("0", "0"),
        ("5", "5"),
        ("-5", "-5"),
        ("100", "100"),
        // The zeros after a fraction go, but the one a fraction of nothing keeps.
        ("2.50", "2.5"),
        ("-1.50", "-1.5"),
        ("10.010", "10.01"),
        ("1.0", "1.0"),
        ("1.00", "1.0"),
        ("-0.0", "-0.0"),
        // An exponent is in lower case, with no `+` and no zeros before it.
        ("1E10", "1e10"),
        ("1e+10", "1e10"),
        ("1e05", "1e5"),
        ("1e-05", "1e-5"),
        ("1.5E-007", "1.5e-7"),
        ("12.3400e+03", "12.34e3"),
        ("1.0e5", "1.0e5"),
        ("120e1", "120e1"),
        ("1e100", "1e100"),
        // An exponent of nothing is not written.
        ("1e0", "1"),
        ("1e-0", "1"),
        ("1E+00", "1"),
        ("3.5e00", "3.5"),
        ("1.20e0", "1.2"),
    ] {
        assert_eq!(number(written), said, "{written}");
    }
}

#[test]
fn a_number_constant_is_one_prettier_leaves() {
    let schema = r#"{"type": "object", "required": ["size"],
        "properties": {"size": {"enum": [2.50, 1E10, -1.50, 1.0, 1e-05, 3e00, "x"]}}}"#;
    let text = written(schema, "root.ts");
    assert!(
        text.contains("  size: 2.5 | 1e10 | -1.5 | 1.0 | 1e-5 | 3 | \"x\";\n"),
        "{text}"
    );
}

#[test]
fn a_type_is_written_on_one_line() {
    let atom = Type::atom;
    assert_eq!(atom("string").flat(), "string");
    assert_eq!(Type::Union(vec![atom("a"), atom("b")]).flat(), "a | b");
    assert_eq!(
        Type::Map(Box::new(atom("a"))).flat(),
        "{ [key: string]: a }"
    );
    assert_eq!(Type::List(Box::new(atom("a"))).flat(), "a[]");
    assert_eq!(Type::Tuple(vec![atom("a"), atom("b")]).flat(), "[a, b]");
    assert_eq!(Type::Tuple(vec![atom("a")]).flat(), "[a]");
}

#[test]
fn an_array_brackets_a_union_and_nothing_else() {
    let atom = Type::atom;
    let union = Type::union(vec![atom("a"), atom("b")]);
    assert_eq!(Type::List(Box::new(union.clone())).flat(), "(a | b)[]");
    // Prettier takes the brackets off each of these, a `|` in it or not.
    let map = Type::Map(Box::new(union.clone()));
    assert_eq!(
        Type::List(Box::new(map)).flat(),
        "{ [key: string]: a | b }[]"
    );
    let word = atom("\"a | b\"");
    assert_eq!(Type::List(Box::new(word)).flat(), "\"a | b\"[]");
    let tuple = Type::Tuple(vec![union]);
    assert_eq!(Type::List(Box::new(tuple)).flat(), "[a | b][]");
}

#[test]
fn a_union_of_unions_is_one_union_and_a_union_of_one_is_that_one() {
    let atom = Type::atom;
    let inner = Type::union(vec![atom("a"), atom("b")]);
    let outer = Type::union(vec![inner, atom("null")]);
    assert_eq!(outer, Type::Union(vec![atom("a"), atom("b"), atom("null")]));
    assert_eq!(Type::union(vec![atom("a")]), atom("a"));
    let alone = Type::union(vec![Type::union(vec![atom("a"), atom("b")])]);
    assert_eq!(alone, Type::Union(vec![atom("a"), atom("b")]));
}

#[test]
fn a_width_is_counted_in_characters_and_a_level_is_two_columns() {
    assert_eq!(width("é𝒜a"), 3);
    assert_eq!(deeper("a"), "  a");
    assert_eq!(ignored("a;".to_owned()), [IGNORE, "a;"]);
    assert_eq!(IGNORE, "// prettier-ignore");
}

/// The text of `path` among the files TypeScript writes for the schema
/// `text`.
fn written(text: &str, path: &str) -> String {
    let model = lunarlight_schema::Schema::read(text)
        .unwrap()
        .model()
        .unwrap();
    let files = Generator::new(Language::TypeScript)
        .numbered()
        .files(&model)
        .unwrap();
    let file = files.iter().find(|file| file.path() == path);
    file.unwrap_or_else(|| panic!("no {path}"))
        .text()
        .to_owned()
}

/// A schema of an object named `Holder` of the one property `name`, of
/// `schema`.
fn holder(name: &str, schema: &str) -> String {
    format!(
        r#"{{"$defs": {{"Holder": {{"type": "object", "properties": {{"{name}": {schema}}}}}}}}}"#
    )
}

/// A schema of arrays of arrays of a string or null, which Prettier lays
/// out by a rule the layout does not hold.
const DEEP: &str =
    r#"{"type": "array", "items": {"type": "array", "items": {"type": ["string", "null"]}}}"#;

#[test]
fn a_name_beyond_ascii_is_one_prettier_is_told_to_leave() {
    let text = written(&holder("é", r#"{"type": "string"}"#), "holder.ts");
    assert!(
        text.contains("{\n  // prettier-ignore\n  \"é\"?: string;\n}"),
        "{text}"
    );
    // A name of ASCII is one Prettier leaves as it is written.
    let text = written(&holder("e-f", r#"{"type": "string"}"#), "holder.ts");
    assert!(text.contains("{\n  \"e-f\"?: string;\n}"), "{text}");
}

#[test]
fn a_line_prettier_is_told_to_leave_is_told_so_once() {
    let wide = "é".repeat(70);
    let text = written(&holder(&wide, DEEP), "holder.ts");
    let member = format!("{{\n  // prettier-ignore\n  \"{wide}\"?: (string | null)[][];\n}}");
    assert!(text.contains(&member), "{text}");
    let wide = "a".repeat(70);
    let text = written(&holder(&wide, DEEP), "holder.ts");
    let member = format!("{{\n  // prettier-ignore\n  {wide}?: (string | null)[][];\n}}");
    assert!(text.contains(&member), "{text}");
}

#[test]
fn a_name_in_brackets_too_wide_for_a_line_is_left_to_prettier() {
    let long = "ReadingOfTheGaugeAtTheWeirOnTheRiverBelowTheMillAndAboveTheFord";
    let schema = |name: &str| {
        format!(
            r##"{{"$defs": {{"{long}": {{"type": "string"}}, "Holder": {{"type": "object", "properties": {{"{name}": {{"$ref": "#/$defs/{long}"}}}}}}}}}}"##
        )
    };
    let text = written(&schema("prototype"), "holder.ts");
    let member = format!("{{\n  // prettier-ignore\n  [\"prototype\"]?: {long};\n}}");
    assert!(text.contains(&member), "{text}");
    // A name written bare stays on its line, which Prettier leaves there.
    let text = written(&schema("a_plain_name_of_a_member"), "holder.ts");
    let member = format!("{{\n  a_plain_name_of_a_member?: {long};\n}}");
    assert!(text.contains(&member), "{text}");
}
