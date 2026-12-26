//! The shared vectors of `vectors/ip/`, run through this crate.
//!
//! They hold which texts are addresses and ranges and how each is written,
//! the IPv4 address an IPv6 one carries, the range a client is counted by,
//! every block of IANA's special-purpose registries that holds an address,
//! whether an address is public, and the ranges whose addresses are not.
//!
//! # The shapes
//!
//! An address is written as RFC 5952 recommends: hexadecimal digits in
//! lower case with no zero before a digit, the longest run of two or more
//! zero groups (the first of equals) as `::`, and an IPv4-mapped address as
//! `::ffff:` and its IPv4 part in dotted decimal. A range is its first
//! address, `/` and its prefix. A refusal is `{ "error": <kind> }`, one of
//! `empty`, `too_long`, `zone`, `address`, `prefix` or `host_bits`, the
//! first that applies in that order, a text's length bound (45 bytes for an
//! address, 49 for a range, counted in UTF-8) asked before anything else is.
//!
//! - `address/…`: `input` is `{ "text" }`. `expect` is
//!   `{ "ok": { "address", "version" } }`: the address as it is written,
//!   and 4 or 6.
//! - `carried/…`: `input` is `{ "address" }`. `expect` is `{ "ok": null }`
//!   where it carries no IPv4 address, and otherwise
//!   `{ "ok": { "form", "ipv4", "server" } }`: `mapped`, `compatible`,
//!   `translated`, `nat64`, `6to4`, `teredo` or `isatap`, the IPv4 address
//!   a connection ends at (a Teredo client's), and the Teredo server's
//!   address, `null` for every other form.
//! - `range/read/…`: `input` is `{ "text" }`, an address and a prefix or an
//!   address alone. `expect` is `{ "ok": { "range", "first", "last",
//!   "prefix" } }`, `last` the last address the range holds: before the
//!   IPv4-mapped block for an IPv6 range of fewer than 96 bits that ends
//!   with it.
//! - `range/around/…`: `input` is `{ "address", "prefix" }`. `expect` is
//!   `{ "ok": <range> }`, the address with every bit past the prefix
//!   cleared, or `{ "error": "prefix" }`.
//! - `range/contains/…`: `input` is `{ "range", "address" }`. `expect` is
//!   `{ "ok": <bool> }`, an IPv4-mapped address matched as the IPv4 host it
//!   maps, and a range within `::ffff:0:0/96` of a prefix of 96 or more as
//!   the IPv4 range it maps.
//! - `key/…`: `input` is `{ "address" }`. `expect` is `{ "ok": <range> }`:
//!   an IPv4 address, or the IPv4 host an IPv4-mapped one maps, as its
//!   `/32`, and an IPv6 address as its `/64`.
//! - `special/…`: `input` is `{ "address" }`. `expect` is
//!   `{ "ok": [ … ] }`, every block holding it, the widest first, each
//!   `{ "range", "name", "source", "destination", "forwardable",
//!   "globally_reachable", "reserved_by_protocol" }`, a flag `null` where
//!   the registry says `N/A` or nothing. `special/ipv4/` and
//!   `special/ipv6/` hold the first and the last address of every block,
//!   which `crates/lunarlight-ip/data/regenerate.py` writes.
//! - `public/…`: `input` is `{ "address" }`. `expect` is `{ "ok": <bool> }`,
//!   whether the address is public: no block of the registries that holds
//!   it says it is not globally reachable, it is not IPv4 multicast, an IPv6
//!   address is in `2000::/3` and not in `3ff0::/12`, and an IPv6 address
//!   that carries an IPv4 one carries a public one (but by Teredo, which
//!   the registry refuses with `2001::/23`, or IPv4-compatible, which lies
//!   outside `2000::/3`).
//! - `not-public/…`: `input` is `{}`. `expect` is `{ "ok": [<range>] }`,
//!   the ranges whose addresses are not public, IPv4's first and each in
//!   the order of its addresses, with none that a wider one holds.

#[cfg(test)]
mod runner {
    use std::net::IpAddr;

    use lunarlight_ip::{Carried, Range, key, not_public, public, read, special};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Address {
        address: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Nothing {}

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Around {
        address: String,
        prefix: u8,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Holds {
        range: String,
        address: String,
    }

    fn input<T: for<'de> Deserialize<'de>>(input: Json) -> T {
        serde_json::from_value(input).unwrap()
    }

    fn address(written: &str) -> IpAddr {
        read(written).unwrap()
    }

    fn version(address: IpAddr) -> u8 {
        if address.is_ipv4() { 4 } else { 6 }
    }

    fn read_address(given: Json) -> Json {
        let Text { text } = input(given);
        match read(&text) {
            Ok(address) => {
                json!({ "ok": { "address": address.to_string(), "version": version(address) } })
            }
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    fn carried(given: Json) -> Json {
        let Address { address: written } = input(given);
        let IpAddr::V6(six) = address(&written) else {
            return json!({ "ok": null });
        };
        match Carried::of(six) {
            None => json!({ "ok": null }),
            Some(carried) => json!({ "ok": {
                "form": carried.name(),
                "ipv4": carried.ipv4().to_string(),
                "server": carried.server().map(|server| server.to_string()),
            } }),
        }
    }

    fn range_read(given: Json) -> Json {
        let Text { text } = input(given);
        match Range::read(&text) {
            Ok(range) => json!({ "ok": {
                "range": range.to_string(),
                "first": range.first().to_string(),
                "last": range.last().to_string(),
                "prefix": range.prefix(),
            } }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    fn around(given: Json) -> Json {
        let Around {
            address: written,
            prefix,
        } = input(given);
        match Range::around(address(&written), prefix) {
            Ok(range) => json!({ "ok": range.to_string() }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    fn contains(given: Json) -> Json {
        let Holds {
            range,
            address: written,
        } = input(given);
        let range = Range::read(&range).unwrap();
        json!({ "ok": range.contains(address(&written)) })
    }

    fn keyed(given: Json) -> Json {
        let Address { address: written } = input(given);
        json!({ "ok": key(address(&written)).to_string() })
    }

    fn blocks(given: Json) -> Json {
        let Address { address: written } = input(given);
        let held: Vec<Json> = special(address(&written))
            .map(|block| {
                json!({
                    "range": block.range.to_string(),
                    "name": block.name,
                    "source": block.source,
                    "destination": block.destination,
                    "forwardable": block.forwardable,
                    "globally_reachable": block.globally_reachable,
                    "reserved_by_protocol": block.reserved_by_protocol,
                })
            })
            .collect();
        json!({ "ok": held })
    }

    fn answered_public(given: Json) -> Json {
        let Address { address: written } = input(given);
        json!({ "ok": public(address(&written)) })
    }

    fn listed(given: Json) -> Json {
        let Nothing {} = input(given);
        let ranges: Vec<String> = not_public().iter().map(ToString::to_string).collect();
        json!({ "ok": ranges })
    }

    fn answer_case(case: &str, given: Json) -> Json {
        let mut parts = case.split('/');
        match (parts.next(), parts.next()) {
            (Some("address"), _) => read_address(given),
            (Some("carried"), _) => carried(given),
            (Some("range"), Some("read")) => range_read(given),
            (Some("range"), Some("around")) => around(given),
            (Some("range"), Some("contains")) => contains(given),
            (Some("key"), _) => keyed(given),
            (Some("special"), _) => blocks(given),
            (Some("public"), _) => answered_public(given),
            (Some("not-public"), _) => listed(given),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ip"),
            "ip",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
