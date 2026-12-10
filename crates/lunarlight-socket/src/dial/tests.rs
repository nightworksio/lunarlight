use std::net::{Ipv4Addr, Ipv6Addr};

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
        let NotADial::Host(why) = &refused else {
            panic!("{written:?} is refused for its host");
        };
        assert_eq!(
            refused.to_string(),
            format!("the host is neither an address nor a host name: {why}")
        );
    }
}

#[test]
fn port_0_is_refused_before_the_host_is_read() {
    let refused = Dial::tls("a_b.example", 0).unwrap_err();
    assert_eq!(refused, NotADial::Port);
    assert_eq!(refused.kind(), "port");
    assert_eq!(
        refused.to_string(),
        "port 0 is no port a connection is made to"
    );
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
