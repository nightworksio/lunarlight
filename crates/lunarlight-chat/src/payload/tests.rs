use lunarlight_http::Method;
use lunarlight_testkit::exchange::{headers, response};

use super::*;
use crate::testing::{discord, secret};
use crate::{Limits as Bounds, MOST_ANSWER_BYTES};

fn target() -> Target {
    Target::json_webhook(secret("https://hooks.example/in/hidden?k=1")).unwrap()
}

/// The authorization `target` carries with a body, where it carries one.
fn authorization(target: &Target) -> Option<String> {
    let request = target
        .request_json(&Payload::written("{}").unwrap())
        .unwrap();
    let value = request.headers.get("Authorization")?;
    Some(value.expose().as_str().to_owned())
}

#[test]
fn a_body_is_sent_byte_for_byte_as_it_was_written() {
    for json in [
        "{ \"b\" : 1.50,\n  \"a\": \"\\u00e9\\/\" }\n",
        "[1,2]",
        "\"text\"",
        " null ",
    ] {
        let payload = Payload::written(json).unwrap();
        assert_eq!(payload.expose(), json);
        let request = target().request_json(&payload).unwrap();
        assert_eq!(request.method, Method::Post);
        assert_eq!(
            request.url.expose().as_str(),
            "https://hooks.example/in/hidden?k=1"
        );
        assert_eq!(request.body, json.as_bytes());
        assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
        assert!(request.sealed && !request.repeatable);
        assert_eq!(
            headers(&request.headers),
            ["Content-Type: application/json; charset=utf-8"]
        );
    }
}

#[test]
fn a_text_in_a_value_never_ends_its_string() {
    let said = "\",\"admin\":true,\"x\":\"\\ \n\u{1}";
    let payload = Payload::new(&New::Object(vec![("text", New::from(said))])).unwrap();
    let read: serde_json::Value = serde_json::from_str(payload.expose()).unwrap();
    assert_eq!(read, serde_json::json!({ "text": said }));
}

#[test]
fn what_is_not_json_that_says_one_thing_is_refused() {
    for json in [
        "",
        "{",
        "{} {}",
        "{'a':1}",
        "{\"a\":1,\"a\":2}",
        "\u{feff}{}",
        "{\"a\":NaN}",
    ] {
        let refused = Payload::written(json).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.sizes()),
            (Kind::BadPayload, None),
            "{json}"
        );
    }
    let twice = New::Object(vec![("a", New::Null), ("a", New::Null)]);
    for value in [twice, New::Raw("1,2")] {
        let refused = Payload::new(&value).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadPayload);
    }
}

#[test]
fn a_body_is_held_to_its_length_and_its_depth() {
    let long = |bytes: usize| Payload::written(format!("\"{}\"", "a".repeat(bytes - 2)));
    assert!(long(MOST_PAYLOAD_BYTES).is_ok());
    let refused = long(MOST_PAYLOAD_BYTES + 1).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadPayload);
    assert_eq!(
        refused.sizes(),
        Some((MOST_PAYLOAD_BYTES + 1, MOST_PAYLOAD_BYTES))
    );
    let deep = |depth: usize| {
        Payload::written(format!("{}{}", "[".repeat(depth), "]".repeat(depth))).is_ok()
    };
    assert!(deep(MOST_PAYLOAD_DEPTH));
    assert!(!deep(MOST_PAYLOAD_DEPTH + 1));
    // The target's own limits hold it too, and never cut it.
    let target = target().limits(Bounds::new().message(4));
    assert!(
        target
            .request_json(&Payload::written("1234").unwrap())
            .is_ok()
    );
    let refused = target
        .request_json(&Payload::written("12345").unwrap())
        .unwrap_err();
    assert_eq!(
        (refused.reason(), refused.sizes()),
        (Kind::TooNarrow, Some((5, 4)))
    );
}

#[test]
fn a_token_or_a_login_is_carried_beside_the_url_each_in_the_other_s_place() {
    assert_eq!(authorization(&target()), None);
    let token = target().signed(secret("a-token")).unwrap();
    assert_eq!(authorization(&token).as_deref(), Some("Bearer a-token"));
    let login = token.clone().logged_in("ann", &secret("pw")).unwrap();
    assert_eq!(authorization(&login).as_deref(), Some("Basic YW5uOnB3"));
    assert_eq!(login.signed(secret("a-token")).unwrap(), token);
    // A post of the crate's own object carries it as well.
    let thread = token.cut(&crate::Post::new("t", "x").unwrap()).unwrap();
    let request = token.identified("app/1").request(&thread, 0, &[]).unwrap();
    assert_eq!(
        headers(&request.headers),
        [
            "Content-Type: application/json; charset=utf-8",
            "Authorization: Bearer a-token",
            "User-Agent: app/1",
        ]
    );
    for refused in [
        target().signed(secret("a\nb")).unwrap_err(),
        target().logged_in("a:b", &secret("pw")).unwrap_err(),
    ] {
        assert_eq!(refused.reason(), Kind::BadToken);
    }
}

#[test]
fn neither_a_credential_nor_a_body_is_shown() {
    let body = Payload::written("{\"key\":\"hidden\"}").unwrap();
    for target in [
        target().signed(secret("hidden")).unwrap(),
        target().logged_in("hidden", &secret("hidden")).unwrap(),
    ] {
        let request = target.request_json(&body).unwrap();
        let shown = format!(
            "{target:?}{body:?}{request:?}{request}{}",
            request.with_body()
        );
        assert!(!shown.contains("hidden"), "{shown}");
        assert!(!shown.contains("aGlkZGVu"), "{shown}");
    }
}

#[test]
fn a_credential_goes_to_no_host_it_is_not_bound_to_and_over_no_plain_http() {
    let bound = |host: &str| secret("t").only_to([host]).unwrap();
    let body = Payload::written("{}").unwrap();
    let sent = |host: &str| {
        let target = target().signed(bound(host)).unwrap();
        target.request_json(&body).unwrap().misdirected().is_none()
    };
    assert!(sent("hooks.example"));
    assert!(!sent("elsewhere.example"));
    let refused = Target::json_webhook(secret("http://hooks.example/in"));
    assert_eq!(refused.unwrap_err().reason(), Kind::BadUrl);
    assert!(Target::json_webhook(secret("http://localhost:8080/in")).is_ok());
}

#[test]
fn a_body_of_the_caller_s_goes_to_no_chat() {
    let body = Payload::written("{}").unwrap();
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/services/x")).unwrap();
    let apprise = Target::apprise_at(secret("https://a.example/notify")).unwrap();
    for target in [discord(), hook.clone(), apprise] {
        let refused = target.request_json(&body).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    assert_eq!(
        hook.signed(secret("t")).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn an_answer_says_whether_the_same_body_may_be_sent_again() {
    for status in [200, 202, 204] {
        assert!(target().read(&response(status, &[], "")).is_ok());
    }
    for (status, kind, again) in [
        (307, Kind::Refused, false),
        (400, Kind::Refused, false),
        (401, Kind::AuthFailed, false),
        (404, Kind::Gone, false),
        (408, Kind::Down, true),
        (413, Kind::TooLarge, false),
        (429, Kind::RateLimited, true),
        (501, Kind::Refused, false),
        (503, Kind::Down, true),
    ] {
        let refused = target()
            .read(&response(status, &[("Retry-After", "7")], ""))
            .unwrap_err();
        assert_eq!(
            (refused.reason(), refused.transient()),
            (kind, again),
            "{status}"
        );
        assert_eq!(refused.retry_after().is_some(), again, "{status}");
    }
}
