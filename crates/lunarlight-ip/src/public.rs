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
//! which [`special`](crate::special()) reads: one that a block of them
//! holding it says is not globally reachable is not public, whatever a
//! narrower block says, so all of `192.0.0.0/24` and `2001::/23` is
//! refused, their anycast addresses among them, and a block the registry
//! adds is refused once the registry is taken. Beside them are the blocks IANA's registries of address space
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
//! address and loopback they are. An ISATAP identifier may sit under any
//! prefix, 6to4's among them, so both its prefix and the IPv4 address it
//! carries are judged. A
//! network may translate under a prefix of its own choosing, and no address
//! says that it does, so on such a network a caller has to judge the
//! addresses it translates to itself.

use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::special::blocks;
use crate::{Carried, Range};

/// The blocks IANA's registries of address space hold back, beside those
/// its registries of special-purpose addresses say are not globally
/// reachable.
///
/// - `224.0.0.0/4` is IPv4's `Multicast`. Its addresses are groups, not
///   hosts, and the registry of special-purpose addresses leaves them to a
///   registry of their own, so it holds no block of them.
/// - `::/3`, `4000::/2` and `8000::/1` are all of IPv6 but `2000::/3`,
///   `Global Unicast`, the one block addresses on the internet are handed
///   out from. Every other is reserved by the IETF, a network's own
///   (unique-local and link-local) or multicast.
/// - `3ff0::/12` is the block within `2000::/3` around the retired 6bone,
///   `3ffe::/16`, which IANA's registry of IPv6 global unicast assignments
///   holds back or sets aside for documentation, and whose
///   `3ffe:831f::/32` old stacks still use for Teredo.
const HELD_BACK: [&str; 5] = ["224.0.0.0/4", "::/3", "3ff0::/12", "4000::/2", "8000::/1"];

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

/// The ranges whose addresses are not public, in the order of their
/// addresses, IPv4's first: every block of the registries that says it is
/// not globally reachable and every block held back beside them, but those
/// a wider one of them holds.
///
/// It is the table [`public`] judges by, for a firewall's rules or a list a
/// caller shows. An address is asked of [`public`] and not of this list: an
/// IPv6 address that carries an IPv4 one, IPv4-mapped, translated, through
/// NAT64 or by 6to4, is judged by the IPv4 address it carries and by no
/// IPv6 range here, though `::/3` holds NAT64's block, and an ISATAP
/// address by that address beside its prefix.
#[must_use]
pub fn not_public() -> Vec<Range> {
    let every: Vec<Range> = refused().collect();
    let mut widest: Vec<Range> = every
        .iter()
        .copied()
        .filter(|range| !every.iter().any(|wider| holds(*wider, *range)))
        .collect();
    widest.sort_unstable();
    widest
}

/// Whether `wider` holds all of `range`, and more.
fn holds(wider: Range, range: Range) -> bool {
    wider.prefix() < range.prefix() && wider.contains(range.first())
}

/// Every range an address that is not public is in, those within another
/// included.
///
/// The block of IPv4-mapped addresses is left out: an address in it is the
/// IPv4 host it maps wherever a range is matched, so the block would hold
/// every IPv4 address there is, and each is judged as itself.
fn refused() -> impl Iterator<Item = Range> {
    let held_back = HELD_BACK.iter().filter_map(|range| Range::read(range).ok());
    let unreachable = blocks()
        .filter(|block| block.globally_reachable == Some(false))
        .map(|block| block.range)
        .filter(|range| !mapped(range.first()));
    held_back.chain(unreachable)
}

/// Whether `address` is an IPv4-mapped one.
fn mapped(address: IpAddr) -> bool {
    address.to_canonical() != address
}

fn public_v4(address: Ipv4Addr) -> bool {
    unlisted(IpAddr::V4(address))
}

fn public_v6(address: Ipv6Addr) -> bool {
    // ISATAP's identifier, under whatever prefix a site has, 6to4's among
    // them: the IPv4 address it carries is judged, and the prefix too.
    if crate::carried::isatap(address).is_some_and(|carried| !public_v4(carried)) {
        return false;
    }
    match Carried::of(address) {
        // Teredo and IPv4-compatible are judged as the IPv6 addresses they
        // are: the registry refuses Teredo with the rest of `2001::/23`, and
        // `::/96` lies outside `2000::/3`.
        Some(Carried::Teredo { .. } | Carried::Compatible(_) | Carried::Isatap(_)) | None => {
            unlisted(IpAddr::V6(address))
        }
        // Mapped, translated, NAT64 and 6to4.
        Some(carried) => public_v4(carried.ipv4()),
    }
}

/// Whether no range that is not public holds `address`.
fn unlisted(address: IpAddr) -> bool {
    !refused().any(|range| range.contains(address))
}

#[cfg(test)]
mod tests;
