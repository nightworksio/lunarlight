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

#[test]
fn a_session_stands_by_the_whole_second_of_each_instant() {
    let stands = |created: i64, seen: i64, now: i64| {
        let at = |milliseconds: i64| json!({ "milliseconds": milliseconds });
        let judged = json!({
            "created": at(created), "seen": at(seen), "now": at(now), "idle": 10, "absolute": 20,
        });
        answered(&standing(&judged.to_string()).unwrap())
    };
    let live = json!({ "standing": "live", "left": 20 });
    assert_eq!(stands(1000, 1000, 1000), live);
    assert_eq!(stands(1999, 1999, 1000), live);
    assert_eq!(stands(1000, 1000, 1999), live);
    let idle = json!({ "standing": "idle", "left": 10 });
    assert_eq!(stands(1999, 1999, 11_000), idle);
    // Half a second before 1970 is in the last second before it.
    assert_eq!(stands(-500, -500, 9000), idle);
    assert_eq!(stands(-500, 8000, 18_999)["left"], 1);
}

#[test]
fn a_session_is_judged_by_instants_and_by_no_bare_count() {
    for member in ["created", "seen", "now"] {
        let judged = |given: &Value| {
            let at = json!({ "milliseconds": 0 });
            let mut judged = json!({ "created": at, "seen": at, "now": at });
            judged[member] = given.clone();
            standing(&judged.to_string())
        };
        crate::testing::instants_alone(judged);
    }
}
