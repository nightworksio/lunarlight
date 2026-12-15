use lunarlight_secret::{REDACTED, Secret};
use lunarlight_trace::{Attribute, Value};

use super::*;

#[test]
fn an_attribute_passes_through_a_redactor_as_a_member_of_an_object() {
    let redactor = Redactor::builder()
        .known(vec![Secret::new("s3cr3t-value".to_owned())])
        .build()
        .unwrap();
    let whole = Attribute::scrubbed(&redactor, "password", 1234_i64, 64);
    assert_eq!(whole.value(), &Value::Text(REDACTED.to_owned()));
    let known = Attribute::scrubbed(&redactor, "note.title", "a s3cr3t-value b", 64);
    assert_eq!(known.value(), &Value::Text(format!("a {REDACTED} b")));
    let kept = Attribute::scrubbed(&redactor, "note.size", 12_i64, 64);
    assert_eq!(kept.value(), &Value::Int(12));
    assert_eq!(
        Scrub::text(&redactor, "GET s3cr3t-value"),
        format!("GET {REDACTED}")
    );
}

#[test]
fn a_value_past_what_a_redactor_reads_is_its_marker() {
    let redactor = Redactor::builder().build().unwrap();
    let mut deep = serde_json::json!([]);
    for _ in 0..=crate::MOST_VALUES {
        deep.as_array_mut().unwrap().push(serde_json::json!(1));
    }
    Scrub::value(&redactor, &mut deep);
    assert_eq!(deep, serde_json::json!(REDACTED));
}
