use lunarlight_secret::Secret;

use super::*;
use crate::media;
use crate::testing::a_credential;

fn get() -> Request {
    Request::new(Method::Get, SecretText::plain("https://example.org"))
}

fn token() -> Credential {
    Credential::new(Secret::named("TOKEN", a_credential())).unwrap()
}

#[test]
fn a_new_request_carries_nothing_but_its_method_and_url() {
    let request = get();
    assert_eq!(request.method, Method::Get);
    assert_eq!(request.url, SecretText::plain("https://example.org"));
    assert_eq!(request.headers, Headers::new());
    assert_eq!(request.body, b"");
    assert!(!request.sealed);
    assert_eq!((request.most, request.reads()), (None, 33_554_432));
    assert!(!request.repeatable);
    assert_eq!(request.addresses, None);
    assert_eq!(request.connect, None);
}

#[test]
fn only_a_get_a_head_or_a_request_said_to_be_repeatable_repeats() {
    let url = || SecretText::plain("https://example.org/graphql");
    assert!(get().repeats());
    assert!(Request::new(Method::Head, url()).repeats());
    for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
        let request = Request::new(method, url());
        assert!(!request.repeats(), "{method}");
        let said = request.repeatable();
        assert!(said.repeatable && said.repeats(), "{method}");
    }
    // Said of a GET, it changes nothing it does.
    let said = get().repeatable();
    assert!(said.repeatable && said.repeats());
    // What else it carries is kept.
    let query = Request::new(Method::Post, url())
        .body("{}")
        .at_most(9)
        .repeatable();
    assert_eq!((query.body.as_slice(), query.most), (&b"{}"[..], Some(9)));
}

#[test]
fn a_request_reads_what_it_asks_for_and_a_policy_only_narrows_it() {
    assert_eq!(get().at_most(10).most, Some(10));
    assert_eq!(get().at_most(10).reads(), 10);
    assert_eq!(get().at_most(usize::MAX).reads(), usize::MAX);
    assert_eq!(get().at_most(10).within(20).most, Some(10));
    assert_eq!(get().at_most(20).within(10).most, Some(10));
    assert_eq!(
        get().at_most(Request::MOST).within(usize::MAX).reads(),
        Request::MOST
    );
}

#[test]
fn a_request_that_asks_no_ceiling_reads_what_the_policy_lets_it() {
    // Less than a request reads where nothing says, or more.
    assert_eq!(get().within(20).most, Some(20));
    let wide = Request::MOST * 4;
    assert_eq!(get().within(wide).reads(), wide);
    assert_eq!(get().within(wide).within(20).reads(), 20);
}

#[test]
fn a_request_says_who_sends_it_and_what_it_accepts() {
    let request = get()
        .bearer(&token())
        .identified("example/1.0")
        .accepting(media::JSON);
    assert_eq!(
        request.to_string(),
        "GET https://example.org\nAuthorization: Bearer [REDACTED:TOKEN]\n\
         User-Agent: example/1.0\nAccept: application/json"
    );
    let sent = request.headers.get("authorization").unwrap().expose();
    assert_eq!(*sent, format!("Bearer {}", a_credential()));
}

#[test]
fn a_replaced_header_is_held_once_whatever_its_case() {
    let request = get()
        .header("accept", SecretText::plain("a"))
        .header("X-Kept", SecretText::plain("k"))
        .accepting("b")
        .replacing("Accept", SecretText::plain("c"));
    assert_eq!(request.headers.to_string(), "X-Kept: k\nAccept: c");
}

#[test]
fn a_conditional_request_names_each_validator_it_was_given() {
    let asked = |etag, modified| get().conditional(etag, modified).headers.to_string();
    let modified = "Sun, 08 Nov 2026 22:00:00 GMT";
    assert_eq!(asked(None, None), "");
    assert_eq!(asked(Some("\"a\""), None), "If-None-Match: \"a\"");
    assert_eq!(
        asked(None, Some(modified)),
        format!("If-Modified-Since: {modified}")
    );
    assert_eq!(
        asked(Some("\"a\""), Some(modified)),
        format!("If-None-Match: \"a\"\nIf-Modified-Since: {modified}")
    );
}

#[test]
fn a_conditional_request_leaves_out_a_validator_no_header_can_carry() {
    let modified = "Sun, 08 Nov 2026 22:00:00 GMT";
    for etag in ["\"a\"\r", "\"caf\u{e9}\"", "\"a\"\nX-Admin: 1"] {
        let request = get().conditional(Some(etag), Some(modified));
        assert_eq!(request.unsendable(), None, "{request}");
        let sent = format!("If-Modified-Since: {modified}");
        assert_eq!(request.headers.to_string(), sent);
    }
    let request = get().conditional(Some("\"a\""), Some("Sun \u{1}"));
    assert_eq!(request.unsendable(), None, "{request}");
    assert_eq!(request.headers.to_string(), "If-None-Match: \"a\"");
    let request = get().conditional(Some(" "), Some("\u{7f}"));
    assert_eq!(request.unsendable(), None, "{request}");
    assert_eq!(request.headers.iter().count(), 0);
}

#[test]
fn a_request_displays_with_its_secrets_redacted_and_its_body_where_asked() {
    let url = SecretText::plain("https://example.org/hook/").and_secret(token().secret().clone());
    let request = Request::new(Method::Post, url)
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(r#"{"content":"hi"}"#);
    let head = "POST https://example.org/hook/[REDACTED:TOKEN]\nContent-Type: application/json";
    assert_eq!(request.to_string(), format!("{head}\n\n16 bytes"));
    let one = Request::new(Method::Post, SecretText::plain("https://example.org/")).body("1");
    assert_eq!(one.to_string(), "POST https://example.org/\n\n1 byte");
    assert!(format!("{one:?}").contains("body: 1 byte,"), "{one:?}");
    assert_eq!(
        request.with_body().to_string(),
        format!("{head}\n\n{{\"content\":\"hi\"}}")
    );
}

#[test]
fn a_request_without_a_body_displays_no_blank_line() {
    assert_eq!(get().to_string(), "GET https://example.org");
    assert_eq!(get().with_body().to_string(), "GET https://example.org");
}

#[test]
fn a_debugged_request_shows_everything_but_its_secrets() {
    let mut request = Request::new(Method::Put, SecretText::plain("https://example.org/a"))
        .bearer(&token())
        .body("abc")
        .at_most(9);
    request.addresses = Some(vec![IpAddr::from([192, 0, 2, 1])]);
    request.connect = Some(Duration::from_secs(4));
    assert_eq!(
        format!("{request:?}"),
        "Request { method: Put, url: \"https://example.org/a\", \
         headers: {\"Authorization\": \"Bearer [REDACTED:TOKEN]\"}, body: 3 bytes, \
         sealed: false, most: Some(9), repeatable: false, addresses: Some([192.0.2.1]), \
         connect: Some(4s) }"
    );
}

#[test]
fn a_sealed_body_is_sent_as_it_is_and_shown_by_its_length_alone() {
    let body = format!("{{\"secret\":\"{}\"}}", a_credential());
    let request = get().bearer(&token()).sealed_body(body.clone());
    assert_eq!(request.body, body.as_bytes());
    assert!(request.sealed);
    let shown = [
        request.to_string(),
        request.with_body().to_string(),
        format!("{request:?}"),
        format!("{request:#?}"),
        format!("{:?}", request.with_body()),
    ];
    let bytes = format!("{:?}", a_credential().as_bytes());
    for shown in shown {
        assert!(!shown.contains(&a_credential()), "{shown}");
        assert!(!shown.contains(bytes.trim_matches(['[', ']'])), "{shown}");
        assert!(shown.contains("20 bytes"), "{shown}");
    }
}

#[test]
fn a_body_that_replaces_a_sealed_one_is_judged_for_itself() {
    let request = get().sealed_body(a_credential()).body("plain");
    assert_eq!(request.body, b"plain");
    assert!(!request.sealed);
}

#[test]
fn a_header_given_that_cannot_be_written_is_not_held_and_the_request_is_not_sent() {
    let agent = "app/1\r\nX-Admin: 1";
    for request in [
        get().identified(agent),
        get().accepting("text/html\n"),
        get().header("X Token", SecretText::plain("a")),
        get()
            .header("Accept", SecretText::plain("a"))
            .replacing("accept", SecretText::plain("\0")),
    ] {
        assert_eq!(request.headers.iter().count(), 0, "{request}");
        assert!(request.headers.unsendable().is_some(), "{request}");
        let refused = request.unsendable().unwrap();
        assert_eq!(refused.unanswered(), UnansweredKind::Unsendable);
        assert!(!refused.to_string().contains("X-Admin"), "{refused}");
    }
    assert_eq!(get().identified("app/1").headers.unsendable(), None);
    // Sent as JSON, it is still not sent, even where JSON's own `Accept`
    // is set in place of the one refused.
    let json = |request: Request| request.json("{}").unsendable().is_some();
    assert!(json(get().identified(agent)));
    assert!(json(get().header("X Token", SecretText::plain("a"))));
    assert!(json(get().accepting("text/html\n")));
    assert!(json(
        get()
            .identified("bot\n")
            .replacing("User-Agent", SecretText::plain("bot"))
    ));
}

#[test]
fn a_header_refused_for_its_secret_names_the_secret_and_never_its_value() {
    let token = [a_credential().as_str(), "\u{1}"].concat();
    let url =
        SecretText::plain("https://example.org/v1/").and_secret(Secret::named("PATH_KEY", "k"));
    let request = Request::new(Method::Get, url).header(
        "Authorization",
        SecretText::plain("Bearer ").and_secret(Secret::named("FORGE_TOKEN", token.as_str())),
    );
    let refused = request.unsendable().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Unsendable);
    assert_eq!(
        refused.reason(),
        "a header's value is ASCII, with no control byte but a tab and no white space at either \
         end, at byte 14, in the secret FORGE_TOKEN"
    );
    let shown = format!("{refused} {refused:?}");
    assert!(shown.contains("FORGE_TOKEN"), "{shown}");
    assert!(!shown.contains(&a_credential()), "{shown}");
}

#[test]
fn a_request_held_to_no_address_is_not_sent_and_one_held_to_some_is() {
    let held = |addresses: Vec<IpAddr>| Request {
        addresses: Some(addresses),
        ..get()
    };
    let refused = held(Vec::new()).unsendable().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Unsendable);
    assert!(refused.to_string().contains("no address"), "{refused}");
    let loopback = IpAddr::from([127, 0, 0, 1]);
    assert_eq!(held(vec![loopback]).unsendable(), None);
    assert_eq!(get().unsendable(), None);
    // A header that cannot be written is the reason before the addresses.
    let both = Request {
        addresses: Some(Vec::new()),
        ..get().identified("\0")
    };
    assert!(both.unsendable().unwrap().to_string().contains("header"));
}

#[test]
fn a_stand_in_for_a_token_is_sent_as_the_token_would_be_and_shown_by_its_name() {
    let token = Credential::new(Secret::stand_in("FORGE_TOKEN")).unwrap();
    let request = get().bearer(&token);
    assert_eq!(request.unsendable(), None);
    let shown = format!("{request:?}");
    assert!(
        shown.contains(r#""Authorization": "Bearer [REDACTED:FORGE_TOKEN]""#),
        "{shown}"
    );
    assert!(!shown.contains(lunarlight_secret::STAND_IN), "{shown}");
}

#[test]
fn a_connection_opens_within_the_shorter_of_the_request_s_time_and_the_client_s() {
    let client = Duration::from_secs(10);
    let mut request = Request::new(Method::Get, SecretText::plain("https://api.example/"));
    assert_eq!(request.connect_within(client), client);
    for (connect, within) in [(4, 4), (10, 10), (60, 10)] {
        request.connect = Some(Duration::from_secs(connect));
        assert_eq!(request.connect_within(client), Duration::from_secs(within));
    }
}
