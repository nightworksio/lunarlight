use lunarlight_http::Credential;
use lunarlight_secret::{Carried, Secret, SecretText};

use super::*;

const HERE: &str = "https://api.example/a/b";

fn token() -> Secret<String> {
    Secret::new(["hunter", "2"].concat())
}

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
        .bearer(&Credential::new(token()).unwrap())
        .header("X-Api-Key", SecretText::plain("a plain one"))
        .accepting("text/plain")
        .identified("acme/1")
}

fn moved(status: u16, location: &str) -> Response {
    Response::new(status, Headers::received([("Location", location)]), "")
}

fn led_to(url: &str, location: &str) -> Option<String> {
    next(&get(url), &moved(302, location)).map(|next| next.url.expose().as_str().to_owned())
}

#[test]
fn each_redirect_is_followed_and_no_other_status_is() {
    for status in [301, 302, 303, 307, 308] {
        assert!(next(&get(HERE), &moved(status, "/c")).is_some(), "{status}");
    }
    for status in [200, 201, 300, 304, 305, 306, 309, 401, 500] {
        assert!(next(&get(HERE), &moved(status, "/c")).is_none(), "{status}");
    }
    assert!(next(&get(HERE), &Response::new(302, Headers::new(), "")).is_none());
}

#[test]
fn a_location_is_read_from_where_it_was_answered() {
    for (location, to) in [
        ("/c", "https://api.example/c"),
        ("c", "https://api.example/a/c"),
        ("?x", "https://api.example/a/b?x"),
        ("//cdn.example/c", "https://cdn.example/c"),
        ("https://cdn.example/c", "https://cdn.example/c"),
    ] {
        assert_eq!(led_to(HERE, location).as_deref(), Some(to), "{location}");
    }
    assert_eq!(led_to(HERE, "https://"), None);
}

#[test]
fn what_was_sent_over_tls_is_not_followed_out_of_it() {
    assert_eq!(led_to(HERE, "http://api.example/a/b"), None);
    assert_eq!(led_to(HERE, "ftp://api.example/a/b"), None);
    assert_eq!(
        led_to("http://api.example/", "https://api.example/").as_deref(),
        Some("https://api.example/")
    );
    assert_eq!(
        led_to("http://api.example/", "http://cdn.example/").as_deref(),
        Some("http://cdn.example/")
    );
}

#[test]
fn only_a_get_or_a_head_without_a_body_is_followed() {
    let answer = moved(307, "/c");
    let head = Request {
        method: Method::Head,
        ..get(HERE)
    };
    let followed = next(&head, &answer).unwrap();
    assert_eq!(followed.method, Method::Head, "a HEAD stays one");
    assert!(next(&head.body("{}"), &answer).is_none());
    for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
        let request = Request {
            method,
            ..get(HERE)
        };
        assert!(next(&request, &answer).is_none(), "{method}");
    }
    assert!(next(&get(HERE).body("{}"), &answer).is_none());
}

#[test]
fn a_redirect_on_the_same_origin_keeps_the_request_as_it_was() {
    let request = Request {
        addresses: Some(Vec::new()),
        ..get(HERE).at_most(7)
    };
    let next = next(&request, &moved(302, "https://api.example:443/c")).unwrap();
    assert_eq!(next.headers, request.headers);
    assert_eq!(next.most, Some(7));
    assert_eq!(next.addresses, None, "the next host is checked for itself");
}

/// Another scheme, host or port is another origin, and is sent nothing that
/// may be a credential, whatever its header is called.
#[test]
fn a_redirect_to_another_origin_takes_no_credential_along() {
    let mut kept = Headers::new();
    kept.add("Accept", SecretText::plain("text/plain"));
    kept.add("User-Agent", SecretText::plain("acme/1"));
    for location in [
        "https://cdn.example/a/b",
        "https://api.example:8443/a/b",
        "https://www.api.example/a/b",
    ] {
        let next = next(&get(HERE), &moved(302, location)).unwrap();
        assert_eq!(next.headers, kept, "{location}");
    }
    let secret = Request::new(Method::Get, SecretText::plain(HERE)).header(
        "User-Agent",
        SecretText::plain("acme/1 ").and_secret(token()),
    );
    let next = next(&secret, &moved(302, "https://cdn.example/")).unwrap();
    assert_eq!(next.headers, Headers::new());
}

#[test]
fn a_redirect_to_another_origin_carries_the_trace_on() {
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let traced = get(HERE)
        .header("traceparent", SecretText::plain(parent))
        .header("tracestate", SecretText::plain("vendor=a"));
    let next = next(&traced, &moved(302, "https://cdn.example/")).unwrap();
    let said = |name: &str| {
        next.headers
            .get(name)
            .map(|value| value.expose().to_string())
    };
    assert_eq!(said("traceparent").as_deref(), Some(parent));
    assert_eq!(said("tracestate").as_deref(), Some("vendor=a"));
    assert_eq!(said("authorization"), None);
}

#[test]
fn where_a_redirect_led_is_shown_without_what_it_was_signed_with() {
    let shown = |location| {
        let next = next(&get(HERE), &moved(302, location)).unwrap();
        next.url.redacted()
    };
    assert_eq!(
        shown("https://cdn.example/c?signature=x"),
        "https://cdn.example[REDACTED:a URL the service led to]"
    );
    assert_eq!(
        shown("https://ana:word@cdn.example/"),
        "[REDACTED:a URL the service led to]"
    );
}

/// A redirect out of `http` and `https` has no origin to show, and is
/// another origin than the one it left: it is shown as a secret whole, and
/// sent no credential. The policy refuses to send it.
#[test]
fn a_redirect_to_no_web_origin_is_shown_as_a_secret_and_sent_nothing() {
    let next = next(
        &get("http://api.example/"),
        &moved(302, "ftp://api.example/x"),
    )
    .unwrap();
    assert_eq!(next.url.redacted(), "[REDACTED:a URL the service led to]");
    assert_eq!(next.url.expose().as_str(), "ftp://api.example/x");
    let mut kept = Headers::new();
    kept.add("Accept", SecretText::plain("text/plain"));
    kept.add("User-Agent", SecretText::plain("acme/1"));
    assert_eq!(next.headers, kept);
}

/// A secret named `name`, bound to `api.example` alone.
fn bound_to_here(name: &str) -> Secret<String> {
    let secret: Secret<String> = Secret::named(name, ["hunter", "2"].concat());
    secret.only_to(["api.example"]).unwrap()
}

/// A request to `HERE` with a bound secret in its URL and one in a header.
fn carrying() -> Request {
    let url = SecretText::plain([HERE, "?key="].concat()).and_secret(bound_to_here("URL_KEY"));
    Request::new(Method::Get, url)
        .header("X-Api-Key", SecretText::secret(bound_to_here("HEADER_KEY")))
        .header("X-Other", SecretText::secret(token()))
}

/// The names of the bound secrets a request is held to beside its own.
fn held(request: &Request) -> Vec<Option<&str>> {
    request.carries.iter().map(Carried::name).collect()
}

/// The URL it is led from is left behind, and its secret holds the next
/// request by name and hosts; the headers go along and hold it themselves.
#[test]
fn a_redirect_on_the_same_origin_is_held_to_the_hosts_of_the_url_it_left() {
    let next = next(&carrying(), &moved(302, "/c")).unwrap();
    assert_eq!(held(&next), [Some("URL_KEY")]);
    assert_eq!(next.headers, carrying().headers);
    assert_eq!(next.misdirected(), None);
    let off = SecretText::plain("https://cdn.example/c");
    let refused = next.misdirected_to(&off).unwrap();
    assert_eq!(refused.host(), Some("cdn.example"));
    // Led on again, it is held to no more than it was.
    let again = super::next(&next, &moved(302, "/d")).unwrap();
    assert_eq!(held(&again), [Some("URL_KEY")]);
}

/// The headers left behind hold the request too, so a host a secret may go
/// to is no way round the hosts it may not.
#[test]
fn a_redirect_to_another_origin_is_held_to_the_hosts_of_what_it_left_behind() {
    let next = next(&carrying(), &moved(302, "https://api.example:8443/c")).unwrap();
    assert_eq!(held(&next), [Some("URL_KEY"), Some("HEADER_KEY")]);
    assert_eq!(next.headers, Headers::new());
    assert_eq!(next.misdirected(), None);
    let off = SecretText::plain("https://cdn.example/c");
    let refused = next.misdirected_to(&off).unwrap();
    assert_eq!(refused.secret(), Some("URL_KEY"));
    // What it is held to already comes first, and is kept as it is.
    let again = super::next(&next, &moved(302, "https://api.example/d")).unwrap();
    assert_eq!(held(&again), [Some("URL_KEY"), Some("HEADER_KEY")]);
}

#[test]
fn a_redirect_of_a_request_bound_to_nothing_is_held_to_nothing() {
    let next = next(&get(HERE), &moved(302, "https://cdn.example/c")).unwrap();
    assert_eq!(next.carries, Vec::<Carried>::new());
}
