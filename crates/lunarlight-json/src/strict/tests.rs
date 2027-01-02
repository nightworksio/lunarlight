//! Tests of reading through serde with an object alone for a struct.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};

use super::*;

#[derive(Debug, Deserialize, PartialEq)]
struct Named {
    name: String,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Count(u64);

#[derive(Debug, Deserialize)]
struct Holder {
    #[serde(rename = "name")]
    _name: String,
    #[serde(rename = "maybe")]
    _maybe: Option<Named>,
}

#[derive(Debug, Deserialize, PartialEq)]
enum Shape {
    Point,
    Circle(f64),
    Pair(i64, i64),
    Box { width: u64 },
}

#[derive(Debug, Deserialize, PartialEq)]
struct Everything {
    flag: bool,
    small: i64,
    large: u64,
    fraction: f64,
    text: String,
    nothing: Option<String>,
    maybe: Option<Named>,
    count: Count,
    items: Vec<Named>,
    by_key: BTreeMap<String, Named>,
    shapes: Vec<Shape>,
    kept: Value,
    unit: (),
}

fn everything() -> Value {
    json!({
        "flag": true, "small": -3, "large": 18_446_744_073_709_551_615_u64, "fraction": 0.5,
        "text": "a \"quoted\" text", "nothing": null, "maybe": { "name": "m" }, "count": 7,
        "items": [{ "name": "a" }, { "name": "b" }], "by_key": { "k": { "name": "v" } },
        "shapes": ["Point", { "Circle": 1.5 }, { "Pair": [1, -2] }, { "Box": { "width": 4 } }],
        "kept": [1, { "x": null }], "unit": null, "other": [[], {}],
    })
}

#[test]
fn every_kind_of_value_is_read_as_serde_json_reads_it() {
    let expected = Everything {
        flag: true,
        small: -3,
        large: u64::MAX,
        fraction: 0.5,
        text: "a \"quoted\" text".to_owned(),
        nothing: None,
        maybe: Some(Named {
            name: "m".to_owned(),
        }),
        count: Count(7),
        items: vec![
            Named {
                name: "a".to_owned(),
            },
            Named {
                name: "b".to_owned(),
            },
        ],
        by_key: BTreeMap::from([(
            "k".to_owned(),
            Named {
                name: "v".to_owned(),
            },
        )]),
        shapes: vec![
            Shape::Point,
            Shape::Circle(1.5),
            Shape::Pair(1, -2),
            Shape::Box { width: 4 },
        ],
        kept: json!([1, { "x": null }]),
        unit: (),
    };
    let text = everything().to_string();
    assert_eq!(from_slice::<Everything>(text.as_bytes()).unwrap(), expected);
    assert_eq!(from_str::<Everything>(&text).unwrap(), expected);
    assert_eq!(from_value::<Everything>(everything()).unwrap(), expected);
    assert_eq!(
        serde_json::from_value::<Everything>(everything()).unwrap(),
        expected
    );
    from_str::<IgnoredAny>(&text).unwrap();
}

#[test]
fn a_struct_is_read_from_an_object_alone_at_any_depth() {
    let arrays = [
        json!(["n"]),
        json!({ "name": "n", "maybe": ["m"] }),
        json!([["a"]]),
        json!({ "k": ["v"] }),
        json!({ "Box": [4] }),
    ];
    assert!(serde_json::from_value::<Named>(arrays[0].clone()).is_ok());
    assert!(from_value::<Named>(arrays[0].clone()).is_err());
    assert!(from_slice::<Named>(br#"["n"]"#).is_err());
    assert!(serde_json::from_value::<Holder>(arrays[1].clone()).is_ok());
    assert!(from_value::<Holder>(arrays[1].clone()).is_err());
    assert!(serde_json::from_value::<Vec<Named>>(arrays[2].clone()).is_ok());
    assert!(from_value::<Vec<Named>>(arrays[2].clone()).is_err());
    assert!(from_value::<BTreeMap<String, Named>>(arrays[3].clone()).is_err());
    let variant = arrays[4].to_string();
    assert!(serde_json::from_str::<Shape>(&variant).is_ok());
    assert!(from_str::<Shape>(&variant).is_err());
    assert!(from_value::<Shape>(json!("Box")).is_err());
}

#[test]
fn a_value_of_another_kind_is_refused_where_serde_json_stopped() {
    let own = serde_json::from_str::<Named>("5").unwrap_err();
    assert!(own.to_string().contains("expected struct Named"), "{own}");
    let refused = from_str::<Named>("5").unwrap_err();
    assert_eq!(
        refused,
        ReadError::Unfit {
            line: own.line(),
            column: own.column(),
            member: None,
        }
    );
    assert_eq!(
        refused.to_string(),
        format!(
            "line {}, column {}: the JSON is not what is read",
            own.line(),
            own.column()
        )
    );
}

#[test]
fn a_refusal_names_the_place_and_the_member_and_never_quotes_the_text() {
    #[derive(Debug, Deserialize)]
    struct Branch {
        #[serde(rename = "name")]
        _name: String,
        #[serde(rename = "commit")]
        _commit: Named,
    }
    let text = r#"{"name": "main", "commit": "s3cret"}"#;
    let own = serde_json::from_str::<Branch>(text).unwrap_err();
    assert!(own.to_string().contains("s3cret"), "{own}");
    let expected = ReadError::Unfit {
        line: own.line(),
        column: own.column(),
        member: Some("commit"),
    };
    assert_eq!(from_str::<Branch>(text).unwrap_err(), expected);
    assert_eq!(from_slice::<Branch>(text.as_bytes()).unwrap_err(), expected);
    let refused = from_str::<Branch>(text).unwrap_err();
    assert_eq!(refused.member(), Some("commit"));
    assert!(!format!("{refused} {refused:?}").contains("s3cret"));
    assert!(!refused.said().json().contains("s3cret"));
    // A value read from no text is refused at no line, by its member alone.
    let value = json!({ "name": "main", "commit": "s3cret" });
    let refused = from_value::<Branch>(value).unwrap_err();
    assert_eq!(
        refused,
        ReadError::Unfit {
            line: 0,
            column: 0,
            member: Some("commit"),
        }
    );
    assert!(!format!("{refused} {refused:?}").contains("s3cret"));
    // What is no JSON, or more than one value, names no member.
    for text in [r#"{"name": "main", "commit""#, r#"{"name": "n"} {"#] {
        let refused = from_str::<Named>(text).unwrap_err();
        assert_eq!(
            (refused.kind(), refused.member()),
            ("unfit", None),
            "{text}"
        );
    }
    let unread = from_str::<Nest>(r#"{"id": 1, "one": {"name": 1}}"#).unwrap_err();
    assert_eq!(unread.member(), Some("name"));
}

#[test]
fn a_unit_variant_written_as_an_object_reads_its_value_as_nothing() {
    assert_eq!(
        from_str::<Shape>(r#"{"Point": null}"#).unwrap(),
        Shape::Point
    );
    assert!(serde_json::from_value::<Shape>(json!({ "Point": 1 })).is_err());
    assert!(from_value::<Shape>(json!({ "Point": 1 })).is_err());
}

#[test]
fn a_text_is_read_whole() {
    assert!(from_slice::<Named>(br#"{"name": "n"} {"#).is_err());
    assert!(from_slice::<Named>(b"{").is_err());
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    assert!(from_str::<Value>(&deep).is_err());
    assert!(format!("{:?}", Strict::new(1)).contains("Strict"));
}

/// A struct whose members hold structs in each way a type holds one.
#[derive(Debug, Deserialize)]
struct Nest {
    #[serde(rename = "id")]
    _id: u64,
    #[serde(rename = "one")]
    _one: Option<Named>,
    #[serde(rename = "many", default)]
    _many: Vec<Named>,
    #[serde(rename = "by_key", default)]
    _by_key: BTreeMap<String, Named>,
    #[serde(rename = "levels", default)]
    _levels: BTreeMap<String, u64>,
    #[serde(rename = "shape")]
    _shape: Option<Shape>,
    #[serde(rename = "count")]
    _count: Option<Count>,
}

#[test]
fn the_member_that_was_not_read_is_named_as_the_type_names_it() {
    for (text, name) in [
        (r#"{"id": "s3cret"}"#, Some("id")),
        (r#"{"id": null}"#, Some("id")),
        (r#"{"id": 1, "id": 2}"#, Some("id")),
        ("{}", Some("id")),
        (r#"{"one": {"name": "a"}}"#, Some("id")),
        (r#"{"one": {"name": "a"}, "id": []}"#, Some("id")),
        (r#"{"id": 1, "one": {}}"#, Some("name")),
        (r#"{"id": 1, "one": {"name": 1}}"#, Some("name")),
        (
            r#"{"id": 1, "one": {"name": "a", "name": "b"}}"#,
            Some("name"),
        ),
        (r#"{"id": 1, "one": ["a"]}"#, Some("one")),
        (r#"{"id": 1, "many": 7}"#, Some("many")),
        (
            r#"{"id": 1, "many": [{"name": "a"}, "s3cret"]}"#,
            Some("many"),
        ),
        (r#"{"id": 1, "many": [{"name": "a"}, {}]}"#, Some("name")),
        (r#"{"id": 1, "levels": {"s3cret": "x"}}"#, Some("levels")),
        // A key of a map that is a member's name is a key of the map still.
        (r#"{"id": 1, "levels": {"id": "x"}}"#, Some("levels")),
        (r#"{"id": 1, "by_key": {"count": 1}}"#, Some("by_key")),
        (r#"{"id": 1, "by_key": {"k": {"name": 1}}}"#, Some("name")),
        (r#"{"id": 1, "shape": "s3cret"}"#, Some("shape")),
        (
            r#"{"id": 1, "shape": {"Box": {"width": "x"}}}"#,
            Some("shape"),
        ),
        (r#"{"id": 1, "shape": {"Pair": [1, "x"]}}"#, Some("shape")),
        (r#"{"id": 1, "count": "x"}"#, Some("count")),
        // A member the type does not name is passed over, and leaves none.
        (r#"{"other": {"name": 1}, "id": "x"}"#, Some("id")),
        // The text is read, is of another kind, or is no JSON.
        (r#"{"id": 1}"#, None),
        (r#"["id"]"#, None),
        ("7", None),
        (r#"{"id": "x", "one""#, None),
        (r#"{"id": "x"} {"#, None),
    ] {
        assert_eq!(unread_member::<Nest>(text.as_bytes()), name, "{text}");
    }
    // A list says nothing of its items, and each item what it holds.
    let listed = |text: &str| unread_member::<Vec<Named>>(text.as_bytes());
    assert_eq!(listed(r#"[{"name": "a"}, 7]"#), None);
    assert_eq!(listed(r#"[{"name": "a"}, {"name": 7}]"#), Some("name"));
}

/// `text` read by [`unique`] within the default limits, a byte order mark
/// refused.
fn read<T: DeserializeOwned>(text: &str) -> Result<T, ReadError> {
    unique(text, Limits::default(), Mark::Refused)
}

/// Why the bounded reader refused `text` within `limits`, and where.
fn refused(text: &str, limits: Limits) -> (Kind, usize) {
    match unique::<Value>(text, limits, Mark::Refused) {
        Err(ReadError::Json(error)) => (error.reason(), error.at()),
        other => panic!("the bounded reader refuses it: {other:?}"),
    }
}

/// The `Named` that `{"name":"n"}` is.
fn named() -> Named {
    Named {
        name: "n".to_owned(),
    }
}

/// `depth` arrays, each in the one before it.
fn nested(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn a_text_is_read_within_its_bytes() {
    let text = r#"{"name":"n"}"#;
    assert_eq!(text.len(), 12);
    for most in [12, 13] {
        let limits = Limits::default().bytes(most);
        assert_eq!(unique(text, limits, Mark::Refused), Ok(named()));
    }
    let limits = Limits::default().bytes(11);
    assert_eq!(refused(text, limits), (Kind::TooLarge { most: 11 }, 11));
    let own = parse_unique(text, &Options::new().limits(limits)).unwrap_err();
    assert_eq!(
        unique::<Named>(text, limits, Mark::Refused),
        Err(ReadError::Json(own))
    );
}

#[test]
fn a_text_is_read_within_its_depth() {
    let text = "[[1]]";
    for most in [2, 3] {
        let limits = Limits::default().depth(most);
        assert_eq!(
            unique::<Value>(text, limits, Mark::Refused),
            Ok(json!([[1]]))
        );
    }
    let limits = Limits::default().depth(1);
    assert_eq!(refused(text, limits), (Kind::TooDeep { most: 1 }, 1));
}

#[test]
fn serde_reads_one_array_or_object_fewer_than_the_default_depth() {
    assert!(read::<Value>(&nested(127)).is_ok());
    // The bounded reader takes 128, and `serde_json` refuses the 128th.
    assert!(matches!(
        read::<Value>(&nested(128)),
        Err(ReadError::Unfit { line: 1, .. })
    ));
    assert_eq!(
        refused(&nested(129), Limits::default()),
        (Kind::TooDeep { most: 128 }, 128)
    );
    // A caller that bounds the depth at 127 is told by the bounded reader.
    assert_eq!(
        refused(&nested(128), Limits::default().depth(127)),
        (Kind::TooDeep { most: 127 }, 127)
    );
}

#[test]
fn a_key_an_object_has_twice_is_refused_at_any_depth() {
    let twice = [
        (r#"{"a":1,"a":2}"#, 7),
        (r#"{"o":{"a":1,"a":2}}"#, 12),
        (r#"[{"o":[{"a":1,"a":2}]}]"#, 14),
    ];
    for (text, at) in twice {
        assert_eq!(
            refused(text, Limits::default()),
            (Kind::Repeated, at),
            "{text}"
        );
        // Whatever is asked for, a type that reads no member among them.
        assert!(matches!(
            read::<IgnoredAny>(text),
            Err(ReadError::Json(error)) if error.reason() == Kind::Repeated
        ));
    }
    // One key in two objects is each object's own.
    assert_eq!(
        read::<Value>(r#"[{"a":1},{"a":2}]"#),
        Ok(json!([{ "a": 1 }, { "a": 2 }]))
    );
    assert_eq!(
        read::<Value>(r#"{"a":{"a":1}}"#),
        Ok(json!({ "a": { "a": 1 } }))
    );
}

#[test]
fn a_byte_order_mark_is_refused_or_passed_over_as_the_caller_says() {
    let plain = r#"{"name":"n"}"#;
    let marked = format!("\u{feff}{plain}");
    for mark in [Mark::Refused, Mark::Passed] {
        assert_eq!(unique(plain, Limits::default(), mark), Ok(named()));
    }
    assert_eq!(
        unique(&marked, Limits::default(), Mark::Passed),
        Ok(named())
    );
    assert_eq!(
        unique::<Named>(&marked, Limits::default(), Mark::Refused),
        Err(ReadError::Unfit {
            line: 1,
            column: 1,
            member: None,
        })
    );
    assert_eq!(
        unique::<Value>(&marked, Limits::default(), Mark::Refused),
        Err(ReadError::Unfit {
            line: 1,
            column: 1,
            member: None,
        })
    );
    // The mark is three of the bytes read, passed over or not.
    assert_eq!(marked.len(), 15);
    for mark in [Mark::Refused, Mark::Passed] {
        let short = Limits::default().bytes(14);
        assert!(matches!(
            unique::<Named>(&marked, short, mark),
            Err(ReadError::Json(error)) if error.reason() == Kind::TooLarge { most: 14 }
        ));
    }
    let whole = Limits::default().bytes(15);
    assert_eq!(unique(&marked, whole, Mark::Passed), Ok(named()));
}

#[test]
fn what_follows_the_value_and_what_is_no_json_is_the_bounded_reader_s_to_refuse() {
    let limits = Limits::default();
    assert_eq!(refused(r#"{"name":"n"} x"#, limits).0, Kind::Trailing);
    assert_eq!(refused("1 2", limits).0, Kind::Trailing);
    assert_eq!(refused("{} {}", limits).0, Kind::Trailing);
    assert_eq!(refused("", limits), (Kind::End, 0));
    assert_eq!(refused("{", limits).0, Kind::End);
    assert_eq!(refused("{'a':1}", limits).0, Kind::Unexpected);
    // Space after the value is no part of it and follows nothing.
    assert_eq!(read::<Named>("{\"name\":\"n\"} \r\n\t"), Ok(named()));
}

#[test]
fn what_serde_does_not_read_is_unfit_where_serde_json_stopped() {
    let text = "{\n     \"name\": 1}";
    let own = serde_json::from_str::<Named>(text).unwrap_err();
    assert_eq!(own.line(), 2);
    assert!(own.column() > 2, "{}", own.column());
    assert_eq!(
        read::<Named>(text),
        Err(ReadError::Unfit {
            line: own.line(),
            column: own.column(),
            member: Some("name"),
        })
    );
    // A struct is read from an object alone.
    assert!(matches!(
        read::<Named>(r#"["n"]"#),
        Err(ReadError::Unfit { line: 1, .. })
    ));
    // JSON writes a number no double holds, and `serde_json` reads none.
    assert!(parse_unique("1e999", &Options::new()).is_ok());
    assert!(matches!(
        read::<Value>("1e999"),
        Err(ReadError::Unfit { line: 1, .. })
    ));
}

#[test]
fn a_value_is_what_serde_json_reads_of_the_text() {
    let read_alike = [
        r#"{"a":[1,-0,1.5e3,18446744073709551616,"\u00e9\ud83d\ude00",null,true],"b":{}}"#,
        r#""text""#,
        "0.1",
        " [ ] ",
        "-9223372036854775808",
    ];
    for text in read_alike {
        let own = serde_json::from_str::<Value>(text).unwrap();
        assert_eq!(read::<Value>(text), Ok(own), "{text}");
    }
    let refused_alike = [
        "1e999".to_owned(),
        "\u{feff}1".to_owned(),
        nested(128),
        "[1,]".to_owned(),
    ];
    for text in refused_alike {
        assert!(serde_json::from_str::<Value>(&text).is_err(), "{text}");
        assert!(read::<Value>(&text).is_err(), "{text}");
    }
}

#[test]
fn why_a_text_is_unread_is_said_without_the_text() {
    let limits = Limits::default();
    let twice = r#"{"s3cret":1,"s3cret":2}"#;
    let own = parse_unique(twice, &Options::new()).unwrap_err();
    let json = unique::<Value>(twice, limits, Mark::Refused).unwrap_err();
    assert_eq!(json.to_string(), own.to_string());
    assert_eq!(
        json.to_string(),
        "line 1: an object has a key more than once"
    );
    let unfit = ReadError::Unfit {
        line: 2,
        column: 5,
        member: Some("name"),
    };
    assert_eq!(
        unfit.to_string(),
        "line 2, column 5: the JSON is not what is read"
    );
    assert_eq!(
        unfit.said().json(),
        r#"{"id":"json.placed.unfit","arguments":{"line":2,"column":5}}"#
    );
    assert_eq!(json.said().json(), own.said().json());
    assert_eq!(
        json.said().json(),
        r#"{"id":"lines.on_line","arguments":{"line":1,"fault":{"id":"json.kind.repeated","arguments":{}}}}"#
    );
    let said = read::<Named>(r#"{"name":["s3cret"]}"#).unwrap_err();
    assert!(!format!("{said} {said:?}").contains("s3cret"));
    let error: &dyn std::error::Error = &said;
    assert!(error.source().is_none());
    assert_eq!(format!("{:?}", Mark::Passed), "Passed");
}

#[test]
fn why_a_text_is_unread_is_a_word_a_line_and_a_column() {
    let limits = Limits::default();
    let twice = unique::<Value>("[\n{\"a\":1,\"a\":2}]", limits, Mark::Refused).unwrap_err();
    assert_eq!(
        (twice.kind(), twice.line(), twice.column()),
        ("repeated", 2, None)
    );
    let long = unique::<Value>("[1]", limits.bytes(2), Mark::Refused).unwrap_err();
    assert_eq!((long.kind(), long.line()), ("too_large", 1));
    let unfit = ReadError::Unfit {
        line: 3,
        column: 7,
        member: Some("name"),
    };
    assert_eq!(
        (unfit.kind(), unfit.line(), unfit.column(), unfit.member()),
        ("unfit", 3, Some(7), Some("name"))
    );
    assert_eq!(twice.member(), None);
    let stopped = read::<Named>("{\n\"name\":1}").unwrap_err();
    assert_eq!((stopped.kind(), stopped.line()), ("unfit", 2));
    assert!(stopped.column().is_some_and(|column| column > 0));
}

/// `bytes`, which their reader bounded, read as one value.
fn bounded(bytes: &[u8]) -> Result<Value, ReadError> {
    unique_bounded(bytes, Mark::Refused)
}

/// Whether `bytes` are refused, and for a key an object names twice.
fn repeats(bytes: &[u8]) -> Option<bool> {
    bounded(bytes)
        .err()
        .map(|unread| matches!(unread, ReadError::Json(error) if error.reason() == Kind::Repeated))
}

#[test]
fn bytes_that_name_a_key_twice_are_refused_and_any_others_are_read_as_serde_reads_them() {
    assert_eq!(
        bounded(br#"{"a":1,"b":[{"c":2}]}"#).unwrap()["b"][0]["c"],
        2
    );
    assert_eq!(repeats(br#"{"aud":"a","aud":"b"}"#), Some(true));
    assert_eq!(repeats(br#"[{"x":1},{"y":{"z":1,"z":2}}]"#), Some(true));
    assert_eq!(repeats(br#"{"a":1,"a":2}"#), Some(true));
    assert_eq!(bounded(br#"[{"a":1},{"a":2}]"#).unwrap()[1]["a"], 2);
    assert_eq!(repeats(b"{"), Some(false));
    assert_eq!(repeats(b""), Some(false));
    assert_eq!(repeats(nested(200).as_bytes()), Some(false));
}

#[test]
fn bytes_serde_json_does_not_read_are_refused() {
    assert!(bounded(nested(127).as_bytes()).is_ok());
    assert_eq!(repeats(nested(128).as_bytes()), Some(false));
    assert_eq!(repeats(nested(129).as_bytes()), Some(false));
    assert_eq!(repeats("\u{feff}{}".as_bytes()), Some(false));
    assert_eq!(repeats(b"1e999"), Some(false));
    assert_eq!(repeats(b"{} {}"), Some(false));
    assert_eq!(bounded(b" [1.5]\n").unwrap()[0], 1.5);
    assert_eq!(
        unique_bounded("\u{feff}[1]".as_bytes(), Mark::Passed),
        Ok(json!([1]))
    );
}

#[test]
fn bytes_that_are_no_utf_8_are_refused_at_the_first_that_is_none() {
    assert_eq!(repeats(b"\xff"), Some(false));
    assert!(matches!(
        bounded(b"[\"a\xff\"]"),
        Err(ReadError::Json(error)) if error.reason() == Kind::Unexpected && error.at() == 3
    ));
    // Nor where serde would pass the text over.
    assert!(unique_bounded::<IgnoredAny>(b"\"\xff\"", Mark::Refused).is_err());
}

#[test]
fn bytes_are_read_however_many_they_are() {
    // Longer than the bounded reader takes by default.
    let most = Limits::default().most_bytes();
    let long = format!("[\"{}\"]", "a".repeat(most));
    assert!(unique::<Value>(&long, Limits::default(), Mark::Refused).is_err());
    assert_eq!(
        bounded(long.as_bytes()).unwrap()[0].as_str().map(str::len),
        Some(most)
    );
}
