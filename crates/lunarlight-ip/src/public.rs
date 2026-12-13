//! Whether an address is public: one a host out on the internet may hold,
//! and nothing closer.
//!
//! A check of where a request may go, a log that counts its visitors and a
//! list of who may sign in each ask it, and each that keeps a list of its
//! own refuses a different set: one forgets a documentation range, another
//! multicast, a third the IPv6 that carries a private IPv4 address. Here it
//! has one answer, IANA's.
//!
//! An address is judged by IANA's registries of special-purpose addresses,
//! which [`special`] reads: one that a block of them holding it says is not
//! globally reachable is not public, whatever a narrower block says, so all
//! of `192.0.0.0/24` and `2001::/23` is refused, their anycast addresses
//! among them, and a block the registry adds is refused once the registry
//! is taken. Beside them are the blocks IANA's registries of address space
//! hold back: IPv4's multicast, whose addresses are groups and not hosts,
//! and, for IPv6, everything outside `2000::/3`, the one block addresses on
//! the internet are handed out from, the ranges nobody has defined yet
//! among it. Within `2000::/3`, the block around the retired 6bone is held
//! back too.
//!
//! An IPv6 address that carries an IPv4 one is judged by the IPv4 address
//! it carries, because that is where a connection to it ends up: mapped,
//! translated, NAT64 and 6to4 alike. Two forms are judged as the IPv6
//! addresses they are instead. Teredo's block, `2001::/32`, lies in
//! `2001::/23`, so no Teredo address is public, whatever server and client
//! it carries. An IPv4-compatible address, in `::/96`, lies outside
//! `2000::/3`: RFC 4291 deprecates the form and nothing routes it, so no
//! host on the internet holds one, while a stack that still reads one may
//! connect to whatever IPv4 address it carries. None is public, whatever it
//! carries, and `::` and `::1` among them are refused as the unspecified
//! address and loopback they are. An ISATAP identifier may sit under any prefix, so
//! both its prefix and the IPv4 address it carries are judged. A network
//! may translate under a prefix of its own choosing, and no address says
//! that it does, so on such a network a caller has to judge the addresses
//! it translates to itself.

use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::{Carried, Range, special};

/// IPv4's multicast block, which IANA's IPv4 address space registry sets
/// aside as `Multicast`. Its addresses are groups, not hosts, and the
/// registry of special-purpose addresses leaves them to a registry of their
/// own, so it holds no block of them.
const MULTICAST_V4: &str = "224.0.0.0/4";

/// The block IANA's IPv6 address space registry hands addresses on the
/// internet out from, `Global Unicast`. Every other block of it is reserved
/// by the IETF, a network's own (unique-local and link-local) or multicast.
const GLOBAL_V6: &str = "2000::/3";

/// The block within [`GLOBAL_V6`] around the retired 6bone, `3ffe::/16`,
/// which IANA's registry of IPv6 global unicast assignments holds back or
/// sets aside for documentation, and whose `3ffe:831f::/32` old stacks
/// still use for Teredo.
const RETIRED_V6: &str = "3ff0::/12";

/// Whether `address` is public: no registry of IANA's says it is not out on
/// the internet, and, where it carries an IPv4 address, that address is
/// public too. No IPv4-compatible address is public.
///
/// It is not loopback, unspecified, a private network's, shared, link-local,
/// unique-local, documentation, benchmarking, a protocol's own, reserved,
/// broadcast or multicast. The module's own documentation says how each
/// registry is read.
#[must_use]
pub fn public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => public_v4(address),
        IpAddr::V6(address) => public_v6(address),
    }
}

fn public_v4(address: Ipv4Addr) -> bool {
    let address = IpAddr::V4(address);
    reachable(address) && !listed(MULTICAST_V4, address)
}

fn public_v6(address: Ipv6Addr) -> bool {
    match Carried::of(address) {
        // ISATAP, under whatever prefix a site has: the prefix is judged too.
        Some(Carried::Isatap(carried)) if !public_v4(carried) => false,
        // Teredo and IPv4-compatible are judged as the IPv6 addresses they
        // are: the registry refuses Teredo with the rest of `2001::/23`, and
        // `::/96` lies outside `2000::/3`.
        Some(Carried::Teredo { .. } | Carried::Compatible(_) | Carried::Isatap(_)) | None => {
            let address = IpAddr::V6(address);
            listed(GLOBAL_V6, address) && !listed(RETIRED_V6, address) && reachable(address)
        }
        // Mapped, translated, NAT64 and 6to4.
        Some(carried) => public_v4(carried.ipv4()),
    }
}

/// Whether no block of the registries of special-purpose addresses that
/// holds `address` says it is not globally reachable.
fn reachable(address: IpAddr) -> bool {
    special(address).all(|block| block.globally_reachable != Some(false))
}

/// Whether `range` holds `address`.
fn listed(range: &str, address: IpAddr) -> bool {
    Range::read(range).is_ok_and(|range| range.contains(address))
}

#[cfg(test)]
mod tests;
