use serde_json::Value;

use super::*;

/// What rustfmt writes for each case: a line at each side of every width
/// it breaks one at, written by rustfmt itself. `just codegen-layout`
/// makes the file again and compares.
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
fn the_order_of_two_modules_is_decided_part_by_part() {
    for (one, other, order) in [
        ("", "", Ordering::Equal),
        ("pet", "pet", Ordering::Equal),
        ("", "a", Ordering::Less),
        ("a", "ab", Ordering::Less),
        ("a1", "ab", Ordering::Less),
        // A number is read as a number.
        ("a2", "a10", Ordering::Less),
        ("a9", "a10", Ordering::Less),
        ("a1", "a10", Ordering::Less),
        // Of one number, more zeros are first, and the first run decides.
        ("a01", "a1", Ordering::Less),
        ("a001", "a1", Ordering::Less),
        ("a00", "a0", Ordering::Less),
        ("a01b1", "a1b01", Ordering::Less),
        // `_` is before a digit and a capital, which its byte is after.
        ("a_", "a1", Ordering::Less),
        ("a_", "aB", Ordering::Less),
        ("a_", "a_", Ordering::Equal),
    ] {
        assert_eq!(version(one, other), order, "{one} and {other}");
        assert_eq!(version(other, one), order.reverse(), "{other} and {one}");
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

/// Every file Rust writes for the schema `text`, one after another.
fn written(text: &str) -> String {
    let model = lunarlight_schema::Schema::read(text)
        .unwrap()
        .model()
        .unwrap();
    let files = crate::Generator::new(crate::Language::Rust)
        .numbered()
        .files(&model)
        .unwrap();
    let texts: Vec<&str> = files.iter().map(crate::File::text).collect();
    texts.join("\n")
}

/// A schema of an object named `Holder` of the one property `name`, a
/// string.
fn holder(name: &str) -> String {
    format!(
        r#"{{"$defs": {{"Holder": {{"type": "object", "properties": {{"{name}": {{"type": "string"}}}}}}}}}}"#
    )
}

/// A schema of a union named `Shape`, told apart by `tag`, one of whose
/// two is `value`.
fn shape(tag: &str, value: &str) -> String {
    let of = |value: &str| {
        format!(
            r#"{{"type": "object", "properties": {{"{tag}": {{"const": "{value}"}}}}, "required": ["{tag}"]}}"#
        )
    };
    format!(
        r#"{{"$defs": {{"Shape": {{"oneOf": [{}, {}]}}}}}}"#,
        of(value),
        of("square")
    )
}

/// The attribute that says `said`, on one line `indent` deep.
fn one_line(indent: &str, said: &str) -> String {
    format!("{indent}#[serde({said})]\n")
}

/// The attribute that says `said`, over lines `indent` deep.
fn over_lines(indent: &str, said: &str) -> String {
    format!("{indent}#[serde(\n{indent}    {said}\n{indent})]\n")
}

#[test]
fn a_field_s_name_in_the_json_is_on_one_line_up_to_a_column_short_of_the_width() {
    // The attribute is 99 columns wide with its indentation, then 100.
    let at = format!("a-{}", "b".repeat(72));
    let said = format!("rename = \"{at}\"");
    assert!(written(&holder(&at)).contains(&one_line("    ", &said)));
    let over = format!("a-{}", "b".repeat(73));
    let said = format!("rename = \"{over}\"");
    assert!(written(&holder(&over)).contains(&over_lines("    ", &said)));
}

#[test]
fn a_word_s_and_a_variant_s_name_in_the_json_are_on_one_line_up_to_the_width() {
    // Each attribute is 100 columns wide with its indentation, then 101.
    let words = |word: &str| format!(r#"{{"$defs": {{"Mood": {{"enum": ["{word}", "b"]}}}}}}"#);
    let at = "w".repeat(75);
    let said = format!("rename = \"{at}\"");
    assert!(written(&words(&at)).contains(&one_line("    ", &said)));
    assert!(written(&shape("kind", &at)).contains(&one_line("    ", &said)));
    let over = "w".repeat(76);
    let said = format!("rename = \"{over}\"");
    assert!(written(&words(&over)).contains(&over_lines("    ", &said)));
    assert!(written(&shape("kind", &over)).contains(&over_lines("    ", &said)));
}

#[test]
fn a_tag_is_on_one_line_up_to_the_width() {
    // The attribute is 100 columns wide, at no depth, then 101.
    let at = "k".repeat(82);
    let said = format!("tag = \"{at}\"");
    assert!(written(&shape(&at, "circle")).contains(&one_line("", &said)));
    let over = "k".repeat(83);
    let said = format!("tag = \"{over}\"");
    assert!(written(&shape(&over, "circle")).contains(&over_lines("", &said)));
}

#[test]
fn a_field_is_laid_out_a_level_deep_and_an_alias_at_none() {
    let ty = "::std::option::Option<::std::string::String>";
    // The field is 100 columns wide with its indentation, then 101.
    let at = "s".repeat(45);
    assert!(written(&holder(&at)).contains(&format!("    pub {at}: {ty},\n")));
    let over = "s".repeat(46);
    assert!(written(&holder(&over)).contains(&format!("    pub {over}:\n        {ty},\n")));
    // The alias is 100 columns wide, then 101.
    let list = |name: &str| {
        format!(r#"{{"$defs": {{"{name}": {{"type": "array", "items": {{"type": "string"}}}}}}}}"#)
    };
    let ty = "::std::vec::Vec<::std::string::String>";
    let at = format!("N{}", "a".repeat(48));
    assert!(written(&list(&at)).contains(&format!("pub type {at} = {ty};\n")));
    let over = format!("N{}", "a".repeat(49));
    assert!(written(&list(&over)).contains(&format!("pub type {over} =\n    {ty};\n")));
}
