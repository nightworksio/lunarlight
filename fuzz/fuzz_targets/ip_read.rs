//! `lunarlight_ip` reads any text as an address and as a range without
//! stopping the process, and answers each as it promises.
//!
//! An address it reads is the one the standard library reads from the same
//! text, is written in a form that reads back as itself, and is held by the
//! range of every prefix around it, by its key and by every block of the
//! registries said to hold it; around an IPv4-mapped address, a prefix
//! shorter than the 96 bits before the host it maps is refused. An address
//! that carries nothing is public only where no block that holds it says it
//! is not globally reachable; one that carries an IPv4 address is public
//! just where that one is, a Teredo or IPv4-compatible address never and
//! an ISATAP one only where its IPv4 address is. A range it reads has no
//! bit set past its prefix, is written in a form that reads back as itself,
//! and holds its first and its last address and nothing just outside them.
//! A text it refuses is refused by the kind its text calls for.

#![no_main]

use std::net::IpAddr;

use libfuzzer_sys::fuzz_target;
use lunarlight_ip::{
    Carried, Error, MOST_ADDRESS_BYTES, MOST_RANGE_BYTES, Range, key, public, read, special,
};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    match read(text) {
        Ok(address) => address_read(text, address),
        Err(refused) => {
            refused_for(text, refused, MOST_ADDRESS_BYTES);
            if text.len() <= MOST_ADDRESS_BYTES && !text.contains('%') {
                assert!(text.parse::<IpAddr>().is_err(), "{text:?} is an address");
            }
        }
    }
    match Range::read(text) {
        Ok(range) => range_read(range),
        Err(refused) => refused_for(text, refused, MOST_RANGE_BYTES),
    }
});

/// Every promise an address read from `text` keeps.
fn address_read(text: &str, address: IpAddr) {
    assert_eq!(text.parse::<IpAddr>(), Ok(address));
    assert_eq!(read(&address.to_string()), Ok(address));
    let bits = if address.is_ipv4() { 32 } else { 128 };
    // A mapped address is the IPv4 host it maps, which no range of fewer
    // bits than those before it holds.
    let shortest = match address {
        IpAddr::V6(six) if six.to_ipv4_mapped().is_some() => 96,
        _ => 0,
    };
    for prefix in 0..shortest {
        assert_eq!(Range::around(address, prefix), Err(Error::Prefix));
    }
    for prefix in shortest..=bits {
        let around = Range::around(address, prefix).expect("a prefix within the address");
        assert!(around.contains(address), "{around} does not hold {address}");
        assert_eq!(Range::read(&around.to_string()), Ok(around));
    }
    assert_eq!(Range::around(address, bits + 1), Err(Error::Prefix));
    assert!(key(address).contains(address));
    for block in special(address) {
        assert!(
            block.range.contains(address),
            "{} does not hold {address}",
            block.range
        );
    }
    let carries = match address {
        IpAddr::V6(six) => Carried::of(six).is_some(),
        IpAddr::V4(_) => false,
    };
    if public(address) && !carries {
        assert!(
            special(address).all(|block| block.globally_reachable != Some(false)),
            "{address} is public in a block that is not globally reachable"
        );
    }
    if let IpAddr::V6(six) = address
        && let Some(carried) = Carried::of(six)
    {
        assert!(!carried.name().is_empty());
        if let Carried::Mapped(four) = carried {
            assert_eq!(key(address), key(IpAddr::V4(four)));
        }
        let four = IpAddr::V4(carried.ipv4());
        match carried {
            Carried::Teredo { .. } => assert!(!public(address), "{address} is Teredo"),
            Carried::Compatible(_) => {
                assert!(!public(address), "{address} is IPv4-compatible");
            }
            Carried::Isatap(_) => assert!(!public(address) || public(four)),
            _ => assert_eq!(public(address), public(four), "{address} and {four}"),
        }
    }
}

/// Every promise a range keeps.
fn range_read(range: Range) {
    assert_eq!(Range::around(range.first(), range.prefix()), Ok(range));
    assert_eq!(Range::read(&range.to_string()), Ok(range));
    assert!(range.contains(range.first()) && range.contains(range.last()));
    let outside = match (range.first(), range.last()) {
        (IpAddr::V4(first), IpAddr::V4(last)) => [
            first
                .to_bits()
                .checked_sub(1)
                .map(|bits| IpAddr::from(bits.to_be_bytes())),
            last.to_bits()
                .checked_add(1)
                .map(|bits| IpAddr::from(bits.to_be_bytes())),
        ],
        (IpAddr::V6(first), IpAddr::V6(last)) => [
            first
                .to_bits()
                .checked_sub(1)
                .map(|bits| IpAddr::from(bits.to_be_bytes())),
            last.to_bits()
                .checked_add(1)
                .map(|bits| IpAddr::from(bits.to_be_bytes())),
        ],
        _ => panic!("a range's ends are of one family"),
    };
    for address in outside.into_iter().flatten() {
        assert!(!range.contains(address), "{range} holds {address}");
    }
}

/// Every promise a refusal of `text` keeps, where the longest text read is
/// `most` bytes.
fn refused_for(text: &str, refused: Error, most: usize) {
    match refused {
        Error::Empty => assert!(text.is_empty() || text.starts_with('/')),
        Error::TooLong => assert!(text.len() > MOST_ADDRESS_BYTES),
        Error::Zone => assert!(text.contains('%')),
        _ => assert!(text.len() <= most),
    }
}
