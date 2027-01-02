use super::{Listening, NotHere, NotHereKind, stays_here};
use crate::{Headers, HostName};

/// What `listening` answers for a request with `headers`: nothing where it
/// is let through, and the kind it is refused for otherwise.
fn refused(listening: &Listening, headers: &[(&str, &str)]) -> Option<&'static str> {
    let headers = Headers::received(headers.iter().copied());
    listening
        .admits(&headers)
        .err()
        .map(|refused| refused.kind())
}

fn host(listening: &Listening, value: &str) -> Option<&'static str> {
    refused(listening, &[("Host", value)])
}

fn origin(listening: &Listening, value: &str) -> Option<&'static str> {
    refused(listening, &[("Host", "localhost:8080"), ("Origin", value)])
}

#[test]
fn loopback_names_and_addresses_are_here_at_the_port() {
    let here = Listening::here(8080);
    for value in [
        "localhost:8080",
        "LOCALHOST:8080",
        "localhost.:8080",
        "app.localhost:8080",
        "a.b.Localhost:8080",
        "127.0.0.1:8080",
        "127.8.9.1:8080",
        "[::1]:8080",
        "[::ffff:127.0.0.1]:8080",
        "localhost:08080",
    ] {
        assert_eq!(host(&here, value), None, "{value}");
    }
    assert_eq!(here.port(), 8080);
}

#[test]
fn a_rebound_name_an_other_port_or_an_address_elsewhere_is_refused() {
    let here = Listening::here(8080);
    for value in [
        "attacker.example:8080",
        "localhost.attacker.example:8080",
        "notlocalhost:8080",
        "localhost:8081",
        "localhost",
        "192.168.1.20:8080",
        "[2001:db8::1]:8080",
        "[127.0.0.1]:8080",
        "localhost:",
        "localhost:99999",
        ":8080",
        "local host:8080",
        "a_b.localhost:8080",
        "127.1:8080",
        "",
    ] {
        assert_eq!(host(&here, value), Some("host"), "{value:?}");
    }
}

#[test]
fn a_host_without_a_port_names_the_port_of_the_scheme_served() {
    assert_eq!(host(&Listening::here(80), "localhost"), None);
    assert_eq!(host(&Listening::here(443), "localhost"), Some("host"));
    assert_eq!(host(&Listening::here(443).encrypted(), "localhost"), None);
    assert_eq!(
        host(&Listening::here(80).encrypted(), "localhost"),
        Some("host")
    );
}

#[test]
fn offered_beyond_this_machine_an_address_is_here_and_a_name_is_not() {
    let beyond = Listening::here(8443).encrypted().beyond();
    assert_eq!(host(&beyond, "192.168.1.20:8443"), None);
    assert_eq!(host(&beyond, "[2001:db8::1]:8443"), None);
    assert_eq!(host(&beyond, "localhost:8443"), None);
    assert_eq!(host(&beyond, "box.lan:8443"), Some("host"));
    assert_eq!(host(&beyond, "192.168.1.20:8080"), Some("host"));
}

#[test]
fn a_name_given_is_here_on_this_machine_or_beyond_it() {
    let name = HostName::new("Box.Home.example").unwrap();
    let named = Listening::here(8443).named(name.clone());
    assert_eq!(host(&named, "box.home.example:8443"), None);
    assert_eq!(host(&named, "box.home.example.:8443"), None);
    assert_eq!(host(&named, "other.home.example:8443"), Some("host"));
    let beyond = Listening::here(8443).beyond().named(name);
    assert_eq!(host(&beyond, "box.home.example:8443"), None);
}

#[test]
fn held_strictly_two_addresses_and_the_names_are_here_with_their_port() {
    let strict = Listening::here(8080).strictly();
    for value in [
        "127.0.0.1:8080",
        "[::1]:8080",
        "localhost:8080",
        "LocalHost.:8080",
        "app.localhost:8080",
    ] {
        assert_eq!(host(&strict, value), None, "{value}");
        let origin = format!("http://{value}");
        let both = [("Host", value), ("Origin", origin.as_str())];
        assert_eq!(refused(&strict, &both), None, "{value}");
    }
    for value in [
        "localhost",
        "localhost:8081",
        "notlocalhost:8080",
        "localhost.example:8080",
        "127.0.0.2:8080",
        "127.1:8080",
        "[::ffff:127.0.0.1]:8080",
        "[0:0:0:0:0:0:0:1]:8080",
        "192.168.1.20:8080",
        "127.0.0.1:8081",
        "127.0.0.1",
    ] {
        assert_eq!(host(&strict, value), Some("host"), "{value}");
    }
    let from = [("Host", "[::1]:8080"), ("Origin", "http://localhost")];
    assert_eq!(refused(&strict, &from), Some("origin"));
}

#[test]
fn held_strictly_the_port_of_the_scheme_is_wanted_too() {
    let plain = Listening::here(80).strictly();
    assert_eq!(host(&plain, "127.0.0.1:80"), None);
    assert_eq!(host(&plain, "127.0.0.1"), Some("host"));
    assert_eq!(host(&plain, "localhost:80"), None);
    assert_eq!(host(&plain, "localhost"), Some("host"));
    let from = [("Host", "127.0.0.1:80"), ("Origin", "http://127.0.0.1")];
    assert_eq!(refused(&plain, &from), Some("origin"));
    let secure = Listening::here(443).encrypted().strictly();
    assert_eq!(host(&secure, "[::1]"), Some("host"));
    assert_eq!(host(&secure, "app.localhost"), Some("host"));
}

#[test]
fn held_strictly_what_the_caller_adds_answers_with_its_port() {
    let name = HostName::new("box.home.example").unwrap();
    let named = Listening::here(80).strictly().named(name);
    assert_eq!(host(&named, "box.home.example:80"), None);
    assert_eq!(host(&named, "box.home.example"), Some("host"));
    assert_eq!(host(&named, "localhost:80"), None);
    assert_eq!(host(&named, "other.home.example:80"), Some("host"));
    let beyond = Listening::here(80).strictly().beyond();
    assert_eq!(host(&beyond, "192.168.1.20:80"), None);
    assert_eq!(host(&beyond, "192.168.1.20"), Some("host"));
    assert_eq!(host(&beyond, "localhost:80"), None);
}

#[test]
fn a_request_names_one_host() {
    let here = Listening::here(8080);
    assert_eq!(refused(&here, &[]), Some("host"));
    assert_eq!(
        refused(
            &here,
            &[("Host", "localhost:8080"), ("host", "localhost:8080")]
        ),
        Some("host")
    );
    assert_eq!(
        refused(
            &here,
            &[("Host", "attacker.example:8080"), ("Origin", "nonsense")]
        ),
        Some("host")
    );
}

#[test]
fn an_origin_names_where_this_listens_or_is_left_out() {
    let here = Listening::here(8080);
    assert_eq!(refused(&here, &[("Host", "localhost:8080")]), None);
    for value in [
        "http://localhost:8080",
        "https://localhost:8080",
        "HTTP://127.0.0.1:8080",
        "http://[::1]:8080",
    ] {
        assert_eq!(origin(&here, value), None, "{value}");
    }
    for value in [
        "null",
        "localhost:8080",
        "http://attacker.example:8080",
        "http://localhost:8081",
        "http://localhost",
        "ftp://localhost:8080",
        "http://localhost:8080/",
        "http://localhost:8080?x",
        "http://localhost:8080#x",
        "http://user@localhost:8080",
        "",
    ] {
        assert_eq!(origin(&here, value), Some("origin"), "{value:?}");
    }
    // An origin with no port names its own scheme's.
    let plain = [("Host", "localhost"), ("Origin", "http://localhost")];
    assert_eq!(refused(&Listening::here(80), &plain), None);
    let secure = [("Host", "localhost:443"), ("Origin", "https://localhost")];
    assert_eq!(refused(&Listening::here(443), &secure), None);
    let crossed = [("Host", "localhost:443"), ("Origin", "http://localhost")];
    assert_eq!(refused(&Listening::here(443), &crossed), Some("origin"));
    assert_eq!(
        refused(
            &here,
            &[
                ("Host", "localhost:8080"),
                ("Origin", "http://localhost:8080"),
                ("origin", "http://localhost:8080"),
            ]
        ),
        Some("origin")
    );
}

#[test]
fn a_host_and_an_origin_are_each_asked_on_their_own() {
    let here = Listening::here(8080);
    let asked = |headers: &[(&str, &str)]| {
        let headers = Headers::received(headers.iter().copied());
        [here.admits_host(&headers), here.admits_origin(&headers)]
            .map(|answer| answer.err().map(|refused| refused.kind()))
    };
    let (host, origin) = (("Host", "localhost:8080"), ("Origin", "http://[::1]:8080"));
    let (rebound, elsewhere) = (("Host", "a.example:8080"), ("Origin", "https://a.example"));
    assert_eq!(asked(&[host, origin]), [None, None]);
    assert_eq!(asked(&[host, elsewhere]), [None, Some("origin")]);
    assert_eq!(asked(&[rebound, origin]), [Some("host"), None]);
    assert_eq!(asked(&[rebound, elsewhere]), [Some("host"), Some("origin")]);
    // A `Host` has to be there, and an `Origin` does not.
    assert_eq!(asked(&[]), [Some("host"), None]);
    assert_eq!(asked(&[host, host]), [Some("host"), None]);
    assert_eq!(asked(&[origin, origin]), [Some("host"), Some("origin")]);
}

#[test]
fn a_request_with_no_origin_is_held_to_its_fetch_site() {
    let here = Listening::here(8080);
    let site = |sites: &[&str]| {
        let mut headers = vec![("Host", "localhost:8080")];
        headers.extend(sites.iter().map(|site| ("Sec-Fetch-Site", *site)));
        refused(&here, &headers)
    };
    let crossed: [&[&str]; 5] = [
        &["cross-site"],
        &["Cross-Site"],
        &[" cross-site\t"],
        &["same-origin, cross-site"],
        &["none", "cross-site"],
    ];
    for crossed in crossed {
        assert_eq!(site(crossed), Some("origin"), "{crossed:?}");
    }
    let kept: [&[&str]; 7] = [
        &[],
        &["same-origin"],
        &["same-site"],
        &["none"],
        &["cross-sites"],
        &["cross-site-ish, x"],
        &[""],
    ];
    for kept in kept {
        assert_eq!(site(kept), None, "{kept:?}");
    }
    // Where there is an `Origin`, it is what is held, and its own names
    // may be of two sites.
    let named = here.named(HostName::new("box.home.example").unwrap());
    let headers = [
        ("Host", "box.home.example:8080"),
        ("Origin", "http://localhost:8080"),
        ("Sec-Fetch-Site", "cross-site"),
    ];
    assert_eq!(refused(&named, &headers), None);
}

#[test]
fn each_refusal_is_named_and_says_what_named_elsewhere() {
    for (kind, name, said) in [
        (NotHereKind::Host, "host", "Host"),
        (NotHereKind::Origin, "origin", "Origin"),
    ] {
        let error = NotHere(kind);
        assert_eq!((error.reason(), error.kind()), (kind, name));
        assert_eq!(error.to_string(), kind.to_string());
        assert!(error.to_string().contains(said));
    }
}

#[test]
fn it_says_whether_it_is_served_over_tls() {
    assert!(!Listening::here(8080).is_encrypted());
    assert!(Listening::here(8080).encrypted().is_encrypted());
}

#[test]
fn a_url_stays_here_by_the_host_it_names() {
    for url in [
        "http://localhost",
        "http://localhost:4100/api?x",
        "HTTPS://LOCALHOST.:443/",
        "http://app.localhost/",
        "http://127.0.0.1:4100",
        "http://127.8.9.1/",
        "http://[::1]:4100/",
        "http://[::ffff:127.0.0.1]/",
        "http://user@localhost/",
    ] {
        assert!(stays_here(url), "{url}");
    }
    for url in [
        "https://notes.example/",
        "http://localhost.notes.example/",
        "http://notlocalhost/",
        "http://192.168.1.20/",
        "http://126.255.255.255/",
        "http://[::2]/",
        "http://[127.0.0.1]/",
        "http://notes.example@localhost\\@notes.example/",
        "ftp://localhost/",
        "localhost:4100",
        "null",
        "",
    ] {
        assert!(!stays_here(url), "{url}");
    }
}
