use std::net::{Ipv4Addr, Ipv6Addr};

use lunarlight_said::Says as _;

use super::*;

#[test]
fn a_dial_is_to_a_name_or_an_address_on_a_port() {
    let tls = Dial::tls("Mail.Example.", 465).unwrap();
    assert_eq!(tls.host(), "Mail.Example.", "kept as it was written");
    assert_eq!(tls.address(), None);
    assert_eq!(tls.port(), 465);
    assert!(tls.opens_secured());
    assert!(!tls.allows_cleartext());
    assert_eq!(tls.addresses, None);
    assert_eq!(tls.place().expose().as_str(), "Mail.Example.:465");

    let plain = Dial::plain("192.0.2.7", 587).unwrap();
    assert_eq!(plain.host(), "192.0.2.7");
    assert_eq!(
        plain.address(),
        Some(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7)))
    );
    assert!(!plain.opens_secured());
    assert_eq!(plain.place().expose().as_str(), "192.0.2.7:587");
}

#[test]
fn an_ipv6_address_is_read_with_or_without_its_brackets() {
    let address = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
    for written in ["2001:db8::1", "[2001:db8::1]", "2001:DB8:0::1"] {
        let dial = Dial::tls(written, 993).unwrap();
        assert_eq!(dial.address(), Some(address), "{written}");
        assert_eq!(dial.host(), "2001:db8::1");
        assert_eq!(dial.place().expose().as_str(), "[2001:db8::1]:993");
    }
}

#[test]
fn what_is_neither_a_name_nor_an_address_is_refused() {
    for written in [
        "",
        "127.1",
        "0x7f000001",
        "a_b.example",
        "[2001:db8::1",
        "[mail.example]",
        "ma il.example",
    ] {
        let refused = Dial::plain(written, 25).unwrap_err();
        assert_eq!(refused.kind(), "host", "{written:?}");
        let DialError::Host(why) = &refused else {
            panic!("{written:?} is refused for its host");
        };
        assert_eq!(
            refused.to_string(),
            format!("the host is neither an address nor a host name: {why}")
        );
        assert_eq!(refused.said().id(), "socket.dial.host");
    }
}

#[test]
fn port_0_is_refused_before_the_host_is_read() {
    let refused = Dial::tls("a_b.example", 0).unwrap_err();
    assert_eq!(refused, DialError::Port);
    assert_eq!(refused.kind(), "port");
    assert_eq!(
        refused.to_string(),
        "port 0 is no port a connection is made to"
    );
    assert_eq!(refused.said().id(), "socket.dial.port");
}

#[test]
fn cleartext_is_allowed_only_where_it_is_asked_for() {
    let dial = Dial::plain("localhost", 25).unwrap();
    let allowed = dial.clone().cleartext_allowed();
    assert!(allowed.allows_cleartext());
    assert_eq!(
        Dial {
            cleartext: false,
            ..allowed
        },
        dial
    );
}

/// A password named `SMTP_PASSWORD`, bound to `mail.example` alone.
fn bound_password() -> Secret<String> {
    let password: Secret<String> = Secret::named("SMTP_PASSWORD", "pass-4f9a");
    password.only_to(["mail.example"]).unwrap()
}

#[test]
fn a_bound_secret_is_written_to_a_dial_s_host_alone_once_it_is_secured() {
    let here = Dial::plain("Mail.Example.", 587).unwrap();
    assert_eq!(here.misdirected(&bound_password(), true), None);
    let early = here.misdirected(&bound_password(), false).unwrap();
    assert_eq!(early.kind(), "plain");
    // Allowing cleartext is the dial's word, and the binding has its own.
    let allowed = here.cleartext_allowed();
    assert!(allowed.misdirected(&bound_password(), false).is_some());

    let there = Dial::tls("mail.evil.example", 465).unwrap();
    let refused = there.misdirected(&bound_password(), true).unwrap();
    assert_eq!(refused.kind(), "unlisted");
    assert_eq!(refused.secret(), Some("SMTP_PASSWORD"));
    assert_eq!(refused.host(), Some("mail.evil.example"));
    assert!(!format!("{refused} {refused:?}").contains("pass-4f9a"));

    let free: Secret<String> = Secret::new("pass-4f9a");
    assert_eq!(there.misdirected(&free, false), None);
}

#[test]
fn a_dial_is_held_to_the_hosts_of_each_secret_it_writes() {
    let free: Secret<String> = Secret::new("pass-4f9a");
    let there = || Dial::tls("mail.evil.example", 465).unwrap();
    assert_eq!(there().writing(&free), there());
    assert_eq!(there().writing(&free).misdirects(), None);

    let writing = there().writing(&free).writing(&bound_password());
    let refused = writing.misdirects().unwrap();
    assert_eq!(refused.kind(), "unlisted");
    assert_eq!(refused.secret(), Some("SMTP_PASSWORD"));
    assert_eq!(refused.host(), Some("mail.evil.example"));
    assert!(!format!("{writing:?} {refused:?}").contains("pass-4f9a"));
}

/// A plain connection writes its secrets once it is secured, and one that
/// may write them before is held to what each binding says of plain `http`.
#[test]
fn a_dial_that_allows_cleartext_writes_only_what_may_go_in_the_clear() {
    let here = |dial: Dial| dial.writing(&bound_password()).misdirects();
    let plain = Dial::plain("mail.example", 587).unwrap();
    assert_eq!(here(plain.clone()), None);
    assert_eq!(
        here(plain.clone().cleartext_allowed()).unwrap().kind(),
        "plain"
    );
    let secured = Dial::tls("mail.example", 465).unwrap();
    assert_eq!(here(secured.cleartext_allowed()), None);

    let over_plain = lunarlight_secret::Bound::new(["mail.example"])
        .unwrap()
        .over_plain();
    let password: Secret<String> = Secret::new("pass-4f9a");
    let taken = plain
        .cleartext_allowed()
        .writing(&password.bound_to(over_plain));
    assert_eq!(taken.misdirects(), None);
}

#[test]
fn a_bound_secret_is_written_to_an_address_it_is_bound_to() {
    let key: Secret<Vec<u8>> = Secret::new(vec![1, 2, 3]);
    let key = key.only_to(["2000::7", "192.88.99.10"]).unwrap();
    for host in ["[2000::7]", "2000:0:0:0:0:0:0:7", "192.88.99.10"] {
        let dial = Dial::tls(host, 443).unwrap();
        assert_eq!(dial.misdirected(&key, true), None, "{host}");
    }
    let other = Dial::tls("2000::8", 443).unwrap();
    assert_eq!(
        other.misdirected(&key, true).unwrap().host(),
        Some("[2000::8]")
    );
}
