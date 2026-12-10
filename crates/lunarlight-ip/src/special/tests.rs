use super::*;

fn names(address: &str) -> Vec<&'static str> {
    special(address.parse().unwrap())
        .map(|block| block.name)
        .collect()
}

#[test]
fn every_line_but_the_dates_is_a_block() {
    let lines: Vec<&str> = REGISTRY.lines().collect();
    assert!(
        lines[0].starts_with("iana-ipv4-special-registry 20"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with("iana-ipv6-special-registry 20"),
        "{}",
        lines[1]
    );
    assert_eq!(REGISTRY.lines().filter_map(block).count(), lines.len() - 2);
    assert!(lines.len() > 40);
}

#[test]
fn every_block_holding_an_address_is_answered_the_widest_first() {
    assert_eq!(
        names("192.0.0.9"),
        ["IETF Protocol Assignments", "Port Control Protocol Anycast"]
    );
    assert_eq!(
        names("0.0.0.0"),
        ["\"This network\"", "\"This host on this network\""]
    );
    assert_eq!(
        names("2001:1::1"),
        ["IETF Protocol Assignments", "Port Control Protocol Anycast"]
    );
    assert_eq!(names("2001::1"), ["IETF Protocol Assignments", "TEREDO"]);
    assert_eq!(names("192.0.2.1"), ["Documentation (TEST-NET-1)"]);
    assert_eq!(names("::ffff:127.0.0.1"), ["IPv4-mapped Address"]);
    assert_eq!(names("127.0.0.1"), ["Loopback"]);
    assert_eq!(names("::1"), ["Loopback Address"]);
    assert_eq!(names("8.8.8.8"), Vec::<&str>::new());
    assert_eq!(names("2606:4700::1111"), Vec::<&str>::new());
}

#[test]
fn a_block_says_what_its_registry_says() {
    let teredo = special("2001::1".parse().unwrap()).last().unwrap();
    assert_eq!(teredo.range, Range::read("2001::/32").unwrap());
    assert_eq!(
        (
            teredo.source,
            teredo.destination,
            teredo.forwardable,
            teredo.globally_reachable,
            teredo.reserved_by_protocol
        ),
        (Some(true), Some(true), Some(true), None, Some(false))
    );
    let broadcast = special("255.255.255.255".parse().unwrap()).last().unwrap();
    assert_eq!(
        (
            broadcast.source,
            broadcast.destination,
            broadcast.reserved_by_protocol
        ),
        (Some(false), Some(true), Some(true))
    );
    let deprecated = special("192.88.99.1".parse().unwrap()).next().unwrap();
    assert_eq!(deprecated.source, None);
}

#[test]
fn a_line_that_is_no_block_is_passed_over() {
    for line in [
        "iana-ipv4-special-registry 2026-12-08",
        "",
        "10.0.0.0/8 ttff Private",
        "10.0.0.1/8 tttff Private",
        "10.0.0.0/8 tttff",
    ] {
        assert_eq!(block(line), None, "{line:?}");
    }
    assert_eq!(flag(b'-'), None);
    assert_eq!(flag(b'x'), None);
}
