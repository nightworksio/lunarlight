//! Which addresses are not out on the internet, classed by what the address
//! is.
//!
//! An address is judged by IANA's registries of special-purpose addresses,
//! which `lunarlight-ip` holds: one that a block of them holding it says is
//! not globally reachable is internal, whatever a narrower block says, so
//! all of `192.0.0.0/24` and `2001::/23` is refused, their anycast addresses
//! among them, and a block the registry adds is refused when the registry is
//! taken. Beside them are the ranges no registry of special purposes holds:
//! multicast, and one public address a cloud answers its own machines at.
//! For IPv6 the global range is the other way round: only `2000::/3` is
//! handed out as addresses on the internet, so anything else is internal,
//! the ranges nobody has defined yet among it.
//!
//! An IPv6 address that carries an IPv4 one is classed by the IPv4 address
//! it carries, because that is where a connection to it ends up. Teredo is
//! the exception: its block, `2001::/32`, lies in `2001::/23`, so every
//! Teredo address is refused, whatever server and client it carries. A network
//! may translate under a prefix of its own choosing, and no address says
//! that it does, so on such a network the gateway has to refuse internal
//! addresses.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use lunarlight_ip::{Carried, Range, special};

/// The IPv4 ranges no request goes to that no registry of special-purpose
/// addresses holds.
const ALSO_V4: [&str; 2] = [
    // Multicast, which has a registry of its own.
    "224.0.0.0/4",
    // A public address at which one cloud answers its own machines with
    // their configuration, and which leads nowhere from anywhere else.
    "168.63.129.16/32",
];

/// The IPv6 range addresses on the internet are handed out from.
const GLOBAL_V6: &str = "2000::/3";

/// The ranges within [`GLOBAL_V6`] no request goes to that no registry of
/// special-purpose addresses holds: a test network that was retired, about
/// the documentation range the registry holds.
const ALSO_V6: [&str; 1] = ["3ff0::/12"];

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
    let address = IpAddr::V4(address);
    unreachable(address) || listed(&ALSO_V4, address)
}

fn internal_v6(address: Ipv6Addr) -> bool {
    match Carried::of(address) {
        // ISATAP, under whatever prefix a site has: the prefix is judged too.
        Some(Carried::Isatap(carried)) if internal_v4(carried) => true,
        // Teredo is judged as the IPv6 address it is, which the registry
        // refuses with the rest of `2001::/23`.
        Some(Carried::Teredo { .. } | Carried::Isatap(_)) | None => {
            let address = IpAddr::V6(address);
            !listed(&[GLOBAL_V6], address) || listed(&ALSO_V6, address) || unreachable(address)
        }
        // Mapped, compatible, translated, NAT64 and 6to4.
        Some(carried) => internal_v4(carried.ipv4()),
    }
}

/// Whether a block of the registries of special-purpose addresses that
/// holds `address` says it is not globally reachable.
fn unreachable(address: IpAddr) -> bool {
    special(address).any(|block| block.globally_reachable == Some(false))
}

/// Whether one of `ranges` holds `address`.
fn listed(ranges: &[&str], address: IpAddr) -> bool {
    ranges
        .iter()
        .filter_map(|range| Range::read(range).ok())
        .any(|range| range.contains(address))
}

#[cfg(test)]
mod tests;
