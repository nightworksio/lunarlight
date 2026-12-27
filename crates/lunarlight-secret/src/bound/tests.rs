use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::*;
use crate::Secret;
use crate::testing::a_credential;

fn bound(hosts: &[&str]) -> Bound {
    Bound::new(hosts).unwrap()
}

fn listed(bound: &Bound) -> Vec<String> {
    bound.hosts().map(ToString::to_string).collect()
}

/// The place, the fault's name and the byte of the entry a binding refuses.
fn refused<S: AsRef<str>>(entries: impl IntoIterator<Item = S>) -> (usize, &'static str, usize) {
    let refused = Bound::new(entries).unwrap_err();
    (refused.place(), refused.reason().name(), refused.at())
}

#[test]
fn a_host_is_a_name_dns_writes_or_an_address() {
    let name = |name: &str| Ok(Host::Name(name.to_owned()));
    for (written, read) in [
        ("API.Example", name("api.example")),
        ("api.example.", name("api.example")),
        ("XN--BCHER-KVA.example", name("xn--bcher-kva.example")),
        ("localhost", name("localhost")),
        (
            "192.88.99.10",
            Ok(Host::Address(IpAddr::V4(Ipv4Addr::new(192, 88, 99, 10)))),
        ),
    ] {
        assert_eq!(Host::read(written), read, "{written:?}");
    }
    let seven = Host::Address(IpAddr::V6(Ipv6Addr::new(0x2000, 0, 0, 0, 0, 0, 0, 7)));
    for written in [
        "[2000:0::7]",
        "2000::7",
        "[2000:0:0:0:0:0:0:7]",
        "[2000::0007]",
    ] {
        assert_eq!(Host::read(written), Ok(seven.clone()), "{written:?}");
    }
}

/// A name's fault is the host name's own, at its own byte.
#[test]
fn a_host_that_is_neither_says_what_is_wrong_and_where() {
    for (written, fault, at) in [
        ("", Fault::Empty, 0),
        ("bücher.example", Fault::Character, 1),
        ("a_b.example", Fault::Character, 1),
        ("a..b", Fault::EmptyLabel, 2),
        ("*.api.example", Fault::Character, 0),
        ("api.example:443", Fault::Character, 11),
        ("https://api.example", Fault::Character, 5),
        ("-api.example", Fault::Hyphen, 0),
    ] {
        assert_eq!(
            Host::read(written),
            Err((HostFault::Name(fault), at)),
            "{written:?}"
        );
    }
    // Bracketed, or ending in a number: meant as an address, whatever else
    // is wrong with it.
    for address in [
        "127.1",
        "0x7f000001",
        "0177.0.0.1",
        "127.0.0.1.",
        "256.0.0.1",
        "api.0x7f",
        "[2000::7",
        "[127.0.0.1]",
        "[fe80::1%1]",
        "[2000::7]]",
    ] {
        assert_eq!(
            Host::read(address),
            Err((HostFault::Address, 0)),
            "{address:?}"
        );
    }
    for unreached in ["xn--a.example", "api.XN--A"] {
        assert_eq!(
            Host::read(unreached),
            Err((HostFault::Unreached, 0)),
            "{unreached:?}"
        );
    }
}

#[test]
fn a_host_is_shown_in_the_form_it_is_matched_in() {
    for (written, shown) in [
        ("API.Example.", "api.example"),
        ("192.88.99.10", "192.88.99.10"),
        ("2000:0::7", "[2000::7]"),
        ("[2000::A]", "[2000::a]"),
    ] {
        assert_eq!(Host::read(written).unwrap().to_string(), shown);
    }
}

#[test]
fn each_fault_has_a_name_and_says_what_it_is() {
    for (fault, name, said) in [
        (
            HostFault::Name(Fault::Hyphen),
            "hyphen",
            "the host name has a label that begins or ends with a hyphen",
        ),
        (
            HostFault::Address,
            "address",
            "the host is not written as an address is",
        ),
        (
            HostFault::Unreached,
            "unreached",
            "the host has an A-label no client reaches",
        ),
    ] {
        assert_eq!(fault.name(), name);
        assert_eq!(fault.to_string(), said);
    }
}

#[test]
fn hosts_are_listed_once_each_in_the_form_they_are_matched_in() {
    let hosts = bound(&["cdn.example.", "API.Example", "api.example", "[2000:0::7]"]);
    assert_eq!(listed(&hosts), ["api.example", "cdn.example", "[2000::7]"]);
    assert_eq!(listed(&bound(&[])), Vec::<String>::new());
}

#[test]
fn an_entry_that_is_no_host_is_refused_by_its_place_and_never_shown() {
    assert_eq!(refused(["*.api.example"]), (1, "character", 0));
    assert_eq!(refused(["api.example", "cdn.example", ""]), (3, "empty", 0));
    assert_eq!(refused(["api.example", "127.1", ""]), (2, "address", 0));
    assert_eq!(refused(["a.example", "b.example:443"]), (2, "character", 9));
    let refused = Bound::new(["api.example", "a..b"]).unwrap_err();
    assert_eq!(refused.kind(), "not_a_host");
    assert_eq!(refused.reason(), HostFault::Name(Fault::EmptyLabel));
    assert_eq!(
        refused.to_string(),
        "host number 2 a secret is bound to is not a name or an address on its own: \
         the host name has an empty label, at byte 2"
    );
}

/// An entry may be a whole URL, and a URL may carry a credential.
#[test]
fn an_entry_that_holds_a_credential_is_in_no_rendering_of_its_refusal() {
    let value = a_credential();
    for entry in [
        format!("https://user:{value}@api.example"),
        format!("{value}_"),
        format!("[{value}"),
    ] {
        let refused = Bound::new([entry]).unwrap_err();
        for shown in [
            refused.to_string(),
            format!("{refused:?}"),
            format!("{refused:#?}"),
        ] {
            assert!(!shown.contains(&value), "{shown}");
        }
    }
}

/// No wildcard, and no neighbour: only the host itself.
#[test]
fn a_secret_goes_to_the_hosts_it_is_bound_to_however_they_are_spelled() {
    let hosts = bound(&["api.example", "192.88.99.10", "2000::7"]);
    for host in [
        "api.example",
        "API.EXAMPLE",
        "api.example.",
        "192.88.99.10",
        "[2000::7]",
        "[2000:0:0:0:0:0:0:7]",
    ] {
        assert!(hosts.admits(Some(host), true), "{host}");
    }
    for host in [
        "www.api.example",
        "example",
        "api.example.evil.example",
        "apiexample",
        "api-example",
        "192.88.99.11",
        "[2000::8]",
    ] {
        assert!(!hosts.admits(Some(host), true), "{host}");
        let refused = hosts.misdirected(None, Some(host), true).unwrap();
        assert_eq!(refused.reason(), MisdirectedKind::Unlisted, "{host}");
        assert_eq!(refused.host(), Some(host), "{host}");
    }
    assert!(!bound(&[]).admits(Some("api.example"), true));
}

#[test]
fn a_refusal_names_the_host_in_the_form_it_is_matched_in() {
    let hosts = bound(&["api.example"]);
    let refused = hosts
        .misdirected(Some("API_KEY"), Some("API.Evil.Example."), true)
        .unwrap();
    assert_eq!(refused.host(), Some("api.evil.example"));
    assert_eq!(refused.secret(), Some("API_KEY"));
    assert_eq!(refused.kind(), "unlisted");
}

/// What stands in a host's place and is no host is not shown: it may be
/// anything.
#[test]
fn a_url_with_no_host_that_can_be_read_takes_no_bound_secret() {
    let hosts = bound(&["127.0.0.1", "api.example"]);
    for host in [
        None,
        Some(""),
        Some("127.1"),
        Some("a_b.example"),
        Some("bücher.example"),
        Some("api.example:443"),
        Some("user@api.example"),
    ] {
        assert!(!hosts.admits(host, true), "{host:?}");
        let refused = hosts.misdirected(Some("API_KEY"), host, true).unwrap();
        assert_eq!(refused.reason(), MisdirectedKind::Hostless, "{host:?}");
        assert_eq!(refused.kind(), "hostless");
        assert_eq!(refused.host(), None, "{host:?}");
        assert_eq!(refused.secret(), Some("API_KEY"));
    }
}

#[test]
fn a_bound_secret_goes_over_plain_http_only_where_the_binding_says_so() {
    let hosts = bound(&["api.example"]);
    assert!(!hosts.takes_plain());
    assert!(hosts.admits(Some("api.example"), true));
    assert!(!hosts.admits(Some("api.example"), false));
    let refused = hosts.misdirected(None, Some("API.example"), false).unwrap();
    assert_eq!(refused.reason(), MisdirectedKind::Plain);
    assert_eq!(refused.kind(), "plain");
    assert_eq!(refused.host(), Some("api.example"));
    assert_eq!(refused.secret(), None);

    let plain = hosts.over_plain();
    assert!(plain.takes_plain());
    assert_eq!(listed(&plain), ["api.example"]);
    assert!(plain.admits(Some("api.example"), false));
    assert!(plain.admits(Some("api.example"), true));
    // The host is read first, whatever the scheme.
    let refused = plain.misdirected(None, Some("evil.example"), false);
    assert_eq!(refused.unwrap().reason(), MisdirectedKind::Unlisted);
    let refused = bound(&["api.example"]).misdirected(None, Some("evil.example"), false);
    assert_eq!(refused.unwrap().reason(), MisdirectedKind::Unlisted);
}

#[test]
fn two_bindings_narrow_to_what_both_let_through() {
    let left = bound(&["a.example", "b.example"]);
    let right = bound(&["b.example", "c.example"]);
    let both = left.narrowed(&right);
    assert_eq!(listed(&both), ["b.example"]);
    assert_eq!(both, right.narrowed(&left));
    assert_eq!(
        listed(&left.narrowed(&bound(&["c.example"]))),
        Vec::<String>::new()
    );
    // Plain only where both take it.
    let plain = || bound(&["a.example"]).over_plain();
    let secure = || bound(&["a.example"]);
    assert!(plain().narrowed(&plain()).takes_plain());
    assert!(!plain().narrowed(&secure()).takes_plain());
    assert!(!secure().narrowed(&plain()).takes_plain());
    assert!(!secure().narrowed(&secure()).takes_plain());
}

#[test]
fn each_kind_has_a_name() {
    for (kind, name) in [
        (MisdirectedKind::Hostless, "hostless"),
        (MisdirectedKind::Unlisted, "unlisted"),
        (MisdirectedKind::Plain, "plain"),
    ] {
        assert_eq!(kind.name(), name);
    }
}

#[test]
fn a_refusal_says_why_and_names_the_secret_where_it_has_a_name() {
    let hosts = bound(&["api.example"]);
    let said = |name, host, secure| hosts.misdirected(name, host, secure).unwrap().to_string();
    assert_eq!(
        said(Some("API_KEY"), Some("evil.example"), true),
        "a secret bound to hosts goes to no other, and evil.example is not one of them, \
         in the secret API_KEY"
    );
    assert_eq!(
        said(None, Some("evil.example"), true),
        "a secret bound to hosts goes to no other, and evil.example is not one of them"
    );
    assert_eq!(
        said(Some("API_KEY"), Some("api.example"), false),
        "a secret bound to hosts goes over https alone, and the request to api.example is \
         plain http, in the secret API_KEY"
    );
    assert_eq!(
        said(None, None, true),
        "a secret bound to hosts goes to no URL without a host that is a name or an address \
         every reader finds"
    );
    assert_eq!(
        said(Some("API_KEY"), Some("127.1"), true),
        "a secret bound to hosts goes to no URL without a host that is a name or an address \
         every reader finds, in the secret API_KEY"
    );
}

#[test]
fn a_secret_that_is_carried_is_its_name_and_its_hosts() {
    let hosts = bound(&["api.example"]);
    let named = Carried::new(Some("API_KEY".to_owned()), hosts.clone());
    assert_eq!(named.name(), Some("API_KEY"));
    assert_eq!(named.bound(), &hosts);
    assert_eq!(named.misdirected(Some("api.example"), true), None);
    let refused = named.misdirected(Some("evil.example"), true).unwrap();
    assert_eq!(refused.secret(), Some("API_KEY"));
    assert_eq!(refused.host(), Some("evil.example"));
    let unnamed = Carried::new(None, hosts);
    assert_eq!(unnamed.name(), None);
    let refused = unnamed.misdirected(Some("api.example"), false).unwrap();
    assert_eq!((refused.secret(), refused.kind()), (None, "plain"));
}

/// The refusal names the secret and the host, and holds no value to show.
#[test]
fn no_rendering_of_a_refusal_holds_the_secrets_value() {
    let value = a_credential();
    let secret: Secret<String> = Secret::named("API_KEY", value.clone());
    let secret = secret.only_to(["api.example"]).unwrap();
    for (host, secure) in [
        (Some("evil.example"), true),
        (Some("api.example"), false),
        (None, true),
    ] {
        let refused = secret.misdirected(host, secure).unwrap();
        for shown in [
            refused.to_string(),
            format!("{refused:?}"),
            format!("{refused:#?}"),
            format!("{:?}", secret.carried()),
            format!("{:?}", secret.bound()),
        ] {
            assert!(!shown.contains(&value), "{shown}");
            assert_ne!(shown, "");
        }
        assert!(refused.to_string().ends_with(", in the secret API_KEY"));
    }
}

#[test]
fn a_refusal_says_the_message_it_is_made_of() {
    let refused = Bound::new(["api.example", ""]).unwrap_err();
    assert_eq!(
        refused.said().json(),
        concat!(
            r#"{"id":"secret.bound.not_a_host","arguments":{"place":2,"fault":"#,
            r#"{"id":"idna.host.empty","arguments":{}},"at":0}}"#
        )
    );
    let named = bound(&["api.example"]).misdirected(Some("API_KEY"), Some("evil.example"), true);
    assert_eq!(
        named.unwrap().said().json(),
        concat!(
            r#"{"id":"secret.misdirected.named","arguments":{"refusal":"#,
            r#"{"id":"secret.misdirected.unlisted","arguments":{"host":"evil.example"}},"name":"API_KEY"}}"#
        )
    );
    let faults = [HostFault::Address, HostFault::Unreached];
    let ids = faults.map(|fault| fault.said().id().to_owned());
    assert_eq!(ids, ["secret.host.address", "secret.host.unreached"]);
}
