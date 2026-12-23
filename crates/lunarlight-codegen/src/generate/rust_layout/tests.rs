use serde_json::Value;

use super::*;

/// What rustfmt writes for each case: a line at each side of every width
/// it breaks one at, written by rustfmt itself.
const CASES: &str = include_str!("../../../tests/fixtures/layout.json");

/// The cases of `call`.
fn cases(call: &str) -> Vec<Value> {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let found: Vec<Value> = fixture["rust"]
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

/// The texts `case` holds under `key`.
fn texts(case: &Value, key: &str) -> Vec<String> {
    let texts = case[key]
        .as_array()
        .unwrap_or_else(|| panic!("no {key} in {case}"));
    texts
        .iter()
        .map(|text| text.as_str().unwrap().to_owned())
        .collect()
}

/// The layout `case` is written by.
fn layout(case: &Value) -> Layout {
    Layout::at(usize::try_from(case["levels"].as_u64().unwrap()).unwrap())
}

/// The head a case names, as the generator's own.
fn head(name: &str) -> &'static str {
    match name {
        "::std::option::Option" => "::std::option::Option",
        "::std::boxed::Box" => "::std::boxed::Box",
        "::std::vec::Vec" => "::std::vec::Vec",
        "::std::collections::BTreeMap" => "::std::collections::BTreeMap",
        other => panic!("no head {other}"),
    }
}

/// The type a case writes as `value`.
fn ty(value: &Value) -> Type {
    let parts = |parts: &Value| parts.as_array().unwrap().iter().map(ty).collect();
    match value {
        Value::String(name) => Type::Name(name.clone()),
        Value::Object(of) if of.contains_key("tuple") => Type::Tuple(parts(&value["tuple"])),
        other => Type::Generic(head(text(other, "generic")), parts(&other["parts"])),
    }
}

/// Fails with every case of `call` that `written` does not write as its
/// lines.
fn check(call: &str, written: impl Fn(&Value) -> Vec<String>) {
    let wrong: Vec<String> = cases(call)
        .iter()
        .filter(|case| written(case) != texts(case, "lines"))
        .map(|case| format!("{}: {:#?}", text(case, "case"), written(case)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_field_and_an_alias_are_laid_out_as_rustfmt_writes_them() {
    check("assigned", |case| {
        layout(case).assigned(text(case, "lead"), &ty(&case["type"]), text(case, "suffix"))
    });
}

#[test]
fn a_variant_is_laid_out_as_rustfmt_writes_it() {
    check("variant", |case| {
        layout(case).variant(text(case, "name"), &ty(&case["type"]))
    });
}

#[test]
fn a_struct_of_one_field_is_laid_out_as_rustfmt_writes_it() {
    check("wrapped", |case| {
        layout(case).wrapped(text(case, "name"), &ty(&case["type"]))
    });
}

#[test]
fn an_attribute_is_laid_out_as_rustfmt_writes_it() {
    check("attribute", |case| {
        let kind = match text(case, "kind") {
            "item" => Attributed::Item,
            "field" => Attributed::Field,
            other => panic!("no kind {other}"),
        };
        layout(case).attribute(text(case, "said"), kind)
    });
}

#[test]
fn a_derive_is_laid_out_as_rustfmt_writes_it() {
    check("derive", |case| {
        let traits = texts(case, "traits");
        let traits: Vec<&str> = traits.iter().map(String::as_str).collect();
        derive(&traits)
    });
}

#[test]
fn the_modules_of_a_use_are_in_the_order_rustfmt_puts_them() {
    for case in cases("version") {
        let sorted = texts(&case, "sorted");
        for (at, one) in sorted.iter().enumerate() {
            for (against, other) in sorted.iter().enumerate() {
                assert_eq!(version(one, other), at.cmp(&against), "{one} and {other}");
            }
        }
    }
}

#[test]
fn a_type_is_written_on_one_line_with_its_brackets() {
    let name = |name: &str| Type::Name(name.to_owned());
    assert_eq!(name("bool").flat(), "bool");
    assert_eq!(
        Type::option(name("bool")).flat(),
        "::std::option::Option<bool>"
    );
    let map = Type::Generic("Map", vec![name("a"), name("b")]);
    assert_eq!(map.flat(), "Map<a, b>");
    assert_eq!(Type::Tuple(vec![name("a")]).flat(), "(a,)");
    assert_eq!(Type::Tuple(vec![name("a"), name("b")]).flat(), "(a, b)");
}

#[test]
fn a_tuple_is_one_line_up_to_the_width_rustfmt_gives_one() {
    // The elements of the first are 60 columns wide, and those of the
    // second 61: neither line is near the width of a line.
    let tuple = |last: usize| {
        Type::Tuple(vec![
            Type::Name("a".repeat(57)),
            Type::Name("b".repeat(last)),
        ])
    };
    let at = Layout::at(0).assigned("pub type T =", &tuple(1), ";");
    assert_eq!(at.len(), 1, "{at:#?}");
    let over = Layout::at(0).assigned("pub type T =", &tuple(2), ";");
    assert_eq!(over.len(), 4, "{over:#?}");
    // A tuple of one element is never too wide to be one.
    let one = Type::Tuple(vec![Type::Name("a".repeat(61))]);
    assert_eq!(Layout::at(0).assigned("pub type T =", &one, ";").len(), 1);
}

#[test]
fn a_sole_tuple_opens_and_closes_with_what_holds_it() {
    let wide = || Type::Tuple(vec![Type::Name("a".repeat(40)), Type::Name("b".repeat(40))]);
    let list = Type::Generic("Vec", vec![wide()]);
    let lines = Layout::at(0).assigned("pub type T =", &list, ";");
    assert_eq!(
        lines.first().map(String::as_str),
        Some("pub type T = Vec<(")
    );
    assert_eq!(lines.last().map(String::as_str), Some(")>;"));
    let nested = Type::Generic("Vec", vec![Type::Tuple(vec![wide()])]);
    let lines = Layout::at(0).assigned("pub type T =", &nested, ";");
    assert_eq!(
        lines.first().map(String::as_str),
        Some("pub type T = Vec<((")
    );
    assert_eq!(lines.last().map(String::as_str), Some("),)>;"));
}

#[test]
fn a_width_is_counted_in_characters() {
    assert_eq!(width("é𝒜a"), 3);
    assert_eq!(spaces(3), "   ");
}
