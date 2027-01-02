use serde_json::{Value, json};

use super::{Alike, moment};

fn alike(held: &Value, taken: &Value) -> bool {
    Alike::default().difference(held, taken).is_none()
}

fn at(held: &Value, taken: &Value) -> Vec<String> {
    Alike::default()
        .difference(held, taken)
        .map(|difference| difference.pointers().to_vec())
        .unwrap_or_default()
}

#[test]
fn the_same_answer_is_alike() {
    let answer = json!({"status": 200, "body": {"name": "conformance", "count": 3}});
    assert!(alike(&answer, &answer));
}

#[test]
fn a_value_that_differs_is_not_alike() {
    assert!(!alike(
        &json!({"body": {"name": "conformance"}}),
        &json!({"body": {"name": "another"}})
    ));
}

#[test]
fn an_identifier_made_afresh_is_held_to_its_shape() {
    assert!(alike(
        &json!({"id": "3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b"}),
        &json!({"id": "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d"})
    ));
    assert!(alike(
        &json!(["c0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d"]),
        &json!(["0123456789abcdef0123456789ABCDEF"])
    ));
}

#[test]
fn a_moment_made_afresh_is_held_to_its_shape() {
    assert!(alike(
        &json!({"at": "2026-10-24T05:12:33.1234567Z"}),
        &json!({"at": "2026-10-25T01:00:00+02:00"})
    ));
}

#[test]
fn a_moment_inside_a_string_holding_json_is_held_to_its_shape() {
    assert!(alike(
        &json!({"value": "{\"FirstStart\":\"2026-10-24T05:12:33Z\",\"runs\":1}"}),
        &json!({"value": "{\"FirstStart\":\"2026-10-25T01:00:00+02:00\",\"runs\":1}"})
    ));
    assert_eq!(
        at(
            &json!("{\"FirstStart\":\"2026-10-24T05:12:33Z\",\"runs\":1}"),
            &json!("{\"FirstStart\":\"2026-10-24T05:12:33Z\",\"runs\":2}")
        ),
        ["", "/runs"]
    );
    assert_eq!(
        at(&json!("1"), &json!("2")),
        [""],
        "a number is no document"
    );
    assert_eq!(at(&json!("[1]"), &json!("{}")), ["", ""]);
    assert_eq!(at(&json!("[1]"), &json!("[x")), [""]);
}

#[test]
fn one_shape_does_not_stand_for_another() {
    assert!(!alike(
        &json!("3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b"),
        &json!("c0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d")
    ));
    assert!(!alike(
        &json!("2026-10-24T05:12:33Z"),
        &json!("c0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d")
    ));
    assert!(!alike(&json!("2026-10-24"), &json!("2026-10-25")));
    let lengths = Alike::exact().hex(4).hex(6);
    assert!(lengths.difference(&json!("abcd"), &json!("0123")).is_none());
    assert!(
        lengths
            .difference(&json!("abcd"), &json!("012345"))
            .is_some()
    );
}

#[test]
fn a_string_almost_in_a_shape_is_held_as_written() {
    assert!(!alike(
        &json!("3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3"),
        &json!("3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3c")
    ));
    assert!(!alike(
        &json!("g0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d"),
        &json!("c0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d")
    ));
    assert!(!alike(
        &json!("3f2b8c1e-9a4d-4f6b-8e2a1-c5d7e9f0a3b"),
        &json!("a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d")
    ));
}

#[test]
fn a_list_or_an_object_of_another_size_is_not_alike() {
    assert!(!alike(&json!([1, 2]), &json!([1, 2, 3])));
    assert!(!alike(&json!({"a": 1}), &json!({"a": 1, "b": 2})));
    assert!(!alike(&json!({"a": 1}), &json!({"b": 1})));
}

#[test]
fn values_of_another_kind_are_not_alike() {
    assert!(!alike(&json!("1"), &json!(1)));
    assert!(!alike(&json!(null), &json!(false)));
    assert!(alike(&json!(null), &json!(null)));
}

#[test]
fn a_number_is_the_same_however_it_is_written() {
    assert!(alike(&json!(1), &json!(1.0)));
    assert!(alike(&json!(-0.0), &json!(0)));
    assert!(alike(&json!(u64::MAX), &json!(u64::MAX)));
    assert!(!alike(&json!(1), &json!(2)));
    assert!(!alike(&json!(1.5), &json!(1)));
    assert!(!alike(&json!(-1), &json!(1)));
}

#[test]
fn a_number_in_a_document_is_read_to_its_last_bit() {
    let documents = |held: &str, taken: &str| at(&json!({ "doc": held }), &json!({ "doc": taken }));
    assert_eq!(documents("[5e-324]", "[0]"), ["/doc", "/0"]);
    assert_eq!(documents("[0.30000000000000004]", "[0.3]"), ["/doc", "/0"]);
    assert_eq!(
        documents("[1e21]", "[1000000000000000000000]"),
        Vec::<String>::new()
    );
}

#[test]
fn a_string_whose_json_names_a_key_twice_is_no_document() {
    let documents = |held: &str, taken: &str| at(&json!({ "doc": held }), &json!({ "doc": taken }));
    // Read as a document, the two would be alike, the second `a` winning.
    assert_eq!(documents(r#"{"a":1,"a":2}"#, r#"{"a":2}"#), ["/doc"]);
    assert_eq!(
        documents(r#"[{"a":1}]"#, r#"[{"a":1,"\u0061":1}]"#),
        ["/doc"]
    );
    // As strings, the same text is alike all the same.
    assert_eq!(
        documents(r#"{"a":1,"a":2}"#, r#"{"a":1,"a":2}"#),
        Vec::<String>::new()
    );
    // A moment in it is held to itself, as it is in any string.
    assert_eq!(
        documents(
            r#"{"at":"2026-10-24T05:12:33Z","at":1}"#,
            r#"{"at":"2026-10-25T05:12:33Z","at":1}"#
        ),
        ["/doc"]
    );
}

#[test]
fn exact_holds_every_value_to_itself() {
    let exact = Alike::exact();
    for (held, taken) in [
        (
            "3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b",
            "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d",
        ),
        (
            "c0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d",
            "0123456789abcdef0123456789ABCDEF",
        ),
        ("2026-10-24T05:12:33Z", "2026-10-25T05:12:33Z"),
    ] {
        assert!(exact.difference(&json!(held), &json!(taken)).is_some());
    }
    assert_eq!(Alike::default(), Alike::exact().moments().hex(32).uuids());
}

#[test]
fn the_first_difference_is_named_by_a_pointer_in_the_order_of_the_names() {
    assert_eq!(
        at(
            &json!({"b": [1, {"c/d~e": 2}], "a": 1, "z": 9}),
            &json!({"b": [1, {"c/d~e": 3}], "a": 1, "z": 8})
        ),
        ["/b/1/c~1d~0e"]
    );
    assert_eq!(
        at(&json!({"b": 1, "a": 1}), &json!({"c": 1, "b": 2})),
        ["/a"],
        "the name missing on one side comes first"
    );
    assert_eq!(at(&json!({"a": 1}), &json!({"a": 1, "b": 2})), ["/b"]);
    assert_eq!(at(&json!([1, 2]), &json!([1, 3, 4])), ["/1"]);
    assert_eq!(at(&json!([1, 2]), &json!([1, 2, 4])), ["/2"]);
    assert_eq!(at(&json!([[1, 2, 3]]), &json!([[1, 2]])), ["/0/2"]);
    assert_eq!(at(&json!(1), &json!("1")), [""]);
    assert_eq!(
        at(&json!({"é": 1, "z": 1}), &json!({"é": 2, "z": 2})),
        ["/z"],
        "by the bytes of UTF-8"
    );
}

#[test]
fn a_difference_says_where_and_not_what() {
    let difference = Alike::default()
        .difference(
            &json!({"doc": "{\"secret\":\"one\"}"}),
            &json!({"doc": "{\"secret\":\"two\"}"}),
        )
        .unwrap();
    assert_eq!(difference.pointer(), "/doc");
    assert_eq!(difference.pointers(), ["/doc", "/secret"]);
    let shown = difference.to_string();
    assert_eq!(
        shown,
        "the values differ at \"/doc\", in the JSON it holds at \"/secret\""
    );
    assert!(!shown.contains("one") && !shown.contains("two"));
    let root = Alike::default().difference(&json!(1), &json!(2)).unwrap();
    assert_eq!(root.pointer(), "");
    assert_eq!(root.to_string(), "the values differ at \"\"");
}

#[test]
fn a_value_deeper_than_any_stack_is_compared() {
    // `json!` would write a value it is handed by a call for each level.
    let deep = |inner: Value| (0..100_000).fold(inner, |inner, _| Value::Array(vec![inner]));
    let (held, taken) = (deep(json!(1)), deep(json!(2)));
    let difference = Alike::default().difference(&held, &taken).unwrap();
    assert_eq!(difference.pointer().len(), 200_000);
    assert!(Alike::default().difference(&held, &held).is_none());
    for value in [held, taken] {
        let mut parts = vec![value];
        while let Some(part) = parts.pop() {
            if let Value::Array(items) = part {
                parts.extend(items);
            }
        }
    }
}

#[test]
fn a_moment_is_a_date_in_the_calendar_and_a_time_on_the_clock() {
    for text in [
        "2026-10-24T05:12:33Z",
        "2026-10-24t05:12:33z",
        "2026-10-24T05:12:33.5+02:00",
        "2026-10-24T23:59:60-23:59",
        "2024-02-29T00:00:00Z",
        "2000-02-29T00:00:00Z",
        "2026-12-31T00:00:00Z",
        "2026-04-30T00:00:00Z",
    ] {
        assert!(moment(text.as_bytes()), "{text}");
    }
    for text in [
        "2026-10-24 05:12:33Z",
        "2026-10-24T05:12:33",
        "2026-10-24T05:12Z",
        "2026-10-24T05:12:33.Z",
        "2026-10-24T05:12:33+0200",
        "2026-10-24T05:12:33+24:00",
        "2026-10-24T05:12:33+02:60",
        "2026-10-24T05:12:33+0x:00",
        "2026-10-24T05:12:33+02:0x",
        "2026-13-24T05:12:33Z",
        "2026-00-24T05:12:33Z",
        "2026-10-00T05:12:33Z",
        "2026-04-31T05:12:33Z",
        "2026-02-29T05:12:33Z",
        "1900-02-29T05:12:33Z",
        "2026-10-24T24:12:33Z",
        "2026-10-24T05:60:33Z",
        "2026-10-24T05:12:61Z",
        "2026-1x-24T05:12:33Z",
        "x026-10-24T05:12:33Z",
        "2026-10-2xT05:12:33Z",
        "2026-10-24T0x:12:33Z",
        "2026-10-24T05:1x:33Z",
        "2026-10-24T05:12:3xZ",
        "2026-10-24X05:12:33Z",
        "2026-10-24T05:12:33ZZ",
    ] {
        assert!(!moment(text.as_bytes()), "{text}");
    }
}

#[test]
fn a_difference_withholds_each_key_the_rules_that_ship_change() {
    // Built from pieces, so that no scanner takes it for a leak.
    let token = ["ghp", "_0123456789abcdefghij", "ABCDEFGHIJ012345"].concat();
    let difference = Alike::exact().difference(
        &json!({ &token: { "a/b": 1 } }),
        &json!({ &token: { "a/b": 2 } }),
    );
    let shown = difference.as_ref().map(|difference| {
        (
            difference.pointer(),
            difference.to_string(),
            format!("{difference:?}"),
        )
    });
    let (pointer, words, debug) = shown.unwrap();
    assert_eq!(pointer, "/[REDACTED]/a~1b");
    assert_eq!(words, "the values differ at \"/[REDACTED]/a~1b\"");
    assert!(!debug.contains(&token), "{debug}");

    let within = at(
        &json!({ "doc": "{\"~x\":{\"https://u:hunter2@h.example/\":[1]}}" }),
        &json!({ "doc": "{\"~x\":{\"https://u:hunter2@h.example/\":[2]}}" }),
    );
    assert_eq!(within, ["/doc", "/~0x/[REDACTED]/0"]);
}
