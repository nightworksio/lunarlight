use lunarlight_secret::{REDACTED, Secret};

use super::*;

/// A redactor of the rules that ship.
fn shipped() -> Redactor {
    Redactor::builder().build().unwrap()
}

/// `value` set as `key`, through a redactor of the rules that ship, its
/// texts kept to 64 bytes.
fn set(key: &str, value: impl Into<Value>) -> Value {
    Attribute::redacted(&shipped(), key.to_owned(), value.into(), 64).value
}

#[test]
fn a_value_no_rule_takes_is_kept_as_it_was_given() {
    assert_eq!(set("note.id", "7"), Value::Text("7".to_owned()));
    assert_eq!(set("note.read", true), Value::Bool(true));
    assert_eq!(set("note.size", 12_i64), Value::Int(12));
    assert_eq!(set("http.response.status_code", 200_u16), Value::Int(200));
    assert_eq!(set("note.weight", 0.5), Value::Double(0.5));
    assert!(matches!(set("note.weight", f64::NAN), Value::Double(nan) if nan.is_nan()));
    assert_eq!(
        set("note.weight", f64::INFINITY),
        Value::Double(f64::INFINITY)
    );
    assert_eq!(
        set("note.title", String::from("Milk")),
        Value::Text("Milk".to_owned())
    );
}

#[test]
fn a_credential_s_key_takes_its_value_whole_whatever_its_kind() {
    let marker = Value::Text(REDACTED.to_owned());
    assert_eq!(set("password", "swordfish"), marker);
    assert_eq!(set("password", 1234_i64), marker);
    assert_eq!(set("api_key", f64::NEG_INFINITY), marker);
    assert_eq!(set("token", false), marker);
}

#[test]
fn a_known_secret_is_taken_out_of_any_text() {
    let redactor = Redactor::builder()
        .known(vec![Secret::new("s3cr3t-value".to_owned())])
        .build()
        .unwrap();
    let kept = Attribute::redacted(
        &redactor,
        "note.title".to_owned(),
        "a s3cr3t-value b".into(),
        64,
    );
    assert_eq!(kept.value, Value::Text(format!("a {REDACTED} b")));
    assert_eq!(
        redacted_text(&redactor, "GET s3cr3t-value", 64),
        format!("GET {REDACTED}")
    );
    assert_eq!(format!("{kept:?}"), "note.title: Text");
}

#[test]
fn a_text_is_cut_at_the_edge_of_a_character() {
    assert_eq!(
        set("note.title", "a".repeat(70)),
        Value::Text("a".repeat(64))
    );
    let kept = Attribute::redacted(&shipped(), "t".to_owned(), "aé".into(), 2);
    assert_eq!(kept.value, Value::Text("a".to_owned()));
    assert_eq!(redacted_text(&shipped(), "abc", 2), "ab");
    assert_eq!(set("note.size", 1_i64), Value::Int(1));
}

#[test]
fn a_value_shows_its_kind_alone() {
    let shown: Vec<String> = [
        Value::from("hunter2"),
        Value::from(true),
        Value::from(1_i64),
        Value::from(1.5),
    ]
    .iter()
    .map(|value| format!("{value:?}"))
    .collect();
    assert_eq!(shown, ["Text", "Bool", "Int", "Double"]);
    assert_eq!(unfinite(f64::NAN), "NaN");
    assert_eq!(unfinite(f64::INFINITY), "Infinity");
    assert_eq!(unfinite(f64::NEG_INFINITY), "-Infinity");
}
