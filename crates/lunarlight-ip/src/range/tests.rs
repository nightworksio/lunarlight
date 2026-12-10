use super::*;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

fn range(text: &str) -> Range {
    Range::read(text).unwrap()
}

#[test]
fn a_range_is_read_and_written_as_its_first_address_and_prefix() {
    for (written, canonical, last) in [
        ("192.0.2.0/24", "192.0.2.0/24", "192.0.2.255"),
        ("0.0.0.0/0", "0.0.0.0/0", "255.255.255.255"),
        ("192.0.2.1/32", "192.0.2.1/32", "192.0.2.1"),
        ("192.0.2.1", "192.0.2.1/32", "192.0.2.1"),
        (
            "2001:DB8::/32",
            "2001:db8::/32",
            "2001:db8:ffff:ffff:ffff:ffff:ffff:ffff",
        ),
        ("::/0", "::/0", "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"),
        ("2001:db8::1", "2001:db8::1/128", "2001:db8::1"),
        (
            "::ffff:192.0.2.0/120",
            "::ffff:192.0.2.0/120",
            "::ffff:192.0.2.255",
        ),
        (
            "fe80::/10",
            "fe80::/10",
            "febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        ),
    ] {
        let read = range(written);
        assert_eq!(read.to_string(), canonical, "{written:?}");
        assert_eq!(read.last(), ip(last), "{written:?}");
        assert_eq!(written.parse::<Range>(), Ok(read));
    }
    let read = range("198.51.100.0/24");
    assert_eq!((read.first(), read.prefix()), (ip("198.51.100.0"), 24));
}

/// A range of fewer than 96 bits holds no IPv4-mapped address, so one that
/// ends with the IPv4-mapped block ends at the address before it, which it
/// holds, as it holds none after it.
#[test]
fn a_range_that_ends_with_the_mapped_block_ends_before_it() {
    for written in ["::/80", "::8000:0:0/81", "::fffe:0:0/95"] {
        let read = range(written);
        assert_eq!(read.last(), ip("::fffe:ffff:ffff"), "{written}");
        assert!(read.contains(read.last()), "{written}");
        assert!(!read.contains(ip("::ffff:0:0")), "{written}");
    }
    for (written, last) in [
        ("::/79", "::1:ffff:ffff:ffff"),
        ("::ffff:0:0/96", "::ffff:255.255.255.255"),
        ("::/64", "::ffff:ffff:ffff:ffff"),
    ] {
        let read = range(written);
        assert_eq!(read.last(), ip(last), "{written}");
        assert!(read.contains(read.last()), "{written}");
    }
}

#[test]
fn a_range_with_a_bit_past_its_prefix_is_refused() {
    for refused in [
        "10.0.0.1/8",
        "192.0.2.1/31",
        "2001:db8::1/64",
        "::1/127",
        "128.0.0.0/0",
    ] {
        assert_eq!(Range::read(refused), Err(Error::HostBits), "{refused:?}");
    }
}

#[test]
fn a_prefix_is_a_whole_number_within_its_address() {
    for refused in [
        "10.0.0.0/33",
        "::/129",
        "10.0.0.0/",
        "10.0.0.0/08",
        "10.0.0.0/+8",
        "10.0.0.0/-0",
        "10.0.0.0/8 ",
        "10.0.0.0/0008",
        "::/1000",
        "10.0.0.0/256",
        "10.0.0.0/a",
    ] {
        assert_eq!(Range::read(refused), Err(Error::Prefix), "{refused:?}");
    }
    assert_eq!(range("0.0.0.0/0").prefix(), 0);
    assert_eq!(range("::/128").prefix(), 128);
}

#[test]
fn the_address_of_a_range_is_read_as_an_address_is() {
    assert_eq!(Range::read(""), Err(Error::Empty));
    assert_eq!(Range::read("/8"), Err(Error::Empty));
    assert_eq!(Range::read("fe80::%1/64"), Err(Error::Zone));
    assert_eq!(Range::read("10.1/8"), Err(Error::Address));
    assert_eq!(Range::read("[::]/0"), Err(Error::Address));
    assert_eq!(Range::read("10.0.0.0/8/8"), Err(Error::Address));
    let longest = "0000:0000:0000:0000:0000:ffff:255.255.255.255/128";
    assert_eq!(longest.len(), MOST_RANGE_BYTES);
    assert!(Range::read(longest).is_ok());
    assert_eq!(Range::read(&format!("{longest}0")), Err(Error::TooLong));
    assert_eq!(
        Range::read("00000:0000:0000:0000:0000:ffff:255.255.255.255/1"),
        Err(Error::TooLong)
    );
}

#[test]
fn around_masks_every_bit_past_the_prefix() {
    for (address, prefix, around) in [
        ("192.0.2.77", 24, "192.0.2.0/24"),
        ("192.0.2.77", 0, "0.0.0.0/0"),
        ("192.0.2.77", 32, "192.0.2.77/32"),
        ("192.0.2.77", 25, "192.0.2.0/25"),
        ("192.0.2.200", 25, "192.0.2.128/25"),
        ("2001:db8:1:2:3:4:5:6", 64, "2001:db8:1:2::/64"),
        ("2001:db8:1:2:3:4:5:6", 0, "::/0"),
        ("2001:db8:1:2:3:4:5:6", 128, "2001:db8:1:2:3:4:5:6/128"),
        ("2001:db8:1:2:3:4:5:6", 63, "2001:db8:1:2::/63"),
        ("::ffff:192.0.2.77", 120, "::ffff:192.0.2.0/120"),
    ] {
        assert_eq!(
            Range::around(ip(address), prefix).map(|range| range.to_string()),
            Ok(around.to_owned()),
            "{address} around {prefix}"
        );
    }
    assert_eq!(Range::around(ip("192.0.2.77"), 33), Err(Error::Prefix));
    assert_eq!(Range::around(ip("::"), 129), Err(Error::Prefix));
}

/// An IPv4-mapped address is the IPv4 host it maps, which no range of
/// fewer than the 96 bits before it holds: such a range is refused rather
/// than answered without the address in it. Other forms that carry an
/// IPv4 address are IPv6 addresses of their own, around any prefix.
#[test]
fn around_a_mapped_address_holds_it_or_is_refused() {
    let mapped = ip("::ffff:0:fbfb");
    for prefix in 0..96 {
        assert_eq!(
            Range::around(mapped, prefix),
            Err(Error::Prefix),
            "{prefix}"
        );
    }
    for prefix in 96..=128 {
        let around = Range::around(mapped, prefix).unwrap();
        assert!(around.contains(mapped), "{around}");
        assert!(around.contains(ip("0.0.251.251")), "{around}");
    }
    assert_eq!(
        Range::around(mapped, 96).map(|range| range.to_string()),
        Ok("::ffff:0.0.0.0/96".to_owned())
    );
    for (carrier, prefix) in [("::ffff:0:0:fbfb", 64), ("::fbfb", 0), ("64:ff9b::1:2", 95)] {
        let around = Range::around(ip(carrier), prefix).unwrap();
        assert!(around.contains(ip(carrier)), "{around}");
    }
    assert_eq!(
        Range::read("::ffff:0.0.0.0/64"),
        Err(Error::HostBits),
        "a range written with a bit set past its prefix is refused for that bit"
    );
}

#[test]
fn a_range_holds_the_addresses_that_share_its_prefix() {
    for (written, inside, outside) in [
        ("192.0.2.0/24", "192.0.2.255", "192.0.3.0"),
        ("192.0.2.0/24", "192.0.2.0", "192.0.1.255"),
        ("0.0.0.0/0", "255.255.255.255", "::"),
        ("192.0.2.1/32", "192.0.2.1", "192.0.2.2"),
        ("2001:db8::/32", "2001:db8:ffff::1", "2001:db9::"),
        ("::/0", "ffff::1", "0.0.0.0"),
        ("::/0", "::1", "::ffff:0.0.0.0"),
        ("2001:db8::1", "2001:db8::1", "2001:db8::2"),
    ] {
        let range = range(written);
        assert!(range.contains(ip(inside)), "{written} holds {inside}");
        assert!(
            !range.contains(ip(outside)),
            "{written} does not hold {outside}"
        );
    }
}

#[test]
fn an_ipv4_mapped_address_is_the_ipv4_host_it_maps() {
    for (written, address) in [
        ("192.0.2.0/24", "::ffff:192.0.2.1"),
        ("::ffff:192.0.2.0/120", "192.0.2.1"),
        ("::ffff:192.0.2.0/120", "::ffff:192.0.2.1"),
        ("::ffff:0.0.0.0/96", "203.0.113.9"),
    ] {
        assert!(
            range(written).contains(ip(address)),
            "{written} holds {address}"
        );
    }
    for (written, address) in [
        ("192.0.2.0/24", "::ffff:192.0.3.1"),
        ("192.0.2.0/24", "::192.0.2.1"),
        ("192.0.2.0/24", "64:ff9b::192.0.2.1"),
        ("::/64", "::ffff:192.0.2.1"),
        ("::fffe:0:0/95", "192.0.2.1"),
        ("::ffff:192.0.2.0/120", "::192.0.2.1"),
    ] {
        assert!(
            !range(written).contains(ip(address)),
            "{written} does not hold {address}"
        );
    }
}

#[test]
fn a_client_is_keyed_by_its_ipv4_address_or_its_ipv6_64() {
    for (address, keyed) in [
        ("192.0.2.1", "192.0.2.1/32"),
        ("::ffff:192.0.2.1", "192.0.2.1/32"),
        ("2001:db8:1:2:3:4:5:6", "2001:db8:1:2::/64"),
        ("2001:db8:1:2::", "2001:db8:1:2::/64"),
        ("::1", "::/64"),
        ("::192.0.2.1", "::/64"),
        ("fe80::1", "fe80::/64"),
    ] {
        assert_eq!(key(ip(address)).to_string(), keyed, "{address}");
    }
    assert_eq!(
        key(ip("2001:db8:1:2:aaaa::1")),
        key(ip("2001:db8:1:2:bbbb::2"))
    );
    assert_ne!(key(ip("2001:db8:1:2::1")), key(ip("2001:db8:1:3::1")));
}
