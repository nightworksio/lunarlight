use serde_json::{Value, json};

use super::*;
use crate::testing::shown;

fn answered(written: &str) -> Value {
    serde_json::from_str(written).unwrap()
}

#[test]
fn an_id_is_drawn_from_the_bytes_handed_and_keyed_by_its_hash() {
    let answer = draw(&[0; 32]).unwrap();
    assert_eq!(answered(answer.json())["id"], json!({ "secret": 0 }));
    assert_eq!(answer.secrets().len(), 1);
    let drawn = shown(&answer);
    let id = drawn["id"].as_str().unwrap();
    assert_eq!(id, "A".repeat(43));
    let secret = Secret::new(id.as_bytes(), None);
    let keyed = key(r#"{ "presented": { "secret": 0 } }"#, &[&secret]).unwrap();
    assert_eq!(answered(&keyed)["key"], drawn["key"]);
    assert_eq!(draw(&[0; 31]).unwrap_err().kind, "unrandom");
}

#[test]
fn a_key_is_named_one_way_or_the_other() {
    let secret = Secret::new(b"id", None);
    for neither in ["{}", r#"{ "presented": { "secret": 0 }, "written": "x" }"#] {
        assert_eq!(key(neither, &[&secret]).unwrap_err().kind, "request");
    }
    assert_eq!(
        key(r#"{ "presented": { "secret": 1 } }"#, &[&secret])
            .unwrap_err()
            .kind,
        "request"
    );
    assert_eq!(
        key(r#"{ "written": "sha256:" }"#, &[]).unwrap_err().kind,
        "bad_key"
    );
}

#[test]
fn a_form_token_is_compared_as_the_secrets_handed() {
    let expected = Secret::new(b"token", None);
    let other = Secret::new(b"other", None);
    let request = |presented: &str| {
        format!(
            r#"{{ "origins": ["https://notes.example"], "method": "POST", "site": null, "origin": null, "form": {{ "expected": {{ "secret": 0 }}, "presented": {presented} }} }}"#
        )
    };
    let held = check(&request(r#"{ "secret": 0 }"#), &[&expected]).unwrap();
    assert_eq!(answered(&held), json!({ "sent": "unsaid" }));
    let refused = check(&request(r#"{ "secret": 1 }"#), &[&expected, &other]).unwrap_err();
    assert_eq!(refused.kind, "form_token");
    assert_eq!(
        check(&request("null"), &[&expected]).unwrap_err().kind,
        "form_token"
    );
}
