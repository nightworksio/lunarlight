//! Which addresses are not out on the internet, classed by what the address
//! is.
//!
//! An IPv4 address is judged by the ranges set aside: this machine, a network
//! of its own, documentation, benchmarking, multicast, reserved. For IPv6 it
//! is the other way round: only `2000::/3` is handed out as addresses on the
//! internet, so anything else is internal, the ranges nobody has defined yet
//! among it.
//!
//! An IPv6 address that carries an IPv4 one is classed by the IPv4 address it
//! carries, because that is where a connection to it ends up. A network may
//! translate under a prefix of its own choosing, and no address says that it
//! does, so on such a network the gateway has to refuse internal addresses.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The IPv4 ranges no request goes to, as a network and its prefix length.
const INTERNAL_V4: [(Ipv4Addr, u8); 15] = [
    // "This network", the unspecified address among it.
    (Ipv4Addr::UNSPECIFIED, 8),
    // Private.
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    // Shared address space, where a carrier's NAT sits.
    (Ipv4Addr::new(100, 64, 0, 0), 10),
    // Loopback.
    (Ipv4Addr::new(127, 0, 0, 0), 8),
    // A public address at which one cloud answers its own machines with
    // their configuration, and which leads nowhere from anywhere else.
    (Ipv4Addr::new(168, 63, 129, 16), 32),
    // Link-local, where most clouds' metadata answers.
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    // Private.
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    // IETF protocol assignments.
    (Ipv4Addr::new(192, 0, 0, 0), 24),
    // Documentation.
    (Ipv4Addr::new(192, 0, 2, 0), 24),
    // Private.
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    // Benchmarking.
    (Ipv4Addr::new(198, 18, 0, 0), 15),
    // Documentation.
    (Ipv4Addr::new(198, 51, 100, 0), 24),
    // Documentation.
    (Ipv4Addr::new(203, 0, 113, 0), 24),
    // Multicast.
    (Ipv4Addr::new(224, 0, 0, 0), 4),
    // Reserved for future use, the broadcast address among it.
    (Ipv4Addr::new(240, 0, 0, 0), 4),
];

/// The IPv6 range addresses on the internet are handed out from.
const GLOBAL_V6: (Ipv6Addr, u8) = (Ipv6Addr::new(0x2000, 0, 0, 0, 0, 0, 0, 0), 3);

/// The ranges within [`GLOBAL_V6`] no request goes to.
const INTERNAL_V6: [(Ipv6Addr, u8); 3] = [
    // IETF protocol assignments, benchmarking and overlay identifiers among
    // them.
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 23),
    // Documentation.
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32),
    // Documentation, and a test network that was retired.
    (Ipv6Addr::new(0x3ff0, 0, 0, 0, 0, 0, 0, 0), 12),
];

/// Whether `address` is not out on the internet: this machine's own, a
/// private network's, a cloud's metadata service, or set aside for something
/// that is not a host anyone may reach.
#[must_use]
pub fn internal(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => internal_v4(address),
        IpAddr::V6(address) => internal_v6(address),
    }
}

fn internal_v4(address: Ipv4Addr) -> bool {
    INTERNAL_V4.iter().any(|(network, prefix)| {
        // A prefix of 0 takes every address: a shift by the whole width is
        // none, and answers as one.
        let host_bits = u32::from(32_u8.saturating_sub(*prefix));
        (u32::from(address) ^ u32::from(*network))
            .checked_shr(host_bits)
            .unwrap_or(0)
            == 0
    })
}

fn internal_v6(address: Ipv6Addr) -> bool {
    match address.segments() {
        // Compatible, the unspecified address and loopback among them, and
        // mapped. Translated. NAT64.
        [0, 0, 0, 0, 0, 0 | 0xffff, high, low]
        | [0, 0, 0, 0, 0xffff, 0, high, low]
        | [0x64, 0xff9b, 0, 0, 0, 0, high, low]
        // 6to4.
        | [0x2002, high, low, ..] => internal_v4(carried(high, low)),
        // Teredo: its server's address, and its client's written inverted.
        [0x2001, 0, high, low, _, _, client_high, client_low] => {
            internal_v4(carried(high, low)) || internal_v4(carried(!client_high, !client_low))
        }
        // ISATAP, under whatever prefix a site has.
        [_, _, _, _, 0 | 0x200, 0x5efe, high, low] if internal_v4(carried(high, low)) => true,
        _ => !within(address, GLOBAL_V6) || INTERNAL_V6.iter().any(|range| within(address, *range)),
    }
}

/// The IPv4 address whose high and low halves these are.
fn carried(high: u16, low: u16) -> Ipv4Addr {
    let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
    Ipv4Addr::new(a, b, c, d)
}

/// Whether `address` is in the range of this network and prefix length.
fn within(address: Ipv6Addr, (network, prefix): (Ipv6Addr, u8)) -> bool {
    // A prefix of 0 takes every address: a shift by the whole width is none,
    // and answers as one.
    let host_bits = u32::from(128_u8.saturating_sub(prefix));
    (u128::from(address) ^ u128::from(network))
        .checked_shr(host_bits)
        .unwrap_or(0)
        == 0
}

#[cfg(test)]
mod tests;
