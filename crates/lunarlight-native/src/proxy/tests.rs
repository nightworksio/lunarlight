use std::collections::BTreeMap;

use lunarlight_egress::Pin;
use lunarlight_http::Authorization;

use super::*;

fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: BTreeMap<String, String> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

fn named(proxy: Proxy) -> Policy {
    Policy {
        proxy,
        ..Policy::STANDARD
    }
}

fn from(pairs: &[(&str, &str)]) -> Proxies {
    Proxies::of(&named(Proxy::Environment), environment(pairs)).unwrap()
}

fn at(url: &str) -> Result<Proxies, BuildError> {
    Proxies::of(&named(Proxy::At(SecretText::plain(url))), environment(&[]))
}

/// Where a connection that carries `carrying` to `host` on `port` goes:
/// the proxy's host and port, or nowhere but the host.
fn goes(proxies: &Proxies, carrying: Carrying, host: &str, port: u16) -> Option<(String, u16)> {
    let reached = proxies.through(carrying, host, port)?;
    Some((reached.host().to_owned(), reached.port()))
}

#[test]
fn no_proxy_is_used_where_none_is_named() {
    let named_one = environment(&[("HTTPS_PROXY", "http://p:1")]);
    let direct = Proxies::of(&named(Proxy::Direct), named_one).unwrap();
    assert!(direct.is_empty());
    assert!(from(&[]).is_empty());
    assert!(from(&[("HTTPS_PROXY", ""), ("ALL_PROXY", ""), ("HTTP_PROXY", "")]).is_empty());
    assert_eq!(direct.each().count(), 0);
}

#[test]
fn a_pinned_policy_takes_no_proxy_from_the_environment() {
    let policy = Policy {
        pins: Some(vec![Pin::new([7; 32])]),
        ..named(Proxy::Environment)
    };
    let proxies = Proxies::of(&policy, environment(&[("ALL_PROXY", "http://p:1")])).unwrap();
    assert!(proxies.is_empty());
}

#[test]
fn a_proxy_the_environment_names_without_a_scheme_is_reached_as_an_http_one() {
    let proxies = from(&[("HTTPS_PROXY", "proxy.example:3128")]);
    let reached = proxies
        .through(Carrying::Https, "api.example", 443)
        .unwrap();
    assert_eq!((reached.host(), reached.port()), ("proxy.example", 3128));
    assert!(!reached.secured());
    assert_eq!(*reached.url().expose(), "http://proxy.example:3128");
    // A policy's own URL names its scheme.
    assert!(matches!(
        at("proxy.example:3128").err(),
        Some(BuildError::Proxy { .. })
    ));
}

#[test]
fn each_kind_of_connection_goes_through_the_proxy_named_for_it() {
    let proxies = from(&[
        ("all_proxy", "http://fallback.example:9"),
        ("HTTPS_PROXY", "http://secure.example:3128"),
        ("http_proxy", "http://plain.example:8080"),
    ]);
    assert_eq!(
        goes(&proxies, Carrying::Https, "api.example", 443),
        Some(("secure.example".to_owned(), 3128))
    );
    assert_eq!(
        goes(&proxies, Carrying::Http, "api.example", 80),
        Some(("plain.example".to_owned(), 8080))
    );
    assert_eq!(proxies.each().count(), 2);
    let fallen_back = from(&[("ALL_PROXY", "https://p.example")]);
    let reached = fallen_back.through(Carrying::Http, "api.example", 80);
    assert_eq!(
        reached.map(|reached| (reached.port(), reached.secured())),
        Some((443, true))
    );
    assert_eq!(fallen_back.each().count(), 1, "one URL is one proxy");
    let uppercase_first = from(&[
        ("HTTP_PROXY", "http://upper.example"),
        ("http_proxy", "http://lower.example"),
    ]);
    assert_eq!(
        goes(&uppercase_first, Carrying::Http, "api.example", 80),
        Some(("upper.example".to_owned(), 80))
    );
    let plain = uppercase_first.through(Carrying::Http, "api.example", 80);
    assert_eq!(plain.map(Proxied::secured), Some(false));
    // A proxy for either kind of connection alone is a proxy.
    assert!(!proxies.is_empty());
    assert!(!from(&[("HTTPS_PROXY", "http://p:1")]).is_empty());
    assert!(!from(&[("HTTP_PROXY", "http://p:1")]).is_empty());
}

#[test]
fn a_cgi_program_does_not_take_http_proxy_which_a_request_s_header_set() {
    let proxies = from(&[
        ("REQUEST_METHOD", "GET"),
        ("HTTP_PROXY", "http://attacker.example"),
        ("ALL_PROXY", "http://fallback.example"),
    ]);
    assert_eq!(
        goes(&proxies, Carrying::Http, "api.example", 80),
        Some(("fallback.example".to_owned(), 80))
    );
    let lower = from(&[
        ("REQUEST_METHOD", "GET"),
        ("HTTP_PROXY", "http://attacker.example"),
        ("http_proxy", "http://set.example"),
    ]);
    assert_eq!(
        goes(&lower, Carrying::Http, "api.example", 80),
        Some(("set.example".to_owned(), 80))
    );
}

#[test]
fn no_proxy_names_the_hosts_reached_directly_and_those_beneath_them() {
    let proxies = from(&[
        ("HTTPS_PROXY", "http://proxy.example:3128"),
        (
            "no_proxy",
            " .Internal.example, localhost,,*.svc.example,rooted.example.",
        ),
    ]);
    for host in [
        "internal.example",
        "db.internal.example",
        "LOCALHOST",
        "localhost.",
        "a.svc.example",
        "svc.example",
        "rooted.example",
    ] {
        assert_eq!(goes(&proxies, Carrying::Https, host, 443), None, "{host}");
    }
    for host in ["xinternal.example", "smtp.example", "internal.example.org"] {
        assert!(
            goes(&proxies, Carrying::Https, host, 443).is_some(),
            "{host}"
        );
    }
    let everything = from(&[("ALL_PROXY", "http://p.example"), ("NO_PROXY", "*")]);
    assert_eq!(goes(&everything, Carrying::Http, "smtp.example", 25), None);
    let uppercase_first = from(&[
        ("ALL_PROXY", "http://p.example"),
        ("NO_PROXY", ""),
        ("no_proxy", "*"),
    ]);
    assert!(
        goes(&uppercase_first, Carrying::Http, "a.example", 80).is_some(),
        "an empty NO_PROXY is a list, of nothing"
    );
}

#[test]
fn no_proxy_matches_addresses_ranges_and_ports() {
    let proxies = from(&[
        ("ALL_PROXY", "http://proxy.example:3128"),
        (
            "NO_PROXY",
            "192.0.2.7, 10.0.0.1/8, fd00::/8, [2001:db8::1]:8443, mail.example:587, 198.51.100.1:25, ::2",
        ),
    ]);
    for (host, port) in [
        ("192.0.2.7", 443),
        ("10.200.0.1", 80),
        ("[fd12::1]", 443),
        ("fd12::1", 443),
        ("[2001:db8::1]", 8443),
        ("mail.example", 587),
        ("smtp.mail.example", 587),
        ("198.51.100.1", 25),
        ("::2", 80),
        ("::ffff:192.0.2.7", 443),
    ] {
        assert_eq!(
            goes(&proxies, Carrying::Https, host, port),
            None,
            "{host}:{port}"
        );
    }
    for (host, port) in [
        ("192.0.2.8", 443),
        ("11.0.0.1", 80),
        ("[2001:db8::1]", 443),
        ("mail.example", 465),
        ("198.51.100.1", 587),
        // A name is never an address it stands for: nothing is looked up.
        ("ten.example", 80),
    ] {
        assert!(
            goes(&proxies, Carrying::Https, host, port).is_some(),
            "{host}:{port}"
        );
    }
}

#[test]
fn an_entry_that_can_be_read_as_none_matches_nothing() {
    for list in [
        "10.0.0.0/33",
        "10.0.0.0/x",
        "mail.example:70000",
        "mail.example:",
        "mail.example:+25",
        "[::1]x",
        "[::1]:x",
        "[::1]:",
        "[]:80",
        ":80",
        ".",
        "*.",
    ] {
        assert_eq!(entries(list), [], "{list}");
    }
    assert_eq!(
        entries("127.1"),
        [Entry::Name {
            listed: "127.1".to_owned(),
            at: None
        }],
        "an address written otherwise than as one is is a name, which no address is"
    );
    assert_eq!(
        entries("mail.example:0587, [::1]:25"),
        [
            Entry::Name {
                listed: "mail.example".to_owned(),
                at: Some(587)
            },
            Entry::Address {
                range: Range::read("::1").unwrap(),
                at: Some(25)
            }
        ],
        "a host and its port are read as a URL's are"
    );
    assert_eq!(
        entries("a:b:80"),
        [Entry::Name {
            listed: "a:b:80".to_owned(),
            at: None
        }],
        "two colons outside brackets are an address without a port, which this one is not"
    );
}

#[test]
fn a_proxy_s_user_is_sent_as_http_basic_and_never_shown() {
    let proxies = at("https://us%2Ber+1:p%40ss@[::1]:8080").unwrap();
    let reached = proxies
        .through(Carrying::Https, "api.example", 443)
        .unwrap();
    assert_eq!(reached.host(), "::1");
    assert!(reached.secured());
    let expected = Authorization::basic_header("us+er+1", &Secret::new("p@ss".to_owned()));
    assert_eq!(
        reached.authorization().map(SecretText::expose),
        expected.as_ref().map(SecretText::expose)
    );
    assert_eq!(
        reached.url().expose().as_str(),
        "https://us%2Ber+1:p%40ss@[::1]:8080"
    );
    assert_eq!(
        format!("{reached:?}"),
        "Proxied { host: \"::1\", port: 8080, secured: true, .. }"
    );
    assert_eq!(
        format!("{proxies:?}"),
        "Proxies { http: Some(Proxied { host: \"::1\", port: 8080, secured: true, .. }), \
         https: Some(Proxied { host: \"::1\", port: 8080, secured: true, .. }), bypassed: 0 }"
    );
    let at_its_url = proxies.through(Carrying::Http, "api.example", 80);
    assert_eq!(at_its_url.map(Proxied::port), Some(8080));
    let told_nothing = at("http://proxy.example").unwrap();
    let reached = told_nothing.through(Carrying::Https, "a.example", 443);
    assert!(reached.is_some_and(|reached| reached.authorization().is_none()));
}

#[test]
fn a_proxy_in_the_clear_is_told_who_asks_where_the_policy_sends_it_so() {
    let url = "http://mail:s3cret@proxy.example:3128";
    let expected = Authorization::basic_header("mail", &Secret::new("s3cret".to_owned()));
    let at = named(Proxy::At(SecretText::plain(url))).proxy_credentials_in_the_clear();
    let from_the_environment = named(Proxy::Environment).proxy_credentials_in_the_clear();
    let pairs: [(&str, &str); 2] = [("http_proxy", url), ("ALL_PROXY", url)];
    for (policy, pairs) in [(at, &[][..]), (from_the_environment, &pairs[..])] {
        let proxies = Proxies::of(&policy, environment(pairs)).unwrap();
        for carrying in [Carrying::Http, Carrying::Https] {
            let reached = proxies.through(carrying, "api.example", 443).unwrap();
            assert!(!reached.secured());
            assert_eq!(reached.port(), 3128);
            assert_eq!(
                reached.authorization().map(SecretText::expose),
                expected.as_ref().map(SecretText::expose)
            );
            assert!(!format!("{reached:?}").contains("s3cret"));
        }
    }
    // It lets a user cross in the clear, and changes nothing else of what
    // a proxy's URL may be.
    let clear = |url: &str| {
        let policy = named(Proxy::At(SecretText::plain(url))).proxy_credentials_in_the_clear();
        Proxies::of(&policy, environment(&[])).err()
    };
    let unsendable = "its user cannot be sent".to_owned();
    assert_eq!(
        clear("http://a%3Ab:c@proxy.example"),
        Some(BuildError::Proxy { reason: unsendable })
    );
    let unread = "a tunnel is asked of an http or https proxy alone".to_owned();
    assert_eq!(
        clear("socks5://mail:s3cret@proxy.example"),
        Some(BuildError::Proxy { reason: unread })
    );
    let anonymous = clear("http://proxy.example");
    assert_eq!(anonymous, None);
}

#[test]
fn a_proxy_that_cannot_be_used_says_why_without_its_url() {
    let clear = "its user would be sent in the clear, so it is reached over https or told no user";
    for (url, why) in [
        ("not a url", "its URL cannot be read"),
        (
            "socks5://proxy.example",
            "a tunnel is asked of an http or https proxy alone",
        ),
        ("http:/", "its URL cannot be read"),
        ("http://mail:s3cret@proxy.example", clear),
        ("http://mail@proxy.example", clear),
        ("https://a%3Ab:c@proxy.example", "its user cannot be sent"),
    ] {
        let reason = why.to_owned();
        assert_eq!(at(url).err(), Some(BuildError::Proxy { reason }), "{url}");
    }
    let from_the_environment = Proxies::of(
        &named(Proxy::Environment),
        environment(&[("http_proxy", "http://mail:s3cret@proxy.example")]),
    );
    let reason = clear.to_owned();
    assert_eq!(
        from_the_environment.err(),
        Some(BuildError::Proxy { reason })
    );
}
