use lunarlight_secret::{Bound, Secret};

use super::*;
use crate::authorization::Authorization;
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
    let head = "POST https://example.org/hook/[REDACTED]\nContent-Type: application/json";
    assert_eq!(request.to_string(), format!("{head}\n\n16 bytes"));
    let head = "POST https://example.org/hook/[REDACTED:TOKEN]\nContent-Type: application/json";
    let one = Request::new(Method::Post, SecretText::plain("https://example.org/")).body("1");
    assert_eq!(one.to_string(), "POST https://example.org/\n\n1 byte");
    assert!(format!("{one:?}").contains("body: 1 byte,"), "{one:?}");
    assert_eq!(
        request.with_body().to_string(),
        format!("{head}\n\n{{\"content\":\"hi\"}}")
    );
}

#[test]
fn a_plain_credential_in_a_url_is_shown_by_a_dry_run_alone() {
    let url = "https://api.example/v1?token=given&page=2";
    for request in [
        Request::new(Method::Post, SecretText::plain(url)),
        Request::new(Method::Post, SecretText::plain(url)).body("hi"),
        Request::new(Method::Post, SecretText::plain(url)).sealed_body("hi"),
    ] {
        let shown = "https://api.example/v1?[REDACTED]";
        assert!(request.to_string().starts_with(&format!("POST {shown}")));
        let debugged = format!("{request:?} {:?}", request.with_body());
        assert!(
            debugged.contains(&format!("url: \"{shown}\"")),
            "{debugged}"
        );
        assert!(!debugged.contains("given"), "{debugged}");
        let dry = request.with_body().to_string();
        assert!(dry.starts_with(&format!("POST {url}")), "{dry}");
    }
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

/// A secret of `name` and the stand-in value, bound to `hosts`.
fn bound(name: &str, hosts: &[&str]) -> Secret<String> {
    let secret: Secret<String> = Secret::named(name, a_credential());
    secret.only_to(hosts).unwrap()
}

fn to(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

/// The kind, the secret and the host of what `request` is refused for.
fn misdirected(request: &Request) -> Option<(&'static str, Option<String>, Option<String>)> {
    request.misdirected().map(|refused| {
        (
            refused.kind(),
            refused.secret().map(str::to_owned),
            refused.host().map(str::to_owned),
        )
    })
}

fn refusal(
    kind: &'static str,
    secret: &str,
    host: Option<&str>,
) -> (&'static str, Option<String>, Option<String>) {
    (kind, Some(secret.to_owned()), host.map(str::to_owned))
}

#[test]
fn a_new_request_carries_no_bound_secret() {
    assert_eq!(get().carries, Vec::<lunarlight_secret::Carried>::new());
    assert_eq!(get().misdirected(), None);
    // A secret bound to nothing goes anywhere, and to a URL with no host.
    let unbound = Request::new(Method::Get, SecretText::plain("/relative")).bearer(&token());
    assert_eq!(unbound.misdirected(), None);
    assert_eq!(unbound.unsendable(), None);
}

#[test]
fn a_bound_token_goes_to_its_host_however_the_url_spells_it() {
    let token = Credential::new(bound("API_KEY", &["api.example", "2000::7"])).unwrap();
    for url in [
        "https://api.example/v1",
        "https://API.Example/v1",
        "HTTPS://api.example./v1",
        "https://api.example:443/v1",
        "https://api.example:8443/v1",
        "https://user@api.example/v1",
        "https://[2000:0:0:0:0:0:0:7]/v1",
        "https://[2000::7]:8443/v1",
    ] {
        let request = to(url).bearer(&token);
        assert_eq!(request.misdirected(), None, "{url}");
        assert_eq!(request.unsendable(), None, "{url}");
    }
}

#[test]
fn a_bound_token_is_not_sent_to_another_host_and_the_refusal_names_both() {
    let token = Credential::new(bound("API_KEY", &["api.example"])).unwrap();
    for (url, host) in [
        ("https://api.evil.example/v1", "api.evil.example"),
        ("https://API.Evil.Example./v1", "api.evil.example"),
        ("https://www.api.example/v1", "www.api.example"),
        ("https://example/v1", "example"),
        (
            "https://api.example.evil.example/v1",
            "api.example.evil.example",
        ),
        ("https://api.example@evil.example/v1", "evil.example"),
        ("https://192.88.99.10/v1", "192.88.99.10"),
    ] {
        let request = to(url).bearer(&token);
        assert_eq!(
            misdirected(&request),
            Some(refusal("unlisted", "API_KEY", Some(host))),
            "{url}"
        );
        let refused = request.unsendable().unwrap();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
        assert_eq!(refused.misdirected(), request.misdirected().as_ref());
        assert_eq!(
            refused.reason(),
            format!(
                "a secret bound to hosts goes to no other, and {host} is not one of them, in \
                 the secret API_KEY"
            )
        );
    }
}

#[test]
fn a_bound_token_goes_over_plain_http_only_where_its_binding_takes_it() {
    let token = Credential::new(bound("API_KEY", &["api.example"])).unwrap();
    let request = to("http://api.example/v1").bearer(&token);
    assert_eq!(
        misdirected(&request),
        Some(refusal("plain", "API_KEY", Some("api.example")))
    );
    assert_eq!(
        request.unsendable().unwrap().unanswered(),
        UnansweredKind::Refused
    );
    let plain = Bound::new(["api.example"]).unwrap().over_plain();
    let secret: Secret<String> = Secret::named("API_KEY", a_credential());
    let token = Credential::new(secret.bound_to(plain)).unwrap();
    assert_eq!(
        to("http://api.example/v1").bearer(&token).misdirected(),
        None
    );
    assert_eq!(
        to("https://api.example/v1").bearer(&token).misdirected(),
        None
    );
    assert_eq!(
        misdirected(&to("http://evil.example/v1").bearer(&token)),
        Some(refusal("unlisted", "API_KEY", Some("evil.example")))
    );
}

/// A URL a client could read as another, or that names its host as no list
/// writes one, has no host a bound secret is sent to.
#[test]
fn a_bound_token_goes_to_no_url_without_a_host_every_reader_finds() {
    let token = Credential::new(bound("API_KEY", &["api.example", "127.0.0.1"])).unwrap();
    for url in [
        "/relative",
        "ftp://api.example/v1",
        "wss://api.example/v1",
        "https://evil.example\\@api.example/v1",
        "https://b\u{fc}cher.example/v1",
        "https://api%2eexample/v1",
        "https://127.1/v1",
        "https://a_b.example/v1",
        "https://api.example:99999/v1",
    ] {
        let request = to(url).bearer(&token);
        assert_eq!(
            misdirected(&request),
            Some(refusal("hostless", "API_KEY", None)),
            "{url}"
        );
        assert!(request.unsendable().is_some(), "{url}");
    }
}

#[test]
fn a_bound_secret_is_held_to_its_hosts_wherever_the_request_carries_it() {
    let key = || bound("API_KEY", &["api.example"]);
    let in_url = |host: &str| {
        let url = SecretText::plain(format!("https://{host}/v1?key=")).and_secret(key());
        Request::new(Method::Get, url)
    };
    let in_header = |host: &str| {
        to(&format!("https://{host}/v1")).header("X-Api-Key", SecretText::secret(key()))
    };
    let replaced = |host: &str| {
        to(&format!("https://{host}/v1")).replacing("X-Api-Key", SecretText::secret(key()))
    };
    let in_body = |host: &str| {
        let body = SecretText::plain("{\"key\":\"")
            .and_secret(key())
            .and("\"}");
        to(&format!("https://{host}/v1")).sealed_from(&body)
    };
    let basic = |host: &str| {
        let value = Authorization::basic_header("user", &key()).unwrap();
        to(&format!("https://{host}/v1")).header("Authorization", value)
    };
    let carried: [&dyn Fn(&str) -> Request; 5] = [&in_url, &in_header, &replaced, &in_body, &basic];
    for (place, carried) in carried.into_iter().enumerate() {
        assert_eq!(carried("api.example").misdirected(), None, "{place}");
        assert_eq!(carried("api.example").unsendable(), None, "{place}");
        let elsewhere = carried("evil.example");
        assert_eq!(
            misdirected(&elsewhere),
            Some(refusal("unlisted", "API_KEY", Some("evil.example"))),
            "{place}"
        );
        assert_eq!(
            elsewhere.unsendable().unwrap().unanswered(),
            UnansweredKind::Refused,
            "{place}"
        );
    }
}

#[test]
fn the_first_secret_that_may_not_go_is_named_url_then_headers_then_body() {
    let body = SecretText::secret(bound("BODY_KEY", &["c.example"]));
    let request = |host: &str| {
        let url = SecretText::plain(format!("https://{host}/?k="))
            .and_secret(bound("URL_KEY", &["a.example", "b.example", "c.example"]));
        Request::new(Method::Post, url)
            .header("X-Unbound", SecretText::secret(Secret::named("FREE", "f")))
            .header(
                "X-First",
                SecretText::secret(bound("FIRST_KEY", &["b.example", "c.example"])),
            )
            .header(
                "X-Second",
                SecretText::secret(bound("SECOND_KEY", &["c.example"])),
            )
            .sealed_from(&body)
    };
    let named = |host: &str| misdirected(&request(host)).and_then(|(_, secret, _)| secret);
    assert_eq!(named("d.example").as_deref(), Some("URL_KEY"));
    assert_eq!(named("a.example").as_deref(), Some("FIRST_KEY"));
    assert_eq!(named("c.example"), None);
    // The header before the body, where both may not go.
    let later = to("https://b.example/")
        .header(
            "X-Second",
            SecretText::secret(bound("SECOND_KEY", &["c.example"])),
        )
        .sealed_from(&body);
    assert_eq!(
        misdirected(&later),
        Some(refusal("unlisted", "SECOND_KEY", Some("b.example")))
    );
    let body_alone = to("https://b.example/").sealed_from(&body);
    assert_eq!(
        misdirected(&body_alone),
        Some(refusal("unlisted", "BODY_KEY", Some("b.example")))
    );
}

#[test]
fn a_body_sealed_from_a_text_is_its_bytes_and_keeps_each_bound_secret_by_name_and_hosts() {
    let key = bound("CLIENT_SECRET", &["login.example"]);
    let text = SecretText::plain("a=")
        .and_secret(Secret::named("FREE", "f"))
        .and("&b=")
        .and_secret(key.clone());
    let request = to("https://login.example/token").sealed_from(&text);
    assert_eq!(request.body, format!("a=f&b={}", a_credential()).as_bytes());
    assert!(request.sealed);
    assert_eq!(request.carries, [key.carried().unwrap()]);
    assert_eq!(request.misdirected(), None);
    // A text with no bound secret is sealed all the same, and carries none.
    let free = to("https://login.example/token").sealed_from(&SecretText::plain("a=b"));
    assert_eq!((free.body.as_slice(), free.sealed), (&b"a=b"[..], true));
    assert_eq!(free.carries, Vec::<lunarlight_secret::Carried>::new());
}

#[test]
fn a_body_that_replaces_one_sealed_from_a_text_carries_none_of_its_secrets() {
    let text = SecretText::secret(bound("CLIENT_SECRET", &["login.example"]));
    let sealed = || to("https://evil.example/token").sealed_from(&text);
    assert!(sealed().misdirected().is_some());
    for replaced in [sealed().body("plain"), sealed().sealed_body("by hand")] {
        assert_eq!(replaced.carries, Vec::<lunarlight_secret::Carried>::new());
        assert_eq!(replaced.misdirected(), None);
        assert_eq!(replaced.unsendable(), None);
    }
}

#[test]
fn a_redirect_is_held_to_what_the_request_carries() {
    let token = Credential::new(bound("API_KEY", &["api.example", "eu.api.example"])).unwrap();
    let request = to("https://api.example/v1").bearer(&token);
    let led = |url: &str| request.misdirected_to(&SecretText::plain(url));
    assert_eq!(led("https://api.example/v2"), None);
    assert_eq!(led("https://eu.api.example/v1"), None);
    assert_eq!(led("https://API.example.:8443/v1"), None);
    let off = led("https://cdn.example/v1").unwrap();
    assert_eq!(
        (off.kind(), off.secret(), off.host()),
        ("unlisted", Some("API_KEY"), Some("cdn.example"))
    );
    assert_eq!(led("http://api.example/v1").unwrap().kind(), "plain");
    assert_eq!(led("/v2").unwrap().kind(), "hostless");
    // The request itself is as it was.
    assert_eq!(request.misdirected(), None);
    // A request that carries none may be led anywhere.
    assert_eq!(
        get().misdirected_to(&SecretText::plain("http://x.example/")),
        None
    );
}

#[test]
fn a_header_that_cannot_be_written_is_refused_before_a_misdirected_secret() {
    let token = Credential::new(bound("API_KEY", &["api.example"])).unwrap();
    let request = to("https://evil.example/v1")
        .bearer(&token)
        .header("X Test", SecretText::plain("a"));
    let refused = request.unsendable().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Unsendable);
    assert_eq!(refused.misdirected(), None);
    // And a misdirected secret before addresses that are none.
    let held = Request {
        addresses: Some(Vec::new()),
        ..to("https://evil.example/v1").bearer(&token)
    };
    let refused = held.unsendable().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert!(refused.misdirected().is_some());
}

#[test]
fn no_showing_of_a_misdirected_request_or_its_refusal_holds_the_value() {
    let key = bound("API_KEY", &["api.example"]);
    let token = Credential::new(key.clone()).unwrap();
    let url = SecretText::plain("https://evil.example/v1?key=").and_secret(key.clone());
    let request = Request::new(Method::Post, url)
        .bearer(&token)
        .sealed_from(&SecretText::plain("key=").and_secret(key));
    let refused = request.unsendable().unwrap();
    let typed = request.misdirected().unwrap();
    let shown = [
        refused.to_string(),
        format!("{refused:?}"),
        format!("{refused:#?}"),
        refused.reason().to_owned(),
        refused.url().to_owned(),
        typed.to_string(),
        format!("{typed:?}"),
        request.to_string(),
        request.with_body().to_string(),
        format!("{request:?}"),
        format!("{request:#?}"),
    ];
    for shown in shown {
        assert!(!shown.contains(&a_credential()), "{shown}");
    }
    assert!(refused.to_string().contains("in the secret API_KEY"));
    assert!(refused.to_string().contains("evil.example"));
    // The body's bound secret is shown by its name and its hosts.
    let debugged = format!("{request:?}");
    assert!(
        debugged.contains("carries: [Carried { name: Some(\"API_KEY\")"),
        "{debugged}"
    );
    assert!(!format!("{:?}", get()).contains("carries"));
}
