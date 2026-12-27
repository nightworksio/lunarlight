use lunarlight_said::Says as _;

use super::*;

fn fault(text: &str, plain: Plain) -> Option<Fault> {
    Base::new(text, plain).err().map(|error| error.reason())
}

#[test]
fn https_is_a_base_wherever_it_points() {
    for text in [
        "https://api.example",
        "https://api.example/",
        "https://Git.Example:443/api/v4/",
        "https://[::1]:8443/x",
        "https://10.0.0.1",
    ] {
        for plain in [Plain::Refused, Plain::Loopback, Plain::Allowed] {
            let base = Base::new(text, plain).unwrap();
            assert_eq!(base.as_str(), text);
            assert_eq!(base.to_string(), text);
            assert!(!base.is_plain());
        }
    }
}

#[test]
fn plain_http_goes_only_where_it_is_allowed() {
    let loopback = [
        "http://localhost:8080/realms/test",
        "http://LOCALHOST/token",
        "http://127.0.0.1/token",
        "http://[::1]:9000/token",
    ];
    let elsewhere = [
        "http://server.example.com/token",
        "http://localhost.example.com/token",
        "http://127.0.0.2/token",
        "http://keycloak:8080/realms/test",
    ];
    for text in loopback {
        assert_eq!(fault(text, Plain::Refused), Some(Fault::Plain), "{text}");
        assert!(Base::new(text, Plain::Loopback).unwrap().is_plain());
        assert_eq!(fault(text, Plain::Allowed), None, "{text}");
    }
    for text in elsewhere {
        assert_eq!(fault(text, Plain::Refused), Some(Fault::Plain), "{text}");
        assert_eq!(fault(text, Plain::Loopback), Some(Fault::Plain), "{text}");
        assert_eq!(fault(text, Plain::Allowed), None, "{text}");
    }
    assert_eq!(Plain::default(), Plain::Refused);
}

#[test]
fn each_fault_is_named() {
    for (text, expected) in [
        ("https://api.example/a b", Fault::Character),
        ("https://bücher.example", Fault::HostNotAscii),
        ("https://server.bücher.example", Fault::HostNotAscii),
        ("https://bücher.example:8443/a b", Fault::HostNotAscii),
        ("https://user:pass@bücher.example/", Fault::HostNotAscii),
        ("https://bücher@api.example", Fault::Character),
        ("https://bücher:pass@api.example", Fault::Character),
        ("https://api.example:８０", Fault::Character),
        ("https://api.example/bücher", Fault::Character),
        ("https://api.example?q=bücher", Fault::Character),
        ("bücher.example", Fault::Character),
        ("", Fault::Scheme),
        ("ftp://api.example", Fault::Scheme),
        ("HTTPS://api.example", Fault::Scheme),
        ("https:/api.example", Fault::Scheme),
        ("api.example/v1", Fault::Scheme),
        ("https://user@api.example", Fault::Login),
        ("https://:pass@api.example", Fault::Login),
        ("http://user:pass@localhost", Fault::Login),
        ("https://", Fault::Host),
        ("https:///v1", Fault::Host),
        ("https://[]/v1", Fault::Host),
        ("https://[::1", Fault::Host),
        ("https://[::1]x", Fault::Host),
        ("https://api.example:", Fault::Host),
        ("https://api.example:80a", Fault::Host),
        ("https://api.example/?tenant=a", Fault::Query),
        ("https://api.example/#top", Fault::Fragment),
        ("https://api.example/?a#top", Fault::Fragment),
    ] {
        assert_eq!(fault(text, Plain::Allowed), Some(expected), "{text}");
    }
}

#[test]
fn an_endpoint_keeps_its_query() {
    let endpoint = Base::endpoint("http://localhost:8080/token?tenant=a", Plain::Loopback).unwrap();
    assert_eq!(endpoint.query(), Some("tenant=a"));
    assert_eq!(endpoint.path(), "/token");
    assert!(!endpoint.is_origin());
    let refused = Base::endpoint("https://api.example/token?a#b", Plain::Refused);
    assert_eq!(refused.unwrap_err().reason(), Fault::Fragment);
}

#[test]
fn a_base_is_an_origin_where_it_has_no_path() {
    for (text, origin) in [
        ("https://registry.example", true),
        ("https://registry.example/", true),
        ("https://registry.example/v2", false),
    ] {
        assert_eq!(Base::new(text, Plain::Refused).unwrap().is_origin(), origin);
    }
}

#[test]
fn a_url_is_below_a_base_of_its_origin_and_path() {
    let base = Base::new("https://Git.Example:443/api/v4/", Plain::Refused).unwrap();
    assert_eq!(base.origin(), "https://git.example");
    assert_eq!(base.path(), "/api/v4/");
    for (url, below) in [
        ("https://git.example/api/v4/projects", true),
        ("https://GIT.example:443/api/v4/projects?page=2", true),
        ("https://user@git.example/api/v4/x", false),
        ("https://user:pass@git.example/api/v4/x", false),
        ("https://git.example/api/v4/", true),
        ("https://git.example/api/v4", false),
        ("https://git.example/api/v40/x", false),
        ("https://git.example/api/x", false),
        ("http://git.example/api/v4/x", false),
        ("https://git.example:8443/api/v4/x", false),
        ("https://other.example/api/v4/x", false),
        ("/api/v4/x", false),
    ] {
        assert_eq!(base.holds(url), below, "{url}");
    }
    let root = Base::new("https://api.github.com", Plain::Refused).unwrap();
    assert!(root.holds("https://api.github.com/repos"));
    assert!(!root.holds("https://api.github.com"));
}

#[test]
fn an_origin_is_written_one_way() {
    for (url, origin) in [
        (
            "HTTPS://Blobs.Example:443/x?y",
            Some("https://blobs.example"),
        ),
        ("http://h.example:8080/", Some("http://h.example:8080")),
        ("http://h.example:80/", Some("http://h.example")),
        ("http://h.example:0080", Some("http://h.example")),
        ("https://h.example:000", Some("https://h.example:0")),
        ("https://user:pass@h.example/", Some("https://h.example")),
        ("https://[::1]:5000/v2/", Some("https://[::1]:5000")),
        ("ftp://h.example/", None),
        ("/relative", None),
        ("https:no-authority", None),
        ("https://:8080", None),
        ("https://h.example:x", None),
    ] {
        assert_eq!(origin_of(url).as_deref(), origin, "{url}");
    }
}

#[test]
fn an_error_names_its_fault_and_never_the_text() {
    let error = Base::new("https://user:hunter2@api.example", Plain::Refused).unwrap_err();
    assert_eq!(error.kind(), "login");
    assert_eq!(error.to_string(), "the URL has a login in it");
    assert!(!format!("{error:?}").contains("hunter2"));
    for (fault, kind) in [
        (Fault::Character, "character"),
        (Fault::HostNotAscii, "host_not_ascii"),
        (Fault::Scheme, "scheme"),
        (Fault::Plain, "plain"),
        (Fault::Login, "login"),
        (Fault::Host, "host"),
        (Fault::Query, "query"),
        (Fault::Fragment, "fragment"),
    ] {
        assert_eq!(fault.kind(), kind);
        assert!(fault.to_string().starts_with("the URL "));
        let error = BaseError { fault };
        assert_eq!(fault.said().id(), format!("http.base.{kind}"));
        assert_eq!(error.said().id(), fault.said().id());
        assert_eq!(error.to_string(), fault.to_string());
    }
}

#[test]
fn a_host_past_ascii_is_told_how_to_be_written() {
    let refused = Base::new("https://bücher.example", Plain::Refused).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives"
    );
    let ascii = Base::new("https://xn--bcher-kva.example", Plain::Refused).unwrap();
    assert_eq!(ascii.origin(), "https://xn--bcher-kva.example");
}

#[test]
fn a_url_led_to_shows_its_origin_alone() {
    for (url, redacted) in [
        (
            "https://blobs.example/a?sig=s3cr3t",
            "https://blobs.example[REDACTED:a URL the service led to]",
        ),
        (
            "https://blobs.example",
            "https://blobs.example[REDACTED:a URL the service led to]",
        ),
        (
            "http://h.example:8080/x",
            "http://h.example:8080[REDACTED:a URL the service led to]",
        ),
        (
            "https://[::1]:8443/x",
            "https://[::1]:8443[REDACTED:a URL the service led to]",
        ),
        // The scheme's own port is no part of the origin, and is held.
        (
            "https://blobs.example:443/a",
            "https://blobs.example[REDACTED:a URL the service led to]",
        ),
        // Not as the origin is written: held whole.
        (
            "HTTPS://blobs.example/a",
            "[REDACTED:a URL the service led to]",
        ),
        (
            "https://Blobs.example/a",
            "[REDACTED:a URL the service led to]",
        ),
        (
            "https://user:pw@blobs.example/a",
            "[REDACTED:a URL the service led to]",
        ),
        ("data:text/plain,x", "[REDACTED:a URL the service led to]"),
        ("ftp://h.example/x", "[REDACTED:a URL the service led to]"),
        ("/relative", "[REDACTED:a URL the service led to]"),
        ("", "[REDACTED:a URL the service led to]"),
    ] {
        let shown = led(url, LED);
        assert_eq!(shown.redacted(), redacted, "{url}");
        assert_eq!(shown.expose().as_str(), url);
        // Its secret is named, for a caller that refuses one with no name.
        let names: Vec<_> = shown
            .segments()
            .iter()
            .filter_map(|segment| match segment {
                lunarlight_secret::Segment::Secret(secret) => Some(secret.name()),
                lunarlight_secret::Segment::Plain(_) => None,
            })
            .collect();
        assert_eq!(names, [Some(LED)], "{url}");
    }
}

#[test]
fn a_port_is_16_bits_with_any_zeros_before_it() {
    for port in [
        "0",
        "1",
        "443",
        "65535",
        "065535",
        "0000000000000000000080",
        "00",
    ] {
        let text = format!("https://api.example:{port}/v1");
        assert_eq!(fault(&text, Plain::Refused), None, "{text}");
    }
    let long = "9".repeat(40);
    for port in ["65536", "99999", "100000", "4294967297", long.as_str()] {
        let text = format!("https://api.example:{port}/v1");
        assert_eq!(fault(&text, Plain::Refused), Some(Fault::Host), "{text}");
        assert_eq!(origin_of(&text), None, "{text}");
    }
    assert_eq!(
        origin_of("https://api.example:065535/").as_deref(),
        Some("https://api.example:65535")
    );
    assert_eq!(
        fault("https://[::1]:65536/", Plain::Refused),
        Some(Fault::Host)
    );
}

#[test]
fn a_url_two_readers_split_apart_has_no_origin() {
    for url in [
        // A WHATWG reader ends the authority at the `\`, and sends this to
        // `evil.example`.
        "https://evil.example\\@hub.docker.com/v2/x?page=2",
        "https://evil.example\\@hub.docker.com",
        "HTTP://evil.example\\@hub.docker.com/",
        "https://hub.docker.com\\@evil.example/",
        "https://hub.docker.com\\evil/",
        "https://\\evil.example/",
        "https://user:pa\\ss@hub.docker.com/",
        // A tab or a newline is dropped by one reader and kept by the other.
        "https://evil.example\t@hub.docker.com/",
        "https://evil.example\n@hub.docker.com/",
        "https://evil.example\r@hub.docker.com/",
        "https://hub.docker.com\t/v2/",
        "https://hub.docker\n.com/v2/",
        "https://hub.docker.com:44\t3/",
        "https://hub.docker.com /v2/",
        "https://hüb.docker.com/v2/",
        "https://hub.docker.com\u{0}/v2/",
        // A host written as a name with a `%` is decoded by one reader.
        "https://evil.example%5C@hub.docker.com%2F/",
        "https://hub%2edocker.com/v2/",
        "https://evil.example%2F@/",
        "https://evil.example%40hub.docker.com/",
        // A byte no domain holds, which one reader refuses.
        "https://hub<docker.com/",
        "https://hub>docker.com/",
        "https://hub^docker.com/",
        "https://hub|docker.com/",
        "https://hub[docker.com/",
        "https://hub]docker.com/",
        "https://a[b:80]/",
        // An address in brackets with more than an address's characters.
        "https://[::1%25eth0]/",
        "https://[v1.x]/",
        "https://[::1\\]/",
    ] {
        assert_eq!(origin_of(url), None, "{url:?}");
        assert_eq!(
            led(url, LED).redacted(),
            "[REDACTED:a URL the service led to]",
            "{url:?}"
        );
    }
}

#[test]
fn a_url_two_readers_split_alike_keeps_its_origin() {
    for (url, origin) in [
        // An `@` in the path, the query or the fragment is no login.
        (
            "https://hub.docker.com/@evil.example",
            "https://hub.docker.com",
        ),
        (
            "https://hub.docker.com/x\\@evil.example",
            "https://hub.docker.com",
        ),
        (
            "https://hub.docker.com?@evil.example",
            "https://hub.docker.com",
        ),
        (
            "https://hub.docker.com#@evil.example",
            "https://hub.docker.com",
        ),
        (
            "https://evil.example/\\@hub.docker.com",
            "https://evil.example",
        ),
        (
            "https://evil.example?\\@hub.docker.com",
            "https://evil.example",
        ),
        // A login, ended by its last `@` in both readings.
        (
            "https://evil.example@hub.docker.com/",
            "https://hub.docker.com",
        ),
        ("https://a@b@hub.docker.com/", "https://hub.docker.com"),
        (
            "https://user%5C:p%40ss@hub.docker.com/",
            "https://hub.docker.com",
        ),
        ("https://u[s]e^r@hub.docker.com/", "https://hub.docker.com"),
        // What follows the path is no host, whatever it holds.
        ("https://hub.docker.com/v2/\tx y", "https://hub.docker.com"),
        ("https://[2001:DB8::1]:8443/", "https://[2001:db8::1]:8443"),
        ("https://[::ffff:127.0.0.1]/", "https://[::ffff:127.0.0.1]"),
    ] {
        assert_eq!(origin_of(url).as_deref(), Some(origin), "{url:?}");
    }
}

#[test]
fn a_url_a_client_sends_elsewhere_is_below_no_base() {
    let base = Base::new("https://hub.docker.com/v2", Plain::Refused).unwrap();
    for url in [
        "https://evil.example\\@hub.docker.com/v2/x?page=2",
        "https://evil.example\t@hub.docker.com/v2/x",
        "https://hub.docker.com\\@evil.example/v2/x",
        // The same origin, and a path a client sends as another.
        "https://hub.docker.com/v2/../admin",
        "https://hub.docker.com/v2/./x",
        "https://hub.docker.com/v2/..",
        "https://hub.docker.com/v2/%2e%2E/admin",
        "https://hub.docker.com/v2/.%2e/admin",
        "https://hub.docker.com/v2/%2E./admin",
        "https://hub.docker.com/v2/%2e",
        "https://hub.docker.com/v2/x/..\\..\\..\\admin",
        "https://hub.docker.com/v2/.\t./admin",
        "https://hub.docker.com/v2/\n",
        "https://hub.docker.com/v2/r\u{e9}po",
        // A login, which a client sends on as a credential of its own; an
        // encoded `\` is a login's to both readers.
        "https://user@hub.docker.com/v2/x",
        "https://evil.example%5C@hub.docker.com/v2/x",
    ] {
        assert!(!base.holds(url), "{url:?}");
    }
    for url in [
        "https://hub.docker.com/v2/x?page=2",
        "https://hub.docker.com/v2/x?next=..\\..\\@evil.example",
        "https://hub.docker.com/v2/x#..",
        "https://hub.docker.com/v2/...",
        "https://hub.docker.com/v2/.x/..y",
        "https://hub.docker.com/v2/%2e%2e%2e",
        "https://hub.docker.com/v2/a%2Fb",
    ] {
        assert!(base.holds(url), "{url:?}");
    }
}

#[test]
fn a_base_whose_host_a_client_reads_otherwise_is_refused() {
    for text in [
        "https://hub.docker.com\\evil",
        "https://\\hub.docker.com",
        "https://hub%2edocker.com",
        "https://hub|docker.com/v2",
        "https://[::1%25lo]:5000",
        "https://[fe80::1]x",
    ] {
        assert_eq!(fault(text, Plain::Allowed), Some(Fault::Host), "{text:?}");
    }
    assert_eq!(
        fault("https://evil.example\\@hub.docker.com", Plain::Allowed),
        Some(Fault::Login)
    );
    assert_eq!(fault("https://[2001:db8::1]:5000/v2", Plain::Refused), None);
}

#[test]
fn an_authority_is_split_into_its_host_and_port_one_way() {
    for (authority, read) in [
        ("api.example", ("api.example", None)),
        ("api.example:8443", ("api.example", Some(8443))),
        ("api.example:0", ("api.example", Some(0))),
        ("api.example:000", ("api.example", Some(0))),
        ("api.example:0000065535", ("api.example", Some(65_535))),
        ("[::1]", ("[::1]", None)),
        ("[::1]:8443", ("[::1]", Some(8443))),
        ("[2001:db8::7]:80", ("[2001:db8::7]", Some(80))),
        ("[v1.x]", ("[v1.x]", None)),
        ("a", ("a", None)),
    ] {
        assert_eq!(host_and_port(authority), Ok(read), "{authority}");
    }
    for (authority, refused) in [
        // The host ends at its first `:`, and what follows is no port.
        ("a:b:80", AuthorityError::Port),
        ("::1", AuthorityError::Host),
        ("api.example:", AuthorityError::Port),
        ("api.example:65536", AuthorityError::Port),
        ("api.example:100000", AuthorityError::Port),
        ("api.example:0000065536", AuthorityError::Port),
        ("api.example:+80", AuthorityError::Port),
        ("api.example:8a", AuthorityError::Port),
        ("api.example: 80", AuthorityError::Port),
        ("[::1]x", AuthorityError::Port),
        ("[::1]:", AuthorityError::Port),
        ("[::1]:x", AuthorityError::Port),
        ("[::1]]:80", AuthorityError::Port),
        // What follows the brackets is read before what is in them.
        ("[]x", AuthorityError::Port),
        ("", AuthorityError::Host),
        (":443", AuthorityError::Host),
        ("[::1", AuthorityError::Host),
        ("[]", AuthorityError::Host),
        ("[]:80", AuthorityError::Host),
    ] {
        assert_eq!(host_and_port(authority), Err(refused), "{authority}");
    }
}

#[test]
fn a_host_loses_the_brackets_of_an_address_and_keeps_any_other() {
    for (host, bare) in [
        ("[::1]", "::1"),
        ("[2001:db8::7]", "2001:db8::7"),
        ("[]", ""),
        ("api.example", "api.example"),
        ("::1", "::1"),
        ("[::1", "[::1"),
        ("::1]", "::1]"),
        ("", ""),
    ] {
        assert_eq!(bracketed(host).is_some(), host != bare, "{host}");
        assert_eq!(unbracketed(host), bare, "{host}");
    }
}

#[test]
fn an_authority_s_error_names_its_part_alone() {
    for (error, kind, said) in [
        (
            AuthorityError::Host,
            "host",
            "the authority has no host that can be read",
        ),
        (
            AuthorityError::Port,
            "port",
            "the authority has a port that is not a number up to 65535",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
    }
}

#[test]
fn graphql_is_asked_where_the_rest_api_s_version_would_be() {
    for (base, version, graphql) in [
        ("https://api.example", "v3", "https://api.example/graphql"),
        ("https://api.example/", "v3", "https://api.example/graphql"),
        (
            "https://ghe.example/api/v3",
            "v3",
            "https://ghe.example/api/graphql",
        ),
        (
            "https://git.example/api/v4",
            "v4",
            "https://git.example/api/graphql",
        ),
        (
            "https://git.example/gitlab/api/v4//",
            "v4",
            "https://git.example/gitlab/api/graphql",
        ),
        // Another version, or a segment that only ends in it, is kept.
        (
            "https://git.example/api/v3",
            "v4",
            "https://git.example/api/v3/graphql",
        ),
        (
            "https://git.example/api/xv4",
            "v4",
            "https://git.example/api/xv4/graphql",
        ),
        (
            "https://git.example/api/V4",
            "v4",
            "https://git.example/api/V4/graphql",
        ),
        // The version alone is the whole path.
        (
            "https://api.example/v3",
            "v3",
            "https://api.example/graphql",
        ),
        // A host is no version, however it is named.
        ("https://v3", "v3", "https://v3/graphql"),
        ("http://v3:8080", "v3", "http://v3:8080/graphql"),
        // No version names nothing to take off.
        (
            "https://api.example/rest/",
            "",
            "https://api.example/rest/graphql",
        ),
        // A query and a fragment are left out.
        (
            "https://api.example/api/v1?x=1",
            "v1",
            "https://api.example/api/graphql",
        ),
        (
            "https://api.example/api/v1#top",
            "v1",
            "https://api.example/api/graphql",
        ),
        (
            "https://Api.Example:443/API/v1",
            "v1",
            "https://Api.Example:443/API/graphql",
        ),
    ] {
        assert_eq!(graphql_endpoint(base, version), graphql, "{base} {version}");
    }
}

/// What is held of a URL written from a secret is bound as the secret was,
/// whether its origin is shown or all of it is held.
#[test]
fn a_url_written_from_a_bound_secret_stays_bound() {
    let hook: Secret<String> = Secret::named("HOOK_URL", "https://hooks.example/T/x");
    let hook = hook.only_to(["hooks.example"]).unwrap();
    let shown = led_from(&hook, hook.expose(), LED);
    assert_eq!(shown, {
        let held: Secret<String> = Secret::named(LED, "/T/x");
        let held = held.only_to(["hooks.example"]).unwrap();
        SecretText::plain("https://hooks.example").and_secret(held)
    });
    let added = led_from(&hook, "https://hooks.example/T/x/messages/1", LED);
    assert_eq!(added.bound().as_ref(), hook.bound());
    assert_eq!(
        added.redacted(),
        led("https://hooks.example/T/x/messages/1", LED).redacted()
    );
    let whole = led_from(&hook, "HTTPS://hooks.example/T/x", LED);
    assert_eq!(whole.redacted(), "[REDACTED:a URL the service led to]");
    assert_eq!(whole.bound().as_ref(), hook.bound());
    // From a secret bound to nothing it is what `led` writes.
    let free: Secret<String> = Secret::named("HOOK_URL", "https://hooks.example/T/x");
    for url in ["https://hooks.example/T/x", "HTTPS://hooks.example/T/x"] {
        assert_eq!(led_from(&free, url, LED), led(url, LED), "{url}");
    }
}

#[test]
fn a_base_is_shown_without_the_query_of_an_endpoint() {
    let base = Base::endpoint("https://a.example/v1?token=given", Plain::Refused).unwrap();
    assert_eq!(
        format!("{base:?}"),
        r#"Base("https://a.example/v1?[REDACTED]")"#
    );
    assert_eq!(base.to_string(), "https://a.example/v1?token=given");
}
