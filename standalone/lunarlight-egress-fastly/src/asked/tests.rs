use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use lunarlight_egress::Timeout;
use lunarlight_http::Method;
use lunarlight_secret::SecretText;
use lunarlight_testkit::exchange::refusal;

use super::*;

fn request(method: Method, url: &str) -> Request {
    Request::new(method, SecretText::plain(url))
}

fn asked(url: &str) -> Asked {
    Asked::of(&request(Method::Get, url)).ok().unwrap()
}

/// Why `request` is refused, where it is, as a refusal.
fn refused(request: &Request) -> Option<String> {
    refusal(Asked::of(request))
}

const LIMITS: Limits = Limits {
    connect_ms: 1000,
    wait_ms: 30_000,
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
        assert_eq!(asked.headers, []);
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
    // The URL Standard reads an A-label as written, and Fastly's library
    // reads it through IDNA, which refuses one that writes no name.
    assert_eq!(
        refused(&request(Method::Get, "https://xn--a.example/")).as_deref(),
        Some("Fastly's library cannot read its URL")
    );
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
        "1000ms 30000ms https://api.example:443"
    );
    assert_eq!(
        asked("http://[2000::7]:8080/").backend(LIMITS),
        "1000ms 30000ms http://[2000::7]:8080"
    );
    let brief = Limits {
        connect_ms: 1,
        wait_ms: 400,
    };
    assert_eq!(
        asked("http://127.0.0.1:9/").backend(brief),
        "1ms 400ms http://127.0.0.1:9"
    );
}

#[test]
fn a_name_longer_than_fastly_takes_is_cut_at_the_end_of_the_host() {
    // The name of a host of `length` bytes.
    let named = |length: usize| {
        let host = format!("a.{}", "b".repeat(length - 2));
        asked(&format!("https://{host}/")).backend(LIMITS)
    };
    let around = MOST_NAME_BYTES - "1000ms 30000ms https://".len() - ":443".len();
    let name = named(around);
    assert_eq!(name.len(), MOST_NAME_BYTES);
    assert!(name.ends_with(":443"), "{name}");
    let name = named(around + 1);
    assert_eq!(name.len(), MOST_NAME_BYTES);
    assert!(name.starts_with("1000ms 30000ms https://a.bbb"), "{name}");
    assert!(name.ends_with("bbb:44"), "{name}");
    // Two hosts that differ past the cut share the name.
    let other = format!("https://a.{}c/", "b".repeat(around + 3));
    assert_eq!(asked(&other).backend(LIMITS), named(around + 6));
}

#[test]
fn a_backend_reaches_the_origin() {
    let reach = asked("https://api.example/a").reach();
    assert_eq!(
        reach,
        Reach {
            dynamic: true,
            host: "api.example".to_owned(),
            port: 443,
            secure: true,
            host_override: Some(b"api.example".to_vec()),
        }
    );
    let reach = asked("http://[2000::7]:8080/").reach();
    assert_eq!(reach.host, "[2000::7]");
    assert_eq!(reach.host_override.as_deref(), Some(&b"[2000::7]:8080"[..]));
}

#[test]
fn a_backend_under_the_origin_s_name_that_reaches_elsewhere_is_refused() {
    // Where a backend found under the name of `https://api.example/` with
    // these limits may lead, or what it may send: each is refused, as only
    // the one this client would have made is used. The name is whole here,
    // and is no proof of where a backend found by it leads.
    let asked = asked("https://api.example/");
    assert_eq!(
        asked.backend(LIMITS),
        "1000ms 30000ms https://api.example:443"
    );
    let reach = asked.reach();
    assert_eq!(unusable(&asked, &reach), None);
    let elsewhere = [
        Reach {
            host: "elsewhere.example".to_owned(),
            ..reach.clone()
        },
        Reach {
            port: 8443,
            ..reach.clone()
        },
        Reach {
            secure: false,
            ..reach.clone()
        },
        Reach {
            host_override: Some(b"elsewhere.example".to_vec()),
            ..reach.clone()
        },
        Reach {
            host_override: Some(b"api.example:443".to_vec()),
            ..reach.clone()
        },
        Reach {
            host_override: None,
            ..reach.clone()
        },
    ];
    for found in elsewhere {
        assert_eq!(
            unusable(&asked, &found),
            Some("a backend of its name leads elsewhere"),
            "{found:?}"
        );
    }
}

#[test]
fn a_backend_of_the_service_s_settings_under_the_origin_s_name_is_refused() {
    // Fastly does not tell how a backend checks a certificate or what it
    // names in the handshake, so one the service's settings made is not
    // used even where all it tells is the origin's.
    let asked = asked("https://api.example/");
    let settled = Reach {
        dynamic: false,
        ..asked.reach()
    };
    assert_eq!(
        unusable(&asked, &settled),
        Some("a backend of its name is one of the service's settings")
    );
}

#[test]
fn the_limits_are_a_policy_s_rounded_up_and_held_to_what_fastly_counts() {
    let policy = |connect: Duration, idle: Duration, total: Duration| Policy {
        connect: Timeout::new(connect).unwrap(),
        idle: Timeout::new(idle).unwrap(),
        total: Some(Timeout::new(total).unwrap()),
        ..Policy::STANDARD
    };
    let limits = Limits::of(&policy(
        Duration::from_micros(1500),
        Duration::from_secs(30),
        Duration::from_secs(60),
    ));
    let expected = Limits {
        connect_ms: 2,
        wait_ms: 30_000,
    };
    assert_eq!(limits, expected);
    // No part of an answer is waited for longer than the whole.
    let second = Duration::from_secs(1);
    let limits = Limits::of(&policy(second, Duration::from_secs(30), second));
    assert_eq!(limits.wait_ms, 1000);
    let long = Duration::from_millis(u64::from(u32::MAX) + 1);
    let limits = Limits::of(&policy(long, long, long));
    let expected = Limits {
        connect_ms: u32::MAX,
        wait_ms: u32::MAX,
    };
    assert_eq!(limits, expected);
}

#[test]
fn a_backend_waits_to_connect_and_for_each_part_of_an_answer_as_the_limits_say() {
    assert_eq!(LIMITS.connect(), Duration::from_secs(1));
    assert_eq!(LIMITS.wait(), Duration::from_secs(30));
    let longest = Limits {
        connect_ms: u32::MAX,
        wait_ms: 7,
    };
    assert_eq!(
        longest.connect(),
        Duration::from_millis(u64::from(u32::MAX))
    );
    assert_eq!(longest.wait(), Duration::from_millis(7));
}
