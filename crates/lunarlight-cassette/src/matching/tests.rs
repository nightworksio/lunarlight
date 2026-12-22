use lunarlight_http::{Credential, Method};
use lunarlight_secret::Secret;

use super::*;
use crate::body::OmittedKind;
use crate::testing::{asked, headers};

const URL: &str = "https://api.example/";

fn get() -> Request {
    Request::new(Method::Get, URL.into())
}

/// The right token is asked for by name, where the test has tokens with names.
#[test]
fn a_named_secret_is_matched_by_its_name() {
    let mut recorded = asked(URL);
    recorded.headers = headers(&["Authorization: Bearer [REDACTED:READER]"]);
    let matching = Matching::default().header("authorization");
    for (secret, matches) in [
        (Secret::named("READER", "a"), true),
        (Secret::named("WRITER", "a"), false),
        (Secret::new("a"), true),
    ] {
        let token = Credential::new(secret).unwrap();
        assert_eq!(matching.matches(&recorded, &get().bearer(&token)), matches);
    }
    let mut recorded = asked(&format!("{URL}bot[REDACTED:READER]"));
    for (name, matches) in [("READER", true), ("WRITER", false)] {
        let url = SecretText::plain(format!("{URL}bot")).and_secret(Secret::named(name, "a"));
        let request = Request::new(Method::Get, url);
        assert_eq!(Matching::default().matches(&recorded, &request), matches);
    }
    URL.clone_into(&mut recorded.url);
    assert!(Matching::default().matches(&recorded, &get()));
}

/// An AWS signature is named in every signed request, and the key id only
/// where the test named its credentials.
#[test]
fn a_name_the_request_has_no_secret_of_is_matched_by_it_alone() {
    let mut recorded = asked(URL);
    recorded.headers = headers(&[
        "Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20270115/\
         us-east-1/s3/aws4_request, SignedHeaders=host, Signature=[REDACTED:X-Amz-Signature]",
    ]);
    let signed = |key: Secret<String>| {
        let value = SecretText::plain("AWS4-HMAC-SHA256 Credential=")
            .and_secret(key)
            .and("/20270115/us-east-1/s3/aws4_request, SignedHeaders=host, Signature=")
            .and_secret(Secret::named("X-Amz-Signature", "0f".repeat(32)));
        get().header("Authorization", value)
    };
    let matching = Matching::default().header("authorization");
    for (key, matches) in [
        (Secret::new("AKID".to_owned()), true),
        (Secret::named("AWS_ACCESS_KEY_ID", "AKID"), true),
        (Secret::named("OTHER_KEY_ID", "AKID"), false),
    ] {
        assert_eq!(matching.matches(&recorded, &signed(key)), matches);
    }
    // A recording made without names says nothing of them.
    recorded.headers = headers(&[
        "Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED]/20270115/us-east-1/s3/\
         aws4_request, SignedHeaders=host, Signature=[REDACTED]",
    ]);
    let named = Secret::named("OTHER_KEY_ID", "AKID");
    assert!(matching.matches(&recorded, &signed(named)));
}

#[test]
fn a_test_may_compare_bodies_itself() {
    let recorded = asked(URL);
    let first = Matching::default().body(|recorded, sent| {
        recorded.bytes().map(<[u8]>::len) == Some(0) && sent.starts_with(b"a")
    });
    assert!(first.matches(&recorded, &get().body("abc")));
    assert!(!first.matches(&recorded, &get().body("bc")));
    assert_eq!(
        format!("{:?}", first.path(template("/a"))),
        "Matching { paths: [\"/a\"], query: None, headers: [], body: true }"
    );
}

#[test]
fn a_body_that_is_no_text_is_compared_as_it_is() {
    let mut recorded = asked(URL);
    recorded.body = Body::new(b"\xff[REDACTED]");
    let matches = |body: &[u8]| Matching::default().matches(&recorded, &get().body(body));
    assert!(matches(b"\xff[REDACTED]"));
    assert!(!matches(b"\xffa"));
    recorded.body = Body::Omitted(OmittedKind::TooLong);
    assert!(Matching::default().matches(&recorded, &get().body(b"\xff")));
}

fn template(text: &str) -> PathTemplate {
    PathTemplate::new(text).unwrap()
}

#[test]
fn a_template_is_no_prefix_and_a_value_is_never_empty() {
    let mut recorded = asked("https://api.example/a/1");
    let matching = Matching::default().path(template("/a/{id}"));
    for (url, matched) in [
        ("/a/2", true),
        ("/a/2/b", false),
        ("/a/", false),
        ("/a", false),
        ("/b/2", false),
    ] {
        let request = Request::new(Method::Get, format!("https://api.example{url}").into());
        assert_eq!(matching.matches(&recorded, &request), matched, "{url}");
    }
    recorded.url = "https://api.example/a/".to_owned();
    let request = Request::new(Method::Get, "https://api.example/a/".to_owned().into());
    assert!(
        matching.matches(&recorded, &request),
        "the same path is the same"
    );
    let request = Request::new(Method::Get, "https://api.example/a/2".to_owned().into());
    assert!(!matching.matches(&recorded, &request));
}

/// One of each difference that makes another request of it.
#[test]
fn a_url_and_a_body_are_compared_by_what_they_say() {
    let mut recorded = asked("https://api.example/notes/1?a=b%20c&d=1");
    recorded.body = Body::new(r#"{"a":[1,"x[REDACTED]"],"b":"[REDACTED]","c":"d"}"#);
    let same = Matching::default()
        .path(template("/notes/{id}"))
        .query(&["a"]);
    for (url, body, matches) in [
        ("/notes/2?a=b+c", r#"{"c":"d","b":[],"a":[1,"xy"]}"#, true),
        ("/notes/2?a=b", r#"{"c":"d","b":[],"a":[1,"xy"]}"#, false),
        (
            "/notes/2?a=b+c&a=b+c",
            r#"{"c":"d","b":[],"a":[1,"xy"]}"#,
            false,
        ),
        ("/notes?a=b+c", r#"{"c":"d","b":[],"a":[1,"xy"]}"#, false),
        (
            "/notes/2?a=b+c",
            r#"{"c":"d","b":[],"a":[1,"xy",2]}"#,
            false,
        ),
        ("/notes/2?a=b+c", r#"{"c":"d","b":[],"a":[2,"xy"]}"#, false),
        ("/notes/2?a=b+c", r#"{"c":"d","b":[],"e":[1,"xy"]}"#, false),
        ("/notes/2?a=b+c", r#"{"c":1,"b":[],"a":[1,"xy"]}"#, false),
        (
            "/notes/2?a=b+c",
            r#"{"c":"d","b":[],"a":[1,"xy"],"e":1}"#,
            false,
        ),
    ] {
        let url = format!("https://api.example{url}");
        let request = Request::new(Method::Get, url.into()).body(body);
        assert_eq!(same.matches(&recorded, &request), matches, "{body}");
    }
}

/// A query of `fields` fields, `q=a` the first of them.
fn query_of(fields: usize) -> String {
    format!("q=a{}", "&p".repeat(fields.saturating_sub(1)))
}

/// A query is read within a form's limits, and one that is not read is the
/// same as none, the recorded one and the asked one alike.
#[test]
fn a_query_of_more_than_a_form_holds_is_the_same_as_none() {
    let most = Limits::new().most_fields();
    let url = |fields: usize| format!("https://api.example/s?{}", query_of(fields));
    let request = |fields: usize| Request::new(Method::Get, url(fields).into());
    let matching = Matching::default().query(&["q"]);
    for (recorded, sent, matches) in [
        (most, most, true),
        (most, 1, true),
        (1, most, true),
        (most + 1, most + 1, false),
        (most + 1, 1, false),
        (1, most + 1, false),
    ] {
        assert_eq!(
            matching.matches(&asked(&url(recorded)), &request(sent)),
            matches,
            "{recorded} recorded and {sent} sent"
        );
    }
    let keyless = Matching::default().query(&[]);
    assert!(keyless.matches(&asked(&url(1)), &request(most)));
    assert!(!keyless.matches(&asked(&url(1)), &request(most + 1)));
    let long = format!("https://api.example/s?q=a&p={}", "v".repeat(1024 * 1024));
    let request = Request::new(Method::Get, long.clone().into());
    assert!(!matching.matches(&asked(&long), &request));
}
