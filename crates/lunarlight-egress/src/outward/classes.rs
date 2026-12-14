//! Which addresses are not out on the internet, classed by what the address
//! is.
//!
//! An address is judged by `lunarlight-ip`'s [`public`], the one answer of
//! IANA's registries: its special-purpose blocks, IPv4's multicast and IPv6
//! outside `2000::/3`, each refused, an IPv6 address that carries an IPv4
//! one judged by the IPv4 address it carries, since that is where a
//! connection to it ends up, every Teredo address refused with the rest of
//! `2001::/23`, and every IPv4-compatible one with the rest of `::/96`,
//! which lies outside `2000::/3`, whatever IPv4 address it carries. A block
//! the registry adds is refused once the registry is taken there. A network
//! may translate under a prefix of its own choosing, and no address says
//! that it does, so on such a network the gateway has to refuse internal
//! addresses.
//!
//! Beside it is one public address no registry sets aside, at which a cloud
//! answers its own machines, refused in whatever form it is carried.

use std::net::IpAddr;

use lunarlight_ip::{Carried, Range, public};

/// The IPv4 ranges no request goes to that no registry of IANA's holds: a
/// public address at which one cloud answers its own machines with their
/// configuration, and which leads nowhere from anywhere else.
const ALSO_V4: [&str; 1] = ["168.63.129.16/32"];

/// Whether `address` is not out on the internet: this machine's own, a
/// private network's, a cloud's metadata service, or set aside for something
/// that is not a host anyone may reach.
#[must_use]
pub fn internal(address: IpAddr) -> bool {
    !public(address) || listed(&ALSO_V4, ends_at(address))
}

/// The address a connection to `address` ends at: the IPv4 address an IPv6
/// one carries, or the address itself. A host's own address is matched by
/// it too.
pub(crate) fn ends_at(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(six) => Carried::of(six).map_or(address, |carried| IpAddr::V4(carried.ipv4())),
        IpAddr::V4(_) => address,
    }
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
