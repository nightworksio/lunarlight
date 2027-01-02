//! The check on its own.

use lunarlight_egress::ResolverError;
use lunarlight_egress::outward::{InwardError, addresses, checked};
use lunarlight_http::Request;
use lunarlight_secret::SecretText;
use lunarlight_testkit::{FakeResolver, answered};

use crate::shared::{OUT_V4, OUT_V6, at, get, ip};

#[test]
fn a_name_out_on_the_internet_is_answered_with_what_it_stands_for() {
    let resolver = at(&[OUT_V4, OUT_V6]);
    assert_eq!(
        answered(addresses(&resolver, "api.out-there")).unwrap(),
        Ok(vec![ip(OUT_V4), ip(OUT_V6)])
    );
    assert_eq!(resolver.asked(), ["api.out-there"]);
}

/// One address here among addresses out there is enough to refuse the name,
/// wherever it stands among them.
#[test]
fn a_name_standing_for_anywhere_here_is_refused() {
    for found in [[OUT_V4, "10.0.0.5"], ["10.0.0.5", OUT_V4]] {
        assert_eq!(
            answered(addresses(&at(&found), "api.out-there")).unwrap(),
            Err(InwardError::Internal(ip("10.0.0.5")))
        );
    }
}

#[test]
fn an_address_written_as_the_host_is_judged_without_asking() {
    let resolver = at(&[OUT_V4]);
    assert_eq!(
        answered(addresses(&resolver, OUT_V4)).unwrap(),
        Ok(vec![ip(OUT_V4)])
    );
    for here in ["::ffff:127.0.0.1", "127.1", "0x7f000001", "[::1]"] {
        assert!(
            matches!(
                answered(addresses(&resolver, here)).unwrap(),
                Err(InwardError::Internal(_))
            ),
            "{here}"
        );
    }
    assert_eq!(resolver.asked(), Vec::<String>::new());
}

#[test]
fn a_name_that_stands_for_nothing_is_not_reached() {
    let failing = FakeResolver::default().failing("api.out-there", "no such host");
    assert_eq!(
        answered(addresses(&failing, "api.out-there")).unwrap(),
        Err(InwardError::Unresolved(ResolverError::new("no such host")))
    );
    assert_eq!(
        answered(addresses(&at(&[]), "api.out-there")).unwrap(),
        Err(InwardError::Nowhere)
    );
}

/// What a request to `url` is checked as, whatever its name stands for.
fn judged(url: &str) -> Result<Request, InwardError> {
    answered(checked(&at(&[OUT_V4]), get(url))).unwrap()
}

/// A request is held to the addresses its one check passed. The name answers
/// with an address out there and then with one here, and the second never
/// reaches a request: the next one checks again and is refused.
#[test]
fn a_name_rebound_after_its_check_never_reaches_where_it_was_rebound_to() {
    let resolver = at(&[OUT_V4]).with("api.out-there", [ip("10.0.0.5")]);
    let first = answered(checked(&resolver, get("https://api.out-there/x")))
        .unwrap()
        .unwrap();
    let second = answered(checked(&resolver, get("https://api.out-there/x"))).unwrap();
    assert_eq!(first.addresses, Some(vec![ip(OUT_V4)]));
    assert_eq!(second, Err(InwardError::Internal(ip("10.0.0.5"))));
    assert_eq!(resolver.asked().len(), 2, "each request asked exactly once");
}

#[test]
fn a_checked_request_is_otherwise_as_it_was() {
    let request = get("https://api.out-there/x").body("{}").at_most(7);
    assert_eq!(
        answered(checked(&at(&[OUT_V4]), request.clone())).unwrap(),
        Ok(Request {
            addresses: Some(vec![ip(OUT_V4)]),
            ..request
        })
    );
}

/// Every URL an internal address is hidden in, as the parser reads it.
#[test]
fn an_internal_address_is_refused_however_the_url_spells_it() {
    for url in [
        "http://127.0.0.1/",
        "http://127.1/",
        "http://0x7f000001/",
        "http://0x7f.1/",
        "http://2130706433/",
        "http://0177.0.0.1/",
        "http://127.0.0.1./",
        "http://0/",
        "http://%31%32%37.0.0.1/",
        "http://127%2e0%2e0%2e1/",
        "http://\u{ff11}\u{ff12}\u{ff17}.0.0.1/",
        "http://127\u{3002}0\u{3002}0\u{3002}1/",
        "http://\u{2460}\u{2461}\u{2466}.0.0.1/",
        "http://1\t27.0.0.1/",
        "http:\\\\127.0.0.1\\",
        "http:127.0.0.1",
        "http:///127.0.0.1/",
        " http://127.0.0.1/",
        "HTTP://127.0.0.1:8080/",
        "https://127.0.0.1?@api.out-there/",
        "https://127.0.0.1#@api.out-there/",
        "http://[::1]/",
        "http://[::]/",
        "http://[0:0:0:0:0:0:0:1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://[64:ff9b::a9fe:a9fe]/",
        "http://[fd00:ec2::254]/",
    ] {
        let refused = judged(url);
        assert!(
            matches!(refused, Err(InwardError::Internal(_))),
            "{url:?}: {refused:?}"
        );
    }
}

/// A URL no host can be read in is not sent, and nothing is asked.
#[test]
fn a_request_naming_no_host_is_not_checked_and_not_sent() {
    let resolver = at(&[OUT_V4]);
    for url in [
        "https://",
        "not an address",
        "/path",
        "//api.out-there/x",
        "data:text/plain,x",
        "file:///etc/passwd",
        "ftp://api.out-there/x",
        "gopher://api.out-there/x",
        "https://[fe80::1%25eth0]/",
        "https://[::1/x",
        "https://api.out-there:port/x",
        "https://api.out-there%00.out-there/",
        "https://api%2f.out-there/",
        "https://1.2.3.4.5/",
    ] {
        let refused = answered(checked(&resolver, get(url))).unwrap();
        assert_eq!(refused, Err(InwardError::Nameless), "{url}");
    }
    assert_eq!(resolver.asked(), Vec::<String>::new());
}

/// A login is refused where any reader of the URL finds one: the client
/// reads it as the WHATWG URL standard does and a hand reading, or another
/// client, as RFC 3986 splits it, and a backslash before the `@` is a login
/// to the one and the end of the host to the other. So a URL the two read
/// apart is refused for its login, rather than sent to the host one of them
/// finds.
#[test]
fn a_url_naming_a_user_is_refused() {
    for url in [
        "https://ana@api.out-there/",
        "https://ana:@api.out-there/",
        "https://:word@api.out-there/",
        "https://@api.out-there/",
        "https://good.out-there@api.out-there/",
        "https://good.out-there%2f@api.out-there/",
        "https://a:b@c@api.out-there?x",
        "https:ana@api.out-there/",
        "https://127.0.0.1\\@api.out-there/",
        "https://evil.out-there\\@good.out-there/x",
    ] {
        assert_eq!(judged(url), Err(InwardError::Addressed), "{url}");
    }
}

/// The host checked is the one the request is sent to, spelled so that
/// every reader of the URL finds it: a name in another script in its ASCII
/// form, a port of the scheme's own left out, and an encoded dot decoded.
#[test]
fn the_host_checked_is_the_one_the_request_names_from_then_on() {
    for (url, host, spelled) in [
        (
            "https://b\u{fc}cher.out-there/x",
            "xn--bcher-kva.out-there",
            "https://xn--bcher-kva.out-there/x",
        ),
        (
            "https://api.out-there:443?x",
            "api.out-there",
            "https://api.out-there/?x",
        ),
        (
            "https://API%2eout-there/x",
            "api.out-there",
            "https://api.out-there/x",
        ),
    ] {
        let resolver = FakeResolver::default().with(host, [ip(OUT_V4)]);
        let sent = answered(checked(&resolver, get(url))).unwrap().unwrap();
        assert_eq!(resolver.asked(), [host]);
        assert_eq!(sent.url, SecretText::plain(spelled));
    }
}

/// A request already held to addresses is judged by them, and the resolver
/// is not asked for others.
#[test]
fn a_request_held_to_addresses_is_held_to_no_others() {
    let resolver = at(&["10.0.0.5"]);
    let held = |url: &str, addresses: &[&str]| {
        let addresses = Some(addresses.iter().map(|written| ip(written)).collect());
        let request = Request {
            addresses,
            ..get(url)
        };
        answered(checked(&resolver, request))
            .unwrap()
            .map(|request| request.addresses)
    };
    assert_eq!(
        held("https://api.out-there/", &[OUT_V6]),
        Ok(Some(vec![ip(OUT_V6)]))
    );
    assert_eq!(
        held("https://api.out-there/", &["10.0.0.5"]),
        Err(InwardError::Internal(ip("10.0.0.5")))
    );
    assert_eq!(
        held("https://api.out-there/", &[]),
        Err(InwardError::Nowhere)
    );
    assert_eq!(
        held("https://192.88.99.10/", &[OUT_V6, OUT_V4]),
        Ok(Some(vec![ip(OUT_V6), ip(OUT_V4)]))
    );
    assert_eq!(
        held("https://192.88.99.10/", &[OUT_V6]),
        Err(InwardError::Nowhere)
    );
    assert_eq!(resolver.asked(), Vec::<String>::new());
}

/// The check on its own refuses a special-use name as the standard policy
/// does, and asks no resolver about it.
#[test]
fn a_special_use_name_is_refused_unasked() {
    let resolver = at(&[OUT_V4]);
    assert_eq!(
        answered(addresses(&resolver, "API.Example.")).unwrap(),
        Err(InwardError::SpecialUse("example"))
    );
    for hollow in [
        "localhost..",
        "printer.local..",
        ".localhost",
        "api..out-there",
    ] {
        assert_eq!(
            answered(addresses(&resolver, hollow)).unwrap(),
            Err(InwardError::Nameless),
            "{hollow}"
        );
    }
    assert_eq!(
        answered(checked(&resolver, get("https://box.localdomain/"))).unwrap(),
        Err(InwardError::SpecialUse("localdomain"))
    );
    let held = Request {
        addresses: Some(vec![ip(OUT_V4)]),
        ..get("https://printer.local/")
    };
    assert_eq!(
        answered(checked(&resolver, held)).unwrap(),
        Err(InwardError::SpecialUse("local"))
    );
    assert_eq!(resolver.asked(), Vec::<String>::new());
}
