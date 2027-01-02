use lunarlight_http::{Headers, Method};
use lunarlight_said::Says;
use lunarlight_secret::SecretText;
use serde_json::json;

use super::*;
use crate::{Credentials, Signer};

const ARN: &str = "arn:aws:secretsmanager:eu-west-1:111122223333:secret:app-Ab12Cd";

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn read(body: &serde_json::Value) -> Result<SecretValue, SecretsError> {
    SecretValue::read(answer(200, &body.to_string()))
}

fn held(secret: &str) -> Result<BTreeMap<String, String>, SecretsError> {
    let value = read(&json!({ "ARN": ARN, "Name": "app", "SecretString": secret }))?;
    let values = value.values()?;
    for (name, held) in &values {
        assert_eq!(held.name(), Some(name.as_str()));
    }
    Ok(values
        .into_iter()
        .map(|(name, held)| (name, held.expose().clone()))
        .collect())
}

#[test]
fn a_request_asks_for_a_secret_and_its_version_as_compact_json() {
    let asked = GetSecretValue::new(ARN).unwrap();
    assert_eq!(asked.secret_id(), ARN);
    assert_eq!(asked.version_id(), None);
    assert_eq!(asked.version_stage(), None);
    assert_eq!(asked.body(), format!(r#"{{"SecretId":"{ARN}"}}"#));
    let version = "EXAMPLE1-90ab-cdef-fedc-ba987SECRET1";
    let versioned = asked
        .with_version_id(version)
        .unwrap()
        .with_version_stage("AWSPREVIOUS")
        .unwrap();
    assert_eq!(versioned.version_id(), Some(version));
    assert_eq!(versioned.version_stage(), Some("AWSPREVIOUS"));
    assert_eq!(
        versioned.body(),
        format!(r#"{{"SecretId":"{ARN}","VersionId":"{version}","VersionStage":"AWSPREVIOUS"}}"#)
    );
    let quoted = GetSecretValue::new("a \"name\"").unwrap();
    assert_eq!(quoted.body(), r#"{"SecretId":"a \"name\""}"#);
}

#[test]
fn a_request_is_a_post_of_the_json_api_that_may_be_sent_again() {
    let endpoint = Endpoint::regional(SERVICE, "eu-west-1").unwrap();
    let request = GetSecretValue::new("app").unwrap().request(&endpoint);
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://secretsmanager.eu-west-1.amazonaws.com/"
    );
    let headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .collect();
    assert_eq!(
        headers,
        [
            (
                "Content-Type".to_owned(),
                JsonVersion::V1_1.media_type().to_owned()
            ),
            ("X-Amz-Target".to_owned(), GET_SECRET_VALUE.to_owned()),
        ]
    );
    assert_eq!(request.body, br#"{"SecretId":"app"}"#);
    assert!(request.sealed);
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(request.repeats());
}

#[test]
fn a_request_is_signed_as_any_other() {
    let endpoint = Endpoint::regional(SERVICE, "eu-west-1").unwrap();
    let credentials = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
    let signer = Signer::new(credentials, "eu-west-1", SERVICE).unwrap();
    let now = "2026-12-10T12:00:00Z".parse().unwrap();
    let request = GetSecretValue::new("app").unwrap().request(&endpoint);
    let signature = signer.signature(&request, now).unwrap();
    assert!(
        signature
            .canonical_request()
            .expose()
            .contains("x-amz-target:secretsmanager.GetSecretValue\n"),
    );
    let sent = signer.sign(request, now).unwrap();
    assert!(sent.headers.get("Authorization").is_some());
}

#[test]
fn an_id_a_version_or_a_stage_is_of_the_length_secrets_manager_takes() {
    let asked = |id: &str| GetSecretValue::new(id).map(|_| ()).map_err(|e| e.kind());
    assert_eq!(asked(""), Err("bad_request"));
    assert_eq!(asked(&"a".repeat(2048)), Ok(()));
    assert_eq!(asked(&"é".repeat(2048)), Ok(()));
    assert_eq!(asked(&"a".repeat(2049)), Err("bad_request"));
    let version = |id: &str| {
        let asked = GetSecretValue::new("app").unwrap();
        asked
            .with_version_id(id)
            .map(|_| ())
            .map_err(|e| e.reason())
    };
    assert_eq!(version(&"a".repeat(31)), Err(SecretsKind::Asked));
    assert_eq!(version(&"a".repeat(32)), Ok(()));
    assert_eq!(version(&"a".repeat(64)), Ok(()));
    assert_eq!(version(&"a".repeat(65)), Err(SecretsKind::Asked));
    let stage = |stage: &str| {
        let asked = GetSecretValue::new("app").unwrap();
        asked
            .with_version_stage(stage)
            .map(|_| ())
            .map_err(|e| e.reason())
    };
    assert_eq!(stage(""), Err(SecretsKind::Asked));
    assert_eq!(stage(&"a".repeat(256)), Ok(()));
    assert_eq!(stage(&"a".repeat(257)), Err(SecretsKind::Asked));
}

#[test]
fn the_documented_answer_is_read_with_its_value_a_secret() {
    let body = json!({
        "ARN": "arn:aws:secretsmanager:us-west-2:123456789012:secret:MyTestDatabaseSecret-a1b2c3",
        "CreatedDate": 1.523_477_145_713E9,
        "Name": "MyTestDatabaseSecret",
        "SecretString": "{\n  \"username\":\"david\",\n  \"password\":\"EXAMPLE-PASSWORD\"\n}\n",
        "VersionId": "EXAMPLE1-90ab-cdef-fedc-ba987SECRET1",
        "VersionStages": ["AWSPREVIOUS"],
    });
    let value = read(&body).unwrap();
    assert_eq!(
        value.arn(),
        Some("arn:aws:secretsmanager:us-west-2:123456789012:secret:MyTestDatabaseSecret-a1b2c3")
    );
    assert_eq!(value.name(), Some("MyTestDatabaseSecret"));
    assert_eq!(
        value.version_id(),
        Some("EXAMPLE1-90ab-cdef-fedc-ba987SECRET1")
    );
    assert_eq!(value.version_stages(), ["AWSPREVIOUS"]);
    assert_eq!(value.binary(), None);
    let text = value.text().unwrap();
    assert_eq!(text.name(), Some("MyTestDatabaseSecret"));
    assert!(text.expose().contains("EXAMPLE-PASSWORD"));
    let values = value.values().unwrap();
    assert_eq!(values["username"].expose(), "david");
    assert_eq!(values["password"].expose(), "EXAMPLE-PASSWORD");
    assert_eq!(values["password"].name(), Some("password"));
    let shown = format!("{value:?}");
    assert!(!shown.contains("EXAMPLE-PASSWORD"), "{shown}");
    assert!(!format!("{values:?}").contains("david"));
}

#[test]
fn a_binary_secret_is_read_from_its_base64() {
    let value = read(&json!({ "Name": "key", "SecretBinary": "/wABAg==" })).unwrap();
    let binary = value.binary().unwrap();
    assert_eq!(binary.expose(), &[0xff, 0x00, 0x01, 0x02]);
    assert_eq!(binary.name(), Some("key"));
    assert_eq!(value.text(), None);
    assert_eq!(value.values().unwrap_err().reason(), SecretsKind::NotObject);
    assert_eq!(value.arn(), None);
    assert_eq!(value.version_stages(), [] as [String; 0]);
    let nameless = read(&json!({ "SecretBinary": "aHVudGVyMg==" })).unwrap();
    assert_eq!(nameless.binary().unwrap().name(), None);
    let nameless = read(&json!({ "SecretString": "hunter2" })).unwrap();
    assert_eq!(nameless.text().unwrap().name(), None);
    assert_eq!(nameless.text().unwrap().expose(), "hunter2");
    assert!(!format!("{nameless:?}").contains("hunter2"));
}

#[test]
fn a_secret_holds_an_object_of_values_and_its_refusal_names_no_value() {
    assert_eq!(
        held(r#"{"TOKEN":"hunter2"}"#),
        Ok(BTreeMap::from([("TOKEN".to_owned(), "hunter2".to_owned())]))
    );
    for secret in ["hunter2", "[]", "\"text\"", "{", r#"{"A":"1","A":"2"}"#, ""] {
        let refused = held(secret).unwrap_err();
        assert_eq!(refused.reason(), SecretsKind::NotObject, "{secret}");
        assert_eq!(refused.kind(), "not_an_object");
        assert_eq!(
            refused.to_string(),
            "the secret holds no JSON object of names and their values, each named once"
        );
    }
    for (secret, name) in [
        (r#"{"TOKEN":"hunter2","NULL":null}"#, "NULL"),
        (r#"{"LIST":["hunter2"]}"#, "LIST"),
        (r#"{"A":"1","NESTED":{"B":"hunter2"},"C":[]}"#, "NESTED"),
    ] {
        let refused = held(secret).unwrap_err();
        assert_eq!(refused.reason(), SecretsKind::NotText, "{secret}");
        assert_eq!(refused.name(), Some(name));
        let said = refused.to_string();
        assert_eq!(
            said,
            format!(
                "the secret holds {name} as something other than text, a number, true or false"
            )
        );
        assert!(!said.contains("hunter2"));
        assert_eq!(
            Says::said(&refused).json(),
            r#"{"id":"aws.secrets.not_text","arguments":{"name":null}}"#
        );
    }
}

#[test]
fn a_number_or_a_truth_is_held_as_its_json_text() {
    let documented = r#"{"engine":"postgres","host":"db.example.com","username":"app","password":"p","dbname":"app","port":5432,"ssl":true,"ratio":1.50,"off":false,"escaped":"a\"bé"}"#;
    let values = held(documented).unwrap();
    assert_eq!(values["port"], "5432");
    assert_eq!(values["ssl"], "true");
    assert_eq!(values["off"], "false");
    assert_eq!(values["ratio"], "1.50");
    assert_eq!(values["escaped"], "a\"bé");
    assert_eq!(values.len(), 10);
    assert_eq!(held("{}"), Ok(BTreeMap::new()));
    assert_eq!(
        held(r#"{"":"empty name","E":""}"#).unwrap()[""],
        "empty name"
    );
}

#[test]
fn an_answer_that_is_not_a_secret_s_value_is_malformed() {
    for body in [
        "not json".to_owned(),
        "[]".to_owned(),
        "{}".to_owned(),
        json!({ "ARN": ARN }).to_string(),
        json!({ "SecretString": 7 }).to_string(),
        json!({ "SecretBinary": "not base64!" }).to_string(),
        json!({ "SecretBinary": ["AA=="] }).to_string(),
        json!({ "SecretString": "a", "Name": 1 }).to_string(),
        json!({ "SecretString": "a", "ARN": false }).to_string(),
        json!({ "SecretString": "a", "VersionId": {} }).to_string(),
        json!({ "SecretString": "a", "VersionStages": "AWSCURRENT" }).to_string(),
        json!({ "SecretString": "a", "VersionStages": [1] }).to_string(),
        r#"{"SecretString":"a","SecretString":"b"}"#.to_owned(),
        r#"{"SecretString":"a","VersionStages":[{"x":1,"x":2}]}"#.to_owned(),
    ] {
        let refused = SecretValue::read(answer(200, &body)).unwrap_err();
        assert_eq!(refused.reason(), SecretsKind::Malformed, "{body}");
        assert_eq!(refused.kind(), "malformed");
        assert_eq!(refused.status(), None);
        assert_eq!(
            refused.to_string(),
            "Secrets Manager's answer is not a secret's value as it writes one"
        );
    }
    let invalid = SecretValue::read(Response::new(200, Headers::new(), vec![0xff, b'{']));
    assert_eq!(invalid.unwrap_err().reason(), SecretsKind::Malformed);
}

#[test]
fn a_member_left_null_is_left_out() {
    let value = read(&json!({
        "ARN": null,
        "Name": null,
        "SecretString": "s",
        "SecretBinary": null,
        "VersionId": null,
        "VersionStages": null,
    }))
    .unwrap();
    assert_eq!(value.arn(), None);
    assert_eq!(value.name(), None);
    assert_eq!(value.binary(), None);
    assert_eq!(value.version_id(), None);
    assert_eq!(value.version_stages(), [] as [String; 0]);
    let refused = read(&json!({ "SecretString": null, "SecretBinary": null }));
    assert_eq!(refused.unwrap_err().reason(), SecretsKind::Malformed);
}

#[test]
fn an_answer_longer_than_is_read_is_too_long() {
    let long = format!(r#"{{"SecretString":"{}"}}"#, "a".repeat(MOST_ANSWER_BYTES));
    let refused = SecretValue::read(answer(200, &long)).unwrap_err();
    assert_eq!(refused.reason(), SecretsKind::TooLong);
    assert_eq!(refused.kind(), "too_long");
    assert_eq!(refused.most(), Some(MOST_ANSWER_BYTES));
    assert_eq!(
        refused.to_string(),
        format!(
            "Secrets Manager's answer is longer than is read, which is {MOST_ANSWER_BYTES} bytes"
        )
    );
    // A body dropped below this crate's own limit names the one that held.
    let dropped = answer(200, r#"{"SecretString":"a"}"#).within(1);
    let refused = SecretValue::read(dropped).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.most()),
        (SecretsKind::TooLong, Some(1))
    );
    assert_eq!(
        refused.to_string(),
        "Secrets Manager's answer is longer than is read, which is 1 byte"
    );
    // One dropped by a client that reads more than this crate does names
    // this crate's limit.
    let mut wide = answer(200, "");
    wide.body = None;
    let refused = SecretValue::read(wide).unwrap_err();
    assert_eq!(refused.most(), Some(MOST_ANSWER_BYTES));
    let refusal = SecretValue::read(answer(404, "{}")).unwrap_err();
    assert_eq!(refusal.most(), None);
    let filler = MOST_ANSWER_BYTES - r#"{"SecretString":""}"#.len();
    let whole = format!(r#"{{"SecretString":"{}"}}"#, "a".repeat(filler));
    assert_eq!(whole.len(), MOST_ANSWER_BYTES);
    assert!(SecretValue::read(answer(200, &whole)).is_ok());
}

#[test]
fn the_largest_secret_escaped_at_worst_is_read() {
    // A secret holds at most 65,536 bytes, and a control character is
    // written in six.
    let escaped = "\\u0001".repeat(65_536);
    let body = format!(r#"{{"Name":"n","SecretString":"{escaped}"}}"#);
    let value = SecretValue::read(answer(200, &body)).unwrap();
    assert_eq!(value.text().unwrap().expose().len(), 65_536);
}

#[test]
fn a_refusal_is_named_by_its_type_and_says_what_it_said_withheld() {
    let refused = |status: u16, body: &str| SecretValue::read(answer(status, body)).unwrap_err();
    let error = refused(
        400,
        r#"{"__type":"com.amazonaws.secretsmanager#ResourceNotFoundException","message":"Secrets Manager can't find the specified secret."}"#,
    );
    assert_eq!(error.reason(), SecretsKind::Refused);
    assert_eq!(error.kind(), "refused");
    assert_eq!(error.status(), Some(400));
    assert_eq!(error.code(), Some("ResourceNotFoundException"));
    assert_eq!(
        error.said().map(Quoted::as_str),
        Some("Secrets Manager can't find the specified secret.")
    );
    assert_eq!(
        error.to_string(),
        "Secrets Manager answered 400, ResourceNotFoundException: Secrets Manager can't find the specified secret."
    );
    let error = refused(400, r#"{"__type":"AccessDeniedException","Message":"m"}"#);
    assert_eq!(error.code(), Some("AccessDeniedException"));
    assert_eq!(error.said().map(Quoted::as_str), Some("m"));
    let error = refused(500, "");
    assert_eq!((error.code(), error.said()), (None, None));
    assert_eq!(error.to_string(), "Secrets Manager answered 500");
    assert_eq!(
        Says::said(&error).json(),
        concat!(
            r#"{"id":"aws.part.status","arguments":{"what":"#,
            r#"{"id":"aws.secrets.refused","arguments":{}},"status":500}}"#
        )
    );
    let error = refused(503, "<html>busy</html>");
    assert_eq!(error.code(), None);
    assert_eq!(error.said().map(Quoted::as_str), Some("<html>busy</html>"));
    assert_eq!(
        error.to_string(),
        "Secrets Manager answered 503: <html>busy</html>"
    );
    for kind in ["", "a token", "x#", "#", "Ünicode", &"A".repeat(65)] {
        let body = json!({ "__type": kind }).to_string();
        assert_eq!(refused(400, &body).code(), None, "{kind}");
    }
    assert_eq!(
        refused(400, &json!({ "__type": "A".repeat(64) }).to_string()).code(),
        Some("A".repeat(64).as_str())
    );
    assert_eq!(refused(400, r#"{"__type":7,"message":7}"#).said(), None);
    let dropped = answer(403, r#"{"__type":"AccessDeniedException"}"#).within(1);
    let error = SecretValue::read(dropped).unwrap_err();
    assert_eq!((error.status(), error.code()), (Some(403), None));
}

#[test]
fn a_refusal_is_named_by_its_header_before_its_body() {
    let mut headers = Headers::new();
    headers.add(
        "X-Amzn-ErrorType",
        SecretText::plain("ThrottlingException:http://internal.amazon.com/"),
    );
    let body = r#"{"__type":"AccessDeniedException","message":"m"}"#;
    let error = SecretValue::read(Response::new(400, headers.clone(), body)).unwrap_err();
    assert_eq!(error.code(), Some("ThrottlingException"));
    assert_eq!(error.said().map(Quoted::as_str), Some("m"));
    let error = SecretValue::read(Response::new(400, headers, "")).unwrap_err();
    assert_eq!(
        (error.status(), error.code(), error.said()),
        (Some(400), Some("ThrottlingException"), None)
    );
}

#[test]
fn a_credential_a_refusal_repeats_is_withheld_and_its_words_are_cut() {
    let token = "FQoGZXIvYXdzEJr0123456789";
    let body = json!({
        "__type": "UnrecognizedClientException",
        "message": format!("The request was refused: X-Amz-Security-Token: {token}. {}", "x".repeat(400)),
    });
    let error = SecretValue::read(answer(403, &body.to_string())).unwrap_err();
    let said = error.said().unwrap().as_str();
    assert!(!said.contains(token), "{said}");
    assert!(said.chars().count() <= MOST_SAID + 16, "{said}");
    assert!(!error.to_string().contains(token));
    assert!(!format!("{error:?}").contains(token));
    let page = format!("password=hunter2&{}", "y".repeat(8000));
    let error = SecretValue::read(answer(502, &page)).unwrap_err();
    assert!(!error.to_string().contains("hunter2"), "{error}");
}

#[test]
fn each_kind_has_its_name() {
    for (kind, name) in [
        (SecretsKind::Asked, "bad_request"),
        (SecretsKind::Refused, "refused"),
        (SecretsKind::TooLong, "too_long"),
        (SecretsKind::Malformed, "malformed"),
        (SecretsKind::NotObject, "not_an_object"),
        (SecretsKind::NotText, "not_text"),
    ] {
        assert_eq!(kind.name(), name);
    }
    assert_eq!(
        GetSecretValue::new("").unwrap_err().to_string(),
        "the secret is asked for with an id, a version or a stage of a length Secrets Manager does not take"
    );
    let error = SecretsError::new(SecretsKind::Refused);
    assert_eq!(error.to_string(), "Secrets Manager answered");
    assert_eq!(error.name(), None);
}
