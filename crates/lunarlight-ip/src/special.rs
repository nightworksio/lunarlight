//! IANA's registries of special-purpose addresses: the blocks set aside
//! for a purpose other than a host's own address on the internet, and what
//! each registry says of them.
//!
//! Both registries are read from `data/special.txt`, which
//! `data/regenerate.py` writes from the files IANA publishes, the date of
//! each registry first. They grow: a block is added when an RFC sets one
//! aside, as `5f00::/16` was in 2024, so a newer registry is taken by
//! running the script again, and a check that has to refuse every block
//! reads them here rather than from a list of its own.

use core::net::IpAddr;

use crate::Range;

/// The registries, a block to a line: its range, five flags and its name.
const REGISTRY: &str = include_str!("../data/special.txt");

/// A block of a registry of special-purpose addresses, and what the
/// registry says of the addresses in it.
///
/// A flag is `None` where the registry says `N/A`, or nothing, as it does
/// for a block it has deprecated. A note the registry adds to a flag, such
/// as that a more specific block may say otherwise, is left out: every
/// block that holds an address is answered, so the more specific one is
/// there to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Special {
    /// The block.
    pub range: Range,
    /// Its name in the registry, as IANA writes it, such as `Private-Use`.
    pub name: &'static str,
    /// Whether an address of the block may be the source of a packet.
    pub source: Option<bool>,
    /// Whether an address of the block may be the destination of a packet.
    pub destination: Option<bool>,
    /// Whether a router may forward a packet with an address of the block.
    pub forwardable: Option<bool>,
    /// Whether a packet with an address of the block may be forwarded
    /// beyond the network it is in, across the internet.
    pub globally_reachable: Option<bool>,
    /// Whether the block is set aside by a protocol itself, rather than for
    /// a use a network may choose.
    pub reserved_by_protocol: Option<bool>,
}

/// Every block of the registries that holds `address`, the widest first.
///
/// An address is in the blocks of its own family alone:
/// `::ffff:127.0.0.1` is in the IPv4-mapped block, and
/// [`Carried`](crate::Carried) says which IPv4 address it maps, whose
/// blocks are asked for apart. Most addresses on the internet are in no
/// block.
pub fn special(address: IpAddr) -> impl Iterator<Item = Special> {
    blocks()
        .filter(move |block| block.range.first().is_ipv4() == address.is_ipv4())
        .filter(move |block| block.range.contains(address))
}

/// Every block of the registries, in the order they hold them.
pub(crate) fn blocks() -> impl Iterator<Item = Special> {
    REGISTRY.lines().filter_map(block)
}

/// The block a line of the registries writes, or nothing for the line of a
/// registry's date.
fn block(line: &'static str) -> Option<Special> {
    let (range, rest) = line.split_once(' ')?;
    let (flags, name) = rest.split_once(' ')?;
    let range = Range::read(range).ok()?;
    let [
        source,
        destination,
        forwardable,
        globally_reachable,
        reserved_by_protocol,
    ] = flags.as_bytes()
    else {
        return None;
    };
    Some(Special {
        range,
        name,
        source: flag(*source),
        destination: flag(*destination),
        forwardable: flag(*forwardable),
        globally_reachable: flag(*globally_reachable),
        reserved_by_protocol: flag(*reserved_by_protocol),
    })
}

/// A flag as a line writes it: `t`, `f`, or `-` for none.
const fn flag(written: u8) -> Option<bool> {
    match written {
        b't' => Some(true),
        b'f' => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
