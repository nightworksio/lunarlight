use std::collections::BTreeMap;

use lunarlight_files::{Below, Files as _};
use lunarlight_http::{Headers, Method, Response};
use lunarlight_rand::Undrawn;
use lunarlight_store::Kv as _;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};

use super::*;
use crate::testing::{answer, clock};

/// What Lambda sets, with `more` beside it.
fn vars(more: &[(&str, &str)]) -> BTreeMap<String, String> {
    let set = [
        ("AWS_REGION", "eu-west-1"),
        ("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
        (
            "AWS_SECRET_ACCESS_KEY",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
        ),
        ("AWS_SESSION_TOKEN", "a-session-token"),
    ];
    set.iter()
        .chain(more)
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

/// The host `vars` describe, over `http`, which the test keeps and ends.
fn hosted(
    vars: &BTreeMap<String, String>,
    http: &Arc<ScriptedHttp>,
) -> Result<Host<Arc<ScriptedHttp>, StoppedClock, Undrawn>, NotALambda> {
    let vars = |name: &str| vars.get(name).cloned();
    Host::from_vars(vars, Arc::clone(http), clock(), Undrawn)
}

/// A client that is sent nothing.
fn unsent() -> Arc<ScriptedHttp> {
    Arc::new(ScriptedHttp::default())
}

#[test]
fn the_host_reads_what_lambda_sets_and_shows_none_of_its_secrets() {
    let http = unsent();
    let host = hosted(&vars(&[]), &http).unwrap();
    assert_eq!(host.region(), "eu-west-1");
    let shown = format!("{host:?}");
    assert!(shown.contains("eu-west-1"), "{shown}");
    for secret in ["AKIDEXAMPLE", "EXAMPLEKEY", "a-session-token"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert_eq!(
        host.credentials
            .session_token
            .as_ref()
            .map(|token| token.expose().as_str()),
        Some("a-session-token")
    );
    let unexpiring = vars(&[("AWS_SESSION_TOKEN", "")]);
    let host = hosted(&unexpiring, &http).unwrap();
    assert!(host.credentials.session_token.is_none());
    http.finish().unwrap();
}

#[test]
fn the_host_shows_each_endpoint_without_the_login_in_it() {
    let http = unsent();
    let named = vars(&[
        (
            "AWS_ENDPOINT_URL_DYNAMODB",
            "http://user:dynamo-pass@localhost:8000",
        ),
        (
            "AWS_ENDPOINT_URL_SQS",
            "http://user:queue-pass@localhost:9324/",
        ),
        ("AWS_ENDPOINT_URL_S3", "https://user:pass@minio.local"),
    ]);
    let shown = format!("{:?}", hosted(&named, &http).unwrap());
    assert!(
        !shown.contains("pass") && !shown.contains("user"),
        "{shown}"
    );
    for origin in [
        "http://localhost:8000",
        "http://localhost:9324",
        "https://minio.local",
    ] {
        assert!(shown.contains(&format!("\"{origin}\"")), "{shown}");
    }
    http.finish().unwrap();
}

#[test]
fn a_variable_lambda_sets_that_is_missing_is_named() {
    let http = unsent();
    for name in ["AWS_REGION", "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY"] {
        let mut set = vars(&[]);
        set.remove(name);
        assert_eq!(hosted(&set, &http).unwrap_err(), NotALambda(name), "{name}");
        set.insert(name.to_owned(), String::new());
        let unset = hosted(&set, &http).unwrap_err();
        assert_eq!(unset.variable(), name);
        assert_eq!(unset.kind(), "unset");
        assert_eq!(unset.to_string(), format!("the variable {name} is not set"));
    }
    // The region is read as the SDKs read it, from `AWS_DEFAULT_REGION`
    // where `AWS_REGION` names none.
    let mut set = vars(&[]);
    set.insert("AWS_REGION".to_owned(), String::new());
    set.insert("AWS_DEFAULT_REGION".to_owned(), "eu-central-1".to_owned());
    let host = hosted(&set, &http).unwrap();
    assert!(format!("{host:?}").contains(r#"region: "eu-central-1""#));
    http.finish().unwrap();
}

#[test]
fn the_store_is_a_dynamodb_table_in_the_functions_region() {
    let http = Arc::new(ScriptedHttp::default().answering(
        Method::Post,
        "https://dynamodb.eu-west-1.amazonaws.com/",
        answer("{}"),
    ));
    let host = hosted(&vars(&[]), &http).unwrap();
    let store = host.one_region_or_mrsc("notes").unwrap();
    let found = answered(store.get(&["a".to_owned()])).unwrap().unwrap();
    assert!(found.is_none());
    let sent = host.http().sent();
    let request = sent.first().unwrap();
    let target = request.headers.get("X-Amz-Target").unwrap();
    assert_eq!(target.expose().as_str(), "DynamoDB_20120810.GetItem");
    assert!(String::from_utf8_lossy(&request.body).contains(r#""TableName":"notes""#));
    host.http().finish().unwrap();
}

#[test]
fn the_files_are_in_an_s3_bucket_in_the_functions_region() {
    let kept = "https://s3.eu-west-1.amazonaws.com/notes/state/kept.json";
    let http = Arc::new(ScriptedHttp::default().answering(
        Method::Get,
        kept,
        Response::new(200, Headers::new(), "{}"),
    ));
    let host = hosted(&vars(&[]), &http).unwrap();
    let files = host.files("notes").unwrap();
    let path = Below::new("state/kept.json").unwrap();
    let read = answered(files.read(&path, 2)).unwrap().unwrap();
    assert_eq!(read, Some(b"{}".to_vec()));
    let sent = host.http().sent();
    let token = sent[0].headers.get("X-Amz-Security-Token").unwrap();
    assert_eq!(token.expose().as_str(), "a-session-token");
    host.http().finish().unwrap();
    let misnamed = host.files("Not a bucket").map(drop);
    assert_eq!(misnamed.unwrap_err().kind(), "refused");
}

#[test]
fn each_service_is_reached_where_a_variable_names_it() {
    let named = vars(&[
        ("AWS_ENDPOINT_URL_DYNAMODB", "http://localhost:8000"),
        ("AWS_ENDPOINT_URL", "http://localhost:4566"),
        ("AWS_ENDPOINT_URL_S3", "http://localhost:9000"),
    ]);
    let http = unsent();
    let host = hosted(&named, &http).unwrap();
    assert_eq!(host.dynamodb.as_deref(), Some("http://localhost:8000"));
    assert_eq!(host.sqs.as_deref(), Some("http://localhost:4566"));
    assert_eq!(host.s3.as_deref(), Some("http://localhost:9000"));
    assert!(host.files("notes").is_ok());
    let shown = format!("{:?}", host.sqs().unwrap());
    assert!(shown.contains("http://localhost:4566"), "{shown}");
    assert!(host.one_region_or_mrsc("notes").is_ok());
    let elsewhere = hosted(&vars(&[("AWS_REGION", "not a region")]), &http).unwrap();
    let store = elsewhere.one_region_or_mrsc("notes").map(drop);
    assert_eq!(store.unwrap_err().kind(), "refused");
    let queues = elsewhere.sqs().map(drop);
    assert_eq!(queues.unwrap_err().kind(), "bad_name");
    let files = elsewhere.files("notes").map(drop);
    assert_eq!(files.unwrap_err().kind(), "refused");
    http.finish().unwrap();
}

#[test]
fn the_ports_share_one_client_one_clock_and_one_source() {
    let http = unsent();
    let host = hosted(&vars(&[]), &http).unwrap();
    assert!(Arc::ptr_eq(&host.http(), &host.http()));
    assert!(Arc::ptr_eq(&host.clock(), &host.clock()));
    assert!(Arc::ptr_eq(&host.random(), &host.random()));
    assert_eq!(format!("{:?}", host.log()), "LogLines { form: Json, .. }");
    let mail = lunarlight_queue::QueueName::new("mail").unwrap();
    assert_eq!(host.sqs().unwrap().name(&mail), "mail");
    http.finish().unwrap();
}
