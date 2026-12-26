use super::*;

fn ip(written: &str) -> IpAddr {
    written.parse().unwrap()
}

/// Every IPv4 class, at its first and last address, beside the addresses just
/// outside it.
#[test]
fn every_ipv4_class_is_refused_at_both_its_edges_and_nothing_beside_it() {
    for (class, inside, outside) in [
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
            "a cloud's machine service",
            ["168.63.129.16", "168.63.129.16"],
            "168.63.129.15",
        ),
        (
            "a cloud's machine service",
            ["168.63.129.16", "168.63.129.16"],
            "168.63.129.17",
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
            assert!(internal(ip(written)), "{class}: {written} was let through");
        }
        assert!(!internal(ip(outside)), "{class}: {outside} was refused");
    }
}

/// Only `2000::/3` is out on the internet, less what is set aside in it.
#[test]
fn an_ipv6_address_is_internal_unless_it_was_handed_out_for_the_internet() {
    for (class, inside) in [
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
        assert!(internal(ip(inside)), "{class}: {inside} was let through");
    }
    for outside in [
        "2000::7",
        "2001:200::1",
        "2001:db7:ffff::1",
        "2001:db9::1",
        "2003:7f00:1::",
        "3fef:ffff::1",
    ] {
        assert!(!internal(ip(outside)), "{outside} was refused");
    }
}

/// An IPv6 address carrying an IPv4 one is classed by the IPv4 address,
/// whichever way it carries it, but for the forms judged as themselves.
#[test]
fn an_ipv4_address_carried_inside_an_ipv6_one_is_classed_as_itself() {
    for (how, here, there) in [
        ("mapped", "::ffff:127.0.0.1", "::ffff:192.88.99.10"),
        ("mapped", "::ffff:169.254.169.254", "::ffff:192.31.196.1"),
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
    ] {
        assert!(internal(ip(here)), "{how}: {here} was let through");
        assert!(!internal(ip(there)), "{how}: {there} was refused");
    }
    assert!(
        internal(ip("fd00::5efe:192.88.99.10")),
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
        assert!(internal(ip(teredo)), "{teredo} was let through");
    }
}

/// An IPv4-compatible address lies outside `2000::/3`, so it is internal
/// whatever it carries, public and internal IPv4 addresses alike, the
/// cloud's machine service and its neighbour among them, while the
/// IPv4-mapped form of a public address is still let through.
#[test]
fn an_ipv4_compatible_address_is_refused_whatever_it_carries() {
    for compatible in [
        "::8.8.8.8",
        "::1.2.3.4",
        "::192.88.99.10",
        "::127.0.0.1",
        "::10.0.0.1",
        "::168.63.129.16",
        "::168.63.129.17",
        "::0.0.0.2",
        "::255.255.255.255",
    ] {
        assert!(internal(ip(compatible)), "{compatible} was let through");
    }
    for mapped in ["::ffff:8.8.8.8", "::ffff:1.2.3.4"] {
        assert!(!internal(ip(mapped)), "{mapped} was refused");
    }
}

/// Each half of a carried IPv4 address decides, so each form is judged at an
/// address in a /32 and at its neighbour, whose high half is the same.
#[test]
fn both_halves_of_a_carried_ipv4_address_are_read() {
    for (how, here, there) in [
        ("mapped", "::ffff:168.63.129.16", "::ffff:168.63.129.17"),
        (
            "translated",
            "::ffff:0:168.63.129.16",
            "::ffff:0:168.63.129.17",
        ),
        ("NAT64", "64:ff9b::168.63.129.16", "64:ff9b::168.63.129.17"),
        ("6to4", "2002:a83f:8110::1", "2002:a83f:8111::1"),
        (
            "ISATAP",
            "2000::5efe:168.63.129.16",
            "2000::5efe:168.63.129.17",
        ),
    ] {
        assert!(internal(ip(here)), "{how}: {here} was let through");
        assert!(!internal(ip(there)), "{how}: {there} was refused");
    }
}

/// Every range of this module's own is one `lunarlight-ip` reads.
#[test]
fn every_range_of_its_own_is_read() {
    for range in ALSO_V4 {
        assert!(Range::read(range).is_ok(), "{range}");
    }
}

/// A cloud's machine service is refused in every form an IPv6 address
/// carries it in, Teredo's client among them, and its neighbours are not.
#[test]
fn a_cloud_s_machine_service_is_refused_wherever_it_is_carried() {
    for carried in [
        "168.63.129.16",
        "::ffff:168.63.129.16",
        "2001:0:c058:630a::57c0:7eef",
        "2002:a83f:8110::",
    ] {
        assert!(internal(ip(carried)), "{carried} was let through");
    }
    assert!(!internal(ip("2002:a83f:8111::")));
    assert!(
        public(ip("168.63.129.16")),
        "no registry sets it aside, so the gateway refuses it on its own"
    );
}

/// A block the registry says is not globally reachable is refused whatever
/// a narrower block in it says, and a block it says is is let through.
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
        assert!(internal(ip(refused)), "{refused} was let through");
    }
    for reached in [
        "192.31.196.1",
        "192.52.193.1",
        "192.175.48.1",
        "192.88.99.10",
        "2620:4f:8000::1",
    ] {
        assert!(!internal(ip(reached)), "{reached} was refused");
    }
}

/// The list holds the registries' ranges and this module's own, in one
/// order, and is what an address is judged by: neither end of a listed range
/// is let through.
#[test]
fn the_ranges_refused_are_listed_in_order_and_each_refuses() {
    let listed = internal_ranges();
    let mut expected = lunarlight_ip::not_public();
    expected.insert(4, Range::read("168.63.129.16/32").unwrap());
    assert_eq!(listed, expected);
    for range in listed {
        assert!(internal(range.first()), "the first of {range}");
        assert!(internal(range.last()), "the last of {range}");
    }
}
