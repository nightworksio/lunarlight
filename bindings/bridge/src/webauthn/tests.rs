use serde_json::json;

use super::*;

/// A relying party with every default.
const CONFIGURATION: &str =
    r#"{"id":"example.test","name":"Example","origins":["https://example.test"]}"#;

fn registering(user: &str) -> String {
    format!(
        r#"{{"configuration":{},"now":{{"milliseconds":1800000000000}},"user":{user}}}"#,
        serde_json::to_string(CONFIGURATION).unwrap()
    )
}

#[test]
fn a_registration_is_begun_with_the_challenge_the_host_drew() {
    let request = registering(r#"{"id":[1,2,3],"name":"ada","display_name":"Ada"}"#);
    let begun: serde_json::Value =
        serde_json::from_str(&begin_registration(&request, &[7; 32]).unwrap()).unwrap();
    let options: serde_json::Value =
        serde_json::from_str(begun["options"].as_str().unwrap()).unwrap();
    assert_eq!(
        options["challenge"],
        "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc"
    );
    let kept = ceremony(begun["ceremony"].as_str().unwrap()).unwrap();
    assert_eq!(kept, begun["ceremony"].as_str().unwrap());
}

#[test]
fn what_cannot_be_begun_is_refused_by_its_kind() {
    let request = registering(r#"{"id":[1],"name":"ada","display_name":"Ada"}"#);
    assert_eq!(
        begin_registration(&request, &[7; 31]).unwrap_err().kind,
        "random"
    );
    let nobody = registering(r#"{"id":[],"name":"ada","display_name":"Ada"}"#);
    assert_eq!(
        begin_registration(&nobody, &[7; 32]).unwrap_err().kind,
        "user"
    );
    let unread = begin_authentication(
        r#"{"configuration":"{}","now":{"milliseconds":0},"more":1}"#,
        &[],
    );
    assert_eq!(unread.unwrap_err().kind, Failure::REQUEST);
    assert_eq!(configuration("{}").unwrap_err().kind, "configuration");
    assert_eq!(configuration(CONFIGURATION), Ok(()));
    assert_eq!(record("{}").unwrap_err().kind, "record");
}

#[test]
fn a_ceremony_is_begun_and_finished_at_an_instant_and_at_no_bare_count() {
    crate::testing::instants_alone(|now| {
        let asked = json!({ "configuration": CONFIGURATION, "now": now });
        begin_authentication(&asked.to_string(), &[0; 32])
    });
    crate::testing::instants_alone(|now| {
        let user = json!({ "id": [1], "name": "ada", "display_name": "Ada" });
        let asked = json!({ "configuration": CONFIGURATION, "now": now, "user": user });
        begin_registration(&asked.to_string(), &[0; 32])
    });
    crate::testing::instants_alone(|now| {
        let asked = json!({
            "configuration": CONFIGURATION, "ceremony": "", "response": "", "now": now,
        });
        finish_registration(&asked.to_string())
    });
    crate::testing::instants_alone(|now| {
        let asked = json!({
            "configuration": CONFIGURATION, "ceremony": "", "response": "", "record": "",
            "now": now,
        });
        finish_authentication(&asked.to_string())
    });
}
