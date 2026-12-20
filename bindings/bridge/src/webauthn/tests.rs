use super::*;

/// A relying party with every default.
const CONFIGURATION: &str =
    r#"{"id":"example.test","name":"Example","origins":["https://example.test"]}"#;

fn registering(user: &str) -> String {
    format!(
        r#"{{"configuration":{},"now":1800000000000,"user":{user}}}"#,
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
    let unread = begin_authentication(r#"{"configuration":"{}","now":0,"more":1}"#, &[]);
    assert_eq!(unread.unwrap_err().kind, Failure::REQUEST);
    let never = r#"{"configuration":"{}","now":9223372036854775807}"#;
    assert_eq!(
        begin_authentication(never, &[]).unwrap_err().kind,
        "configuration"
    );
    assert_eq!(configuration("{}").unwrap_err().kind, "configuration");
    assert_eq!(configuration(CONFIGURATION), Ok(()));
    assert_eq!(record("{}").unwrap_err().kind, "record");
}

#[test]
fn a_moment_no_timestamp_holds_is_a_request_of_its_own() {
    let request = format!(
        r#"{{"configuration":{},"now":9223372036854775807}}"#,
        serde_json::to_string(CONFIGURATION).unwrap()
    );
    assert_eq!(
        begin_authentication(&request, &[0; 32]).unwrap_err().kind,
        Failure::REQUEST
    );
}
