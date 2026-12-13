use super::*;

#[test]
fn a_scalar_is_no_deeper_than_nothing() {
    for value in [
        New::Null,
        New::Bool(true),
        New::Number("1"),
        New::String("a"),
        New::from("a"),
        New::from(false),
    ] {
        assert_eq!(
            value.measure(),
            Measure {
                depth: 0,
                spelled: true,
                raw: vec![],
            }
        );
    }
    assert_eq!(New::from("a"), New::String("a"));
    assert_eq!(New::from(false), New::Bool(false));
}

#[test]
fn the_depth_is_that_of_the_deepest_branch() {
    let value = New::Object(vec![
        ("a", New::Array(vec![])),
        (
            "b",
            New::Array(vec![
                New::Null,
                New::Object(vec![("c", New::Array(vec![]))]),
            ]),
        ),
        ("d", New::Null),
    ]);
    assert_eq!(value.measure().depth, 4);
    assert_eq!(New::Array(vec![]).measure().depth, 1);
    assert_eq!(New::Object(vec![]).measure().depth, 1);
}

#[test]
fn a_value_that_nests_very_deep_is_measured_without_a_call_for_each_level() {
    let mut value = New::Null;
    for _ in 0..100_000 {
        value = New::Array(vec![value]);
    }
    assert_eq!(value.measure().depth, 100_000);
    // Let go of it a level at a time, as the caller who built it would.
    while let New::Array(mut items) = value {
        value = items.pop().unwrap_or(New::Null);
    }
}

#[test]
fn a_number_anywhere_in_it_must_be_spelled_as_json_spells_one() {
    for number in ["0", "-0", "12", "1.50", "6.02e23", "1E-7"] {
        assert!(New::Number(number).measure().spelled, "{number}");
    }
    for number in ["", "+1", "01", "1.", ".5", "1e", "NaN", "1 "] {
        assert!(!New::Number(number).measure().spelled, "{number}");
    }
    let value = New::Object(vec![
        ("a", New::Number("1")),
        ("b", New::Array(vec![New::Number("2"), New::Number("x")])),
    ]);
    assert!(!value.measure().spelled);
}

#[test]
fn each_raw_value_is_measured_with_the_arrays_and_objects_around_it() {
    let value = New::Object(vec![
        ("a", New::Raw("[1]")),
        ("b", New::Array(vec![New::Raw("{}")])),
    ]);
    let measure = value.measure();
    assert_eq!(measure.depth, 2);
    assert!(measure.spelled);
    let mut raw = measure.raw;
    raw.sort_unstable();
    assert_eq!(raw, vec![("[1]", 1), ("{}", 2)]);
    assert_eq!(New::Raw("x").measure().raw, vec![("x", 0)]);
    assert_eq!(format!("{:?}", New::Raw("secret")), "raw");
}

/// A value on its way into a file may be a credential, so it shows its
/// kind alone.
#[test]
fn a_value_shows_its_kind_and_not_what_it_says() {
    let values = [
        (New::Null, "null"),
        (New::Bool(true), "bool"),
        (New::Number("4545"), "number"),
        (New::String("hunter7"), "string"),
        (New::Array(vec![New::String("hunter7")]), "array"),
        (New::Object(vec![("pin", New::Number("4545"))]), "object"),
        (New::Raw("\"hunter7\""), "raw"),
    ];
    for (value, kind) in values {
        assert_eq!(format!("{value:?}"), kind);
    }
}

#[test]
fn a_value_is_written_compact_with_its_members_in_the_order_given() {
    let value = New::Object(vec![
        ("z", New::from("last \"first\"\n\u{1}/\u{e9}\u{2028}\u{7f}")),
        ("m", New::Array(vec![New::from("x"), New::Number("1.50")])),
        ("b", New::Array(vec![])),
        ("c", New::Object(vec![])),
        ("t", New::from(true)),
        ("f", New::from(false)),
        ("n", New::Null),
        ("r", New::Raw("{\"k\" : [ 1 ]}")),
        ("z", New::Number("-0")),
    ]);
    assert_eq!(
        value.compact(),
        "{\"z\":\"last \\\"first\\\"\\n\\u0001/\u{e9}\u{2028}\u{7f}\",\"m\":[\"x\",1.50],\
         \"b\":[],\"c\":{},\"t\":true,\"f\":false,\"n\":null,\"r\":{\"k\" : [ 1 ]},\"z\":-0}"
    );
    assert_eq!(New::Null.compact(), "null");
    assert_eq!(New::Raw(" 1 ").compact(), " 1 ");
}

#[test]
fn a_string_is_written_compact_as_quoted_writes_it() {
    let text: String = (0..=0x80_u8)
        .map(char::from)
        .chain(['\u{2028}', '\u{1f600}'])
        .collect();
    assert_eq!(New::from(text.as_str()).compact(), crate::quoted(&text));
    assert_eq!(
        New::Object(vec![(text.as_str(), New::Null)]).compact(),
        format!("{{{}:null}}", crate::quoted(&text))
    );
}

#[test]
fn a_value_that_nests_very_deep_is_written_compact_without_a_call_for_each_level() {
    let mut value = New::Raw("0");
    for _ in 0..100_000 {
        value = New::Object(vec![("a", New::Array(vec![value]))]);
    }
    let written = value.compact();
    while let New::Object(mut members) = value {
        value = match members.pop() {
            Some((_, New::Array(mut items))) => items.pop().unwrap_or(New::Null),
            _ => New::Null,
        };
    }
    assert_eq!(
        written,
        "{\"a\":[".repeat(100_000) + "0" + &"]}".repeat(100_000)
    );
}

#[test]
fn a_value_is_indented_with_each_member_and_element_on_a_line_of_its_own() {
    let value = New::Object(vec![
        ("z", New::from("last \"first\"\n\u{1}/\u{e9}\u{2028}\u{7f}")),
        ("m", New::Array(vec![New::from("x"), New::Number("1.50")])),
        ("b", New::Array(vec![])),
        ("c", New::Object(vec![])),
        (
            "o",
            New::Object(vec![("t", New::from(true)), ("n", New::Null)]),
        ),
        ("r", New::Raw("{\"k\" : [ 1 ]}")),
        ("z", New::Number("-0")),
    ]);
    assert_eq!(
        value.indented(Indent::default(), LineEnd::Lf),
        "{\n  \"z\": \"last \\\"first\\\"\\n\\u0001/\u{e9}\u{2028}\u{7f}\",\n  \"m\": [\n    \"x\",\n    \
         1.50\n  ],\n  \"b\": [],\n  \"c\": {},\n  \"o\": {\n    \"t\": true,\n    \"n\": null\n  },\n  \
         \"r\": {\"k\" : [ 1 ]},\n  \"z\": -0\n}"
    );
    let list = New::Array(vec![New::Array(vec![New::Null]), New::from(false)]);
    assert_eq!(
        list.indented(Indent::Tab, LineEnd::CrLf),
        "[\r\n\t[\r\n\t\tnull\r\n\t],\r\n\tfalse\r\n]"
    );
    assert_eq!(
        list.indented(Indent::Spaces(0), LineEnd::Lf),
        "[\n[\nnull\n],\nfalse\n]"
    );
    assert_eq!(New::Null.indented(Indent::Spaces(4), LineEnd::CrLf), "null");
    assert_eq!(New::Array(vec![]).indented(Indent::Tab, LineEnd::Lf), "[]");
    assert_eq!(New::Raw(" 1 ").indented(Indent::Tab, LineEnd::Lf), " 1 ");
}

#[test]
fn a_value_is_indented_as_serde_json_writes_it_pretty() {
    let text: String = (0..=0x80_u8)
        .map(char::from)
        .chain(['\u{2028}', '\u{1f600}'])
        .collect();
    // In the order of their keys, which is the order `serde_json` keeps an
    // object's members in.
    let value = New::Object(vec![
        (text.as_str(), New::from(text.as_str())),
        ("empty", New::Array(vec![])),
        ("list", New::strings(&["a: b", "c\r\n"])),
        ("nested", New::Object(vec![("deeper", New::Object(vec![]))])),
        ("version", New::Number("1")),
    ]);
    let read: serde_json::Value = serde_json::from_str(&value.compact()).unwrap();
    assert_eq!(
        value.indented(Indent::default(), LineEnd::Lf),
        serde_json::to_string_pretty(&read).unwrap()
    );
}

#[test]
fn a_value_that_nests_very_deep_is_indented_without_a_call_for_each_level() {
    let mut value = New::Raw("0");
    for _ in 0..100_000 {
        value = New::Array(vec![value]);
    }
    let written = value.indented(Indent::Spaces(0), LineEnd::Lf);
    while let New::Array(mut items) = value {
        value = items.pop().unwrap_or(New::Null);
    }
    assert_eq!(
        written,
        "[\n".repeat(100_000) + "0" + &"\n]".repeat(100_000)
    );
}

#[test]
fn strings_are_an_array_of_each_in_its_order() {
    let owned = ["b".to_owned(), "a".to_owned()];
    assert_eq!(
        New::strings(&owned),
        New::Array(vec![New::String("b"), New::String("a")])
    );
    assert_eq!(New::strings(&["x", "y"]).compact(), r#"["x","y"]"#);
    assert_eq!(New::strings::<String>(&[]), New::Array(vec![]));
}
