use super::*;

fn ip(written: &str) -> IpAddr {
    written.parse().unwrap()
}

/// Every IPv4 block that is not public, at its first and last address,
/// beside the addresses just outside it.
#[test]
fn every_ipv4_block_is_refused_at_both_its_edges_and_nothing_beside_it() {
    for (block, inside, outside) in [
        ("this network", ["0.0.0.0", "0.255.255.255"], "1.0.0.0"),
        ("private", ["10.0.0.0", "10.255.255.255"], "9.255.255.255"),
        ("private", ["10.0.0.0", "10.255.255.255"], "11.0.0.0"),
        (
            "shared",
            ["100.64.0.0", "100.127.255.255"],
            "100.63.255.255",
        ),
        ("shared", ["100.64.0.0", "100.127.255.255"], "100.128.0.0"),
        ("loopback", ["127.0.0.0", "127.255.255.255"], "128.0.0.0"),
        (
            "loopback",
            ["127.0.0.1", "127.255.255.255"],
            "126.255.255.255",
        ),
        (
            "link-local",
            ["169.254.0.0", "169.254.255.255"],
            "169.253.255.255",
        ),
        (
            "link-local",
            ["169.254.0.0", "169.254.169.254"],
            "169.255.0.0",
        ),
        (
            "private",
            ["172.16.0.0", "172.31.255.255"],
            "172.15.255.255",
        ),
        ("private", ["172.16.0.0", "172.31.255.255"], "172.32.0.0"),
        ("protocol", ["192.0.0.0", "192.0.0.255"], "192.0.1.0"),
        ("documentation", ["192.0.2.0", "192.0.2.255"], "192.0.3.0"),
        (
            "private",
            ["192.168.0.0", "192.168.255.255"],
            "192.167.255.255",
        ),
        ("private", ["192.168.0.0", "192.168.255.255"], "192.169.0.0"),
        (
            "benchmarking",
            ["198.18.0.0", "198.19.255.255"],
            "198.17.255.255",
        ),
        (
            "benchmarking",
            ["198.18.0.0", "198.19.255.255"],
            "198.20.0.0",
        ),
        (
            "documentation",
            ["198.51.100.0", "198.51.100.255"],
            "198.51.101.0",
        ),
        (
            "documentation",
            ["203.0.113.0", "203.0.113.255"],
            "203.0.114.0",
        ),
        (
            "multicast",
            ["224.0.0.0", "239.255.255.255"],
            "223.255.255.255",
        ),
        (
            "reserved",
            ["240.0.0.0", "255.255.255.255"],
            "223.255.255.255",
        ),
    ] {
        for written in inside {
            assert!(!public(ip(written)), "{block}: {written} was let through");
        }
        assert!(public(ip(outside)), "{block}: {outside} was refused");
    }
}

/// Only `2000::/3` is out on the internet, less what is set aside in it.
#[test]
fn an_ipv6_address_is_not_public_unless_it_was_handed_out_for_the_internet() {
    for (block, inside) in [
        ("unspecified", "::"),
        ("loopback", "::1"),
        ("discard", "100::ffff"),
        ("beside discard", "100:0:0:1::"),
        ("local NAT64", "64:ff9b:1::1"),
        ("local NAT64", "64:ff9b:1::192.88.99.10"),
        ("beside NAT64", "64:ff9b:2::1"),
        ("below the global range", "1fff:ffff::1"),
        ("above the global range", "4000::1"),
        ("segment routing", "5f00::1"),
        ("unique-local", "fc00::1"),
        ("unique-local, a cloud's metadata", "fd00:ec2::254"),
        ("unique-local", "fdff::1"),
        ("beside unique-local", "fbff::1"),
        ("beside unique-local", "fe00::1"),
        ("link-local", "fe80::1"),
        ("link-local", "febf::1"),
        ("site-local", "fec0::1"),
        ("site-local", "feff::1"),
        ("multicast", "ff02::1"),
        ("protocol", "2001:1::1"),
        ("benchmarking", "2001:2::1"),
        ("overlay identifiers", "2001:10::1"),
        ("protocol, its last", "2001:1ff:ffff::1"),
        ("documentation", "2001:db8::1"),
        ("documentation", "2001:db8:ffff::1"),
        ("documentation", "3fff::1"),
        ("documentation", "3fff:fff::1"),
        ("retired test network", "3ffe::1"),
        ("retired test network", "3ff0::1"),
    ] {
        assert!(!public(ip(inside)), "{block}: {inside} was let through");
    }
    for outside in [
        "2000::7",
        "2001:200::1",
        "2001:db7:ffff::1",
        "2001:db9::1",
        "2003:7f00:1::",
        "3fef:ffff::1",
    ] {
        assert!(public(ip(outside)), "{outside} was refused");
    }
}

/// An IPv6 address carrying an IPv4 one is judged by the IPv4 address,
/// whichever way it carries it, but for the forms judged as themselves.
#[test]
fn an_ipv4_address_carried_inside_an_ipv6_one_is_judged_as_itself() {
    for (how, here, there) in [
        ("mapped", "::ffff:127.0.0.1", "::ffff:192.88.99.10"),
        ("mapped", "::ffff:169.254.169.254", "::ffff:192.31.196.1"),
        ("mapped", "::ffff:224.0.0.1", "::ffff:223.255.255.255"),
        ("translated", "::ffff:0:10.0.0.1", "::ffff:0:192.88.99.10"),
        ("NAT64", "64:ff9b::169.254.169.254", "64:ff9b::192.88.99.10"),
        ("6to4", "2002:a00:1::1", "2002:c058:630a::1"),
        ("6to4", "2002:7f00:1::", "2002:c058:630a::"),
        (
            "ISATAP",
            "2000::5efe:192.168.0.1",
            "2000::5efe:192.88.99.10",
        ),
        (
            "ISATAP, globally unique",
            "2000::200:5efe:192.168.0.1",
            "2000::200:5efe:192.88.99.10",
        ),
        (
            "ISATAP under 6to4",
            "2002:c058:630a::5efe:192.168.0.1",
            "2002:c058:630a::5efe:192.88.99.10",
        ),
        (
            "ISATAP, globally unique, under 6to4",
            "2002:c058:630a::200:5efe:192.168.0.1",
            "2002:c058:630a::200:5efe:192.88.99.10",
        ),
    ] {
        assert!(!public(ip(here)), "{how}: {here} was let through");
        assert!(public(ip(there)), "{how}: {there} was refused");
    }
    assert!(
        !public(ip("fd00::5efe:192.88.99.10")),
        "a public address carried under a private prefix is still private"
    );
}

/// Teredo's block lies in `2001::/23`, all of which is refused, so a Teredo
/// address is refused whatever server and client it carries, public ones
/// included.
#[test]
fn a_teredo_address_is_refused_whatever_it_carries() {
    for teredo in [
        "2001:0:a00:1::3fa7:9cf5",
        "2001:0:c058:630a::80ff:fffe",
        "2001:0:c058:630a::3fa7:9cf5",
        "2001:0:a83f:8111::3fa7:9cf5",
        "2001:0:c058:630a::57c0:7eee",
        "2001::",
        "2001:0:ffff:ffff:ffff:ffff:ffff:ffff",
    ] {
        assert!(!public(ip(teredo)), "{teredo} was let through");
    }
}

/// An IPv4-compatible address lies outside `2000::/3`, so it is refused
/// whatever it carries, public and internal IPv4 addresses alike, at both
/// edges of `::/96`, while the IPv4-mapped form of the same addresses is
/// still judged by the IPv4 address it maps.
#[test]
fn an_ipv4_compatible_address_is_refused_whatever_it_carries() {
    for compatible in [
        "::8.8.8.8",
        "::1.2.3.4",
        "::192.88.99.10",
        "::192.0.1.0",
        "::127.0.0.1",
        "::10.0.0.1",
        "::0.0.0.2",
        "::255.255.255.255",
    ] {
        assert!(
            matches!(
                Carried::of(compatible.parse().unwrap()),
                Some(Carried::Compatible(_))
            ),
            "{compatible} is not IPv4-compatible"
        );
        assert!(!public(ip(compatible)), "{compatible} was let through");
    }
    for mapped in ["::ffff:8.8.8.8", "::ffff:1.2.3.4", "::ffff:192.88.99.10"] {
        assert!(public(ip(mapped)), "{mapped} was refused");
    }
}

/// Each half of a carried IPv4 address decides, so each form is judged at an
/// address that is not public and at its neighbour, whose high half is the
/// same.
#[test]
fn both_halves_of_a_carried_ipv4_address_are_read() {
    for (how, here, there) in [
        ("mapped", "::ffff:192.0.0.255", "::ffff:192.0.1.0"),
        ("translated", "::ffff:0:192.0.0.255", "::ffff:0:192.0.1.0"),
        ("NAT64", "64:ff9b::192.0.0.255", "64:ff9b::192.0.1.0"),
        ("6to4", "2002:c000:ff::1", "2002:c000:100::1"),
        ("ISATAP", "2000::5efe:192.0.0.255", "2000::5efe:192.0.1.0"),
    ] {
        assert!(!public(ip(here)), "{how}: {here} was let through");
        assert!(public(ip(there)), "{how}: {there} was refused");
    }
}

/// Every block of this module's own is one this crate reads.
#[test]
fn every_block_of_its_own_is_read() {
    for range in HELD_BACK {
        assert!(Range::read(range).is_ok(), "{range}");
    }
}

/// The ranges that are not public, each once: a block within a wider one of
/// them is left out, as `255.255.255.255/32` is, and so is the block of
/// IPv4-mapped addresses, which would hold every IPv4 address.
#[test]
fn the_ranges_that_are_not_public_are_listed_once_in_order() {
    let listed: Vec<String> = not_public().iter().map(ToString::to_string).collect();
    assert_eq!(
        listed,
        [
            "0.0.0.0/8",
            "10.0.0.0/8",
            "100.64.0.0/10",
            "127.0.0.0/8",
            "169.254.0.0/16",
            "172.16.0.0/12",
            "192.0.0.0/24",
            "192.0.2.0/24",
            "192.88.99.2/32",
            "192.168.0.0/16",
            "198.18.0.0/15",
            "198.51.100.0/24",
            "203.0.113.0/24",
            "224.0.0.0/4",
            "240.0.0.0/4",
            "::/3",
            "2001::/23",
            "2001:db8::/32",
            "3ff0::/12",
            "4000::/2",
            "8000::/1",
        ]
    );
}

/// The list is what an address is judged by: neither end of a listed range
/// is public.
#[test]
fn neither_end_of_a_listed_range_is_public() {
    for range in not_public() {
        assert!(!public(range.first()), "the first of {range}");
        assert!(!public(range.last()), "the last of {range}");
    }
}

/// A range is held by a wider one alone, and never by itself or by one
/// beside it.
#[test]
fn a_range_is_held_by_a_wider_one_that_begins_no_later() {
    let range = |written: &str| Range::read(written).unwrap();
    assert!(holds(range("10.0.0.0/8"), range("10.0.0.0/9")));
    assert!(!holds(range("10.0.0.0/8"), range("10.0.0.0/8")));
    assert!(!holds(range("10.0.0.0/9"), range("10.0.0.0/8")));
    assert!(!holds(range("10.0.0.0/8"), range("11.0.0.0/16")));
}

/// A block the registry says is not globally reachable is refused whatever
/// a narrower block in it says, and a block it says is, or says nothing of,
/// is let through.
#[test]
fn the_registries_decide_by_the_widest_block_that_refuses() {
    for refused in [
        "192.0.0.9",
        "192.0.0.10",
        "192.88.99.2",
        "2001:1::1",
        "2001:3::1",
        "2001:20::1",
    ] {
        assert!(!public(ip(refused)), "{refused} was let through");
    }
    for reached in [
        "192.31.196.1",
        "192.52.193.1",
        "192.175.48.1",
        "192.88.99.10",
        "2620:4f:8000::1",
    ] {
        assert!(public(ip(reached)), "{reached} was refused");
    }
}

/// The addresses a consumer held its own copy of this answer to, each
/// answered alike here.
#[test]
fn a_consumer_s_sixty_one_addresses_are_answered_as_it_answered_them() {
    let reached = [
        "93.184.216.34",
        "1.1.1.1",
        "100.63.255.255",
        "100.128.0.1",
        "192.0.1.1",
        "198.17.0.1",
        "198.20.0.1",
        "2606:4700::1111",
        "::ffff:93.184.216.34",
        "::ffff:0:5db8:d822",
        "2001:200::1",
        "3fef::1",
        "64:ff9b::5db8:d822",
        "2002:5db8:d822::1",
    ];
    let refused = [
        "0.0.0.0",
        "0.1.2.3",
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "169.254.169.254",
        "255.255.255.255",
        "192.0.2.1",
        "224.0.0.1",
        "240.0.0.1",
        "100.64.0.1",
        "100.127.255.255",
        "192.0.0.8",
        "198.18.0.1",
        "198.19.255.255",
        "::",
        "::1",
        "::127.0.0.1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "64:ff9b::a00:1",
        "2002:a00:1::1",
        "100::1",
        "2001::1",
        "2001:2::1",
        "2001:10::1",
        "2001:1ff::1",
        "::ffff:0:a00:1",
        "::ffff:0:7f00:1",
        "2001:db8::1",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "febf::1",
        "fec0::1",
        "3fff::1",
        "3ffe::1",
        "3fff:fff::1",
        "5f00::1",
        "100:1::1",
        "4000::1",
        "1fff::1",
        "c000::1",
        "feff::1",
        "64:ff9b:1::5db8:d822",
        "ff02::1",
    ];
    assert_eq!(reached.len() + refused.len(), 61);
    for address in reached {
        assert!(public(ip(address)), "{address} was refused");
    }
    for address in refused {
        assert!(!public(ip(address)), "{address} was let through");
    }
}
