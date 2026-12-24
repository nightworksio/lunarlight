//! A body read as JSON: each key once, within its depth, then as a type.

use super::*;

type Map = std::collections::BTreeMap<String, String>;

/// `depth` arrays, each in the one before it.
fn nested(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn json_is_read_with_each_key_once_and_within_its_depth() {
    let read: Map = json(br#"{"a":"1","b":"2"}"#).unwrap();
    assert_eq!(read.len(), 2);
    for body in [
        br#"{"a":"1","a":"2"}"#.as_slice(),
        b"{\"a\":\"\xff\"}",
        b"not json",
    ] {
        let refused = json::<Map>(body).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed);
    }
    let refused = json::<Vec<serde_json::Value>>(nested(129).as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn json_the_type_s_reader_does_not_read_is_malformed() {
    #[derive(Debug, serde::Deserialize)]
    struct Named {
        name: String,
    }
    // The bounded reader takes 128 arrays, and serde refuses the 128th.
    assert!(json::<serde_json::Value>(nested(127).as_bytes()).is_ok());
    let refused = json::<serde_json::Value>(nested(128).as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
    for body in [
        "\u{feff}{\"a\":\"1\"}",
        r#"{"a":1}"#,
        r#"[["a","1"]]"#,
        r#"{"a":"1"} {}"#,
        r#"{"a":{"b":"1","b":"2"}}"#,
        "",
    ] {
        let refused = json::<Map>(body.as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
    // A struct is read from an object alone.
    assert_eq!(json::<Named>(br#"{"name":"n"}"#).unwrap().name, "n");
    let refused = json::<Named>(br#"["n"]"#).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_body_is_read_whatever_its_length() {
    // Longer than the megabyte the bounded reader takes by default.
    let long = format!("{{\"a\":\"{}\"}}", "a".repeat(1024 * 1024));
    let read: Map = json(long.as_bytes()).unwrap();
    assert_eq!(read["a"].len(), 1024 * 1024);
}
