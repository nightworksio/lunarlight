use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use lunarlight_egress::Timeout;
use lunarlight_http::Method;
use lunarlight_secret::SecretText;

use super::*;

fn request(method: Method, url: &str) -> Request {
    Request::new(method, SecretText::plain(url))
}

fn asked(url: &str) -> Asked {
    Asked::of(&request(Method::Get, url)).ok().unwrap()
}

/// Why `request` is refused, where it is, as a refusal.
fn refused(request: &Request) -> Option<String> {
    Asked::of(request).err().map(|refused| {
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        refused.reason().to_owned()
    })
}

const LIMITS: Limits = Limits {
    connect_ms: 1000,
    total_ms: 30_000,
};

#[test]
fn a_url_is_taken_apart_as_it_was_read() {
    for (url, secure, host, domain, port, authority, sent) in [
        (
            "https://api.example/",
            true,
            "api.example",
            true,
            443,
            "api.example",
            "https://api.example/",
        ),
        (
            "http://api.example:8080/a b?c=d#e",
            false,
            "api.example",
            true,
            8080,
            "api.example:8080",
            "http://api.example:8080/a%20b?c=d",
        ),
        (
            "https://[2000::7]:8443/x",
            true,
            "[2000::7]",
            false,
            8443,
            "[2000::7]:8443",
            "https://[2000::7]:8443/x",
        ),
        (
            "http://192.0.2.7/",
            false,
            "192.0.2.7",
            false,
            80,
            "192.0.2.7",
            "http://192.0.2.7/",
        ),
        (
            "https://B\u{fc}cher.example:443/",
            true,
            "xn--bcher-kva.example",
            true,
            443,
            "xn--bcher-kva.example",
            "https://xn--bcher-kva.example/",
        ),
    ] {
        let asked = asked(url);
        assert_eq!(asked.secure, secure, "{url}");
        assert_eq!(asked.host, host, "{url}");
        assert_eq!(asked.domain, domain, "{url}");
        assert_eq!(asked.port, port, "{url}");
        assert_eq!(asked.authority, authority, "{url}");
        assert_eq!(asked.url.as_str(), sent, "{url}");
        assert_eq!(asked.target(), format!("{host}:{port}"));
        assert!(asked.headers.is_empty());
    }
}

#[test]
fn its_headers_are_carried_as_they_are() {
    let given = request(Method::Post, "https://api.example/")
        .header("Authorization", SecretText::plain("Bearer hunter2"))
        .header("X-Test", SecretText::plain("a"))
        .header("X-Test", SecretText::plain("b"));
    let asked = Asked::of(&given).ok().unwrap();
    let header = |name: &str, value: &str| (name.to_owned(), value.as_bytes().to_vec());
    assert_eq!(
        asked.headers,
        [
            header("Authorization", "Bearer hunter2"),
            header("X-Test", "a"),
            header("X-Test", "b"),
        ]
    );
}

#[test]
fn what_the_host_cannot_keep_or_cannot_read_is_refused() {
    let held = Request {
        addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
        ..request(Method::Get, "https://api.example/")
    };
    assert_eq!(
        refused(&held).as_deref(),
        Some("it is held to addresses, and this host looks names up itself")
    );
    for unread in ["/path", "http://", "https://:443/"] {
        assert_eq!(
            refused(&request(Method::Get, unread)).as_deref(),
            Some("its URL cannot be read"),
            "{unread}"
        );
    }
    for other in [
        "ftp://files.example/a",
        "ws://api.example/",
        "file:///etc/passwd",
    ] {
        assert_eq!(
            refused(&request(Method::Get, other)).as_deref(),
            Some("Fastly sends HTTP and HTTPS alone"),
            "{other}"
        );
    }
    // What no client sends is refused as every client refuses it, first.
    for unsent in [
        Request {
            addresses: Some(Vec::new()),
            ..request(Method::Get, "/path").header("X-Test", SecretText::plain("a\r\nb"))
        },
        Request {
            addresses: Some(Vec::new()),
            ..request(Method::Get, "/path")
        },
    ] {
        assert_eq!(Asked::of(&unsent).err(), unsent.unsendable(), "{unsent}");
    }
}

#[test]
fn a_backend_is_named_by_all_that_makes_it_another() {
    assert_eq!(
        asked("https://api.example/a?b").backend(LIMITS),
        ("1000ms 30000ms https://api.example:443".to_owned(), true)
    );
    assert_eq!(
        asked("http://[2000::7]:8080/").backend(LIMITS),
        ("1000ms 30000ms http://[2000::7]:8080".to_owned(), true)
    );
    let brief = Limits {
        connect_ms: 1,
        total_ms: 400,
    };
    assert_eq!(
        asked("http://127.0.0.1:9/").backend(brief),
        ("1ms 400ms http://127.0.0.1:9".to_owned(), true)
    );
}

#[test]
fn a_name_longer_than_fastly_takes_is_cut_at_the_end_of_the_host() {
    // The name of a host of `length` bytes, and whether it is whole.
    let named = |length: usize| {
        let host = format!("a.{}", "b".repeat(length - 2));
        asked(&format!("https://{host}/")).backend(LIMITS)
    };
    let around = MOST_NAME_BYTES - "1000ms 30000ms https://".len() - ":443".len();
    let (name, whole) = named(around);
    assert_eq!((name.len(), whole), (MOST_NAME_BYTES, true));
    assert!(name.ends_with(":443"), "{name}");
    let (name, whole) = named(around + 1);
    assert_eq!((name.len(), whole), (MOST_NAME_BYTES, false));
    assert!(name.starts_with("1000ms 30000ms https://a.bbb"), "{name}");
    assert!(name.ends_with("bbb:44"), "{name}");
}

#[test]
fn the_limits_are_a_policy_s_rounded_up_and_held_to_what_fastly_counts() {
    let policy = |connect: Duration, total: Duration| Policy {
        connect: Timeout::new(connect).unwrap(),
        total: Timeout::new(total).unwrap(),
        ..Policy::STANDARD
    };
    let limits = Limits::of(&policy(
        Duration::from_micros(1500),
        Duration::from_secs(30),
    ));
    let expected = Limits {
        connect_ms: 2,
        total_ms: 30_000,
    };
    assert_eq!(limits, expected);
    let long = Duration::from_millis(u64::from(u32::MAX) + 1);
    let limits = Limits::of(&policy(long, long));
    let expected = Limits {
        connect_ms: u32::MAX,
        total_ms: u32::MAX,
    };
    assert_eq!(limits, expected);
}
