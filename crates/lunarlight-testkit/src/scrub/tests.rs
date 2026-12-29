use serde_json::json;

use super::*;

#[test]
fn a_credential_and_a_known_value_are_taken_out_and_nothing_else() {
    let scrub = FakeScrub::knowing("hunter2");
    assert_eq!(
        Scrub::text(&scrub, "token hunter2 and password=swordfish here"),
        "token [REDACTED] and password=[REDACTED] here"
    );
    assert_eq!(
        FakeScrub::shipped().text("password=x"),
        "password=[REDACTED]"
    );
    assert!(matches!(scrub.text("plain"), Cow::Borrowed("plain")));
    let mut value = json!({
        "password": 7,
        "nested": [{ "token": true }, "hunter2", 1],
        "user": "ada",
    });
    Scrub::value(&scrub, &mut value);
    assert_eq!(
        value,
        json!({
            "password": "[REDACTED]",
            "nested": [{ "token": "[REDACTED]" }, "[REDACTED]", 1],
            "user": "ada",
        })
    );
    assert_eq!(format!("{scrub:?}"), "FakeScrub { known: 1 }");
}

#[test]
fn every_password_is_taken_out_and_a_key_in_any_case() {
    let scrub = FakeScrub::shipped();
    assert_eq!(
        scrub.text("password=a x password=b y password=c"),
        "password=[REDACTED] x password=[REDACTED] y password=[REDACTED]"
    );
    let mut value = json!({ "Authorization": "Bearer x", "PASSWORD": 1, "Tokens": 2 });
    Scrub::value(&scrub, &mut value);
    assert_eq!(
        value,
        json!({ "Authorization": "[REDACTED]", "PASSWORD": "[REDACTED]", "Tokens": 2 })
    );
}
