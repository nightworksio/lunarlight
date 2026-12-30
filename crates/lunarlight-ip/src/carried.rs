//! The IPv4 address an IPv6 address carries, and the form it carries it
//! in.
//!
//! A connection to such an address ends at the IPv4 one, through the
//! machine's own stack, a translator or a tunnel, so whoever judges where a
//! connection goes judges the IPv4 address as well as the IPv6 one, and a
//! list that holds the IPv4 host holds it in every form.

use core::net::{Ipv4Addr, Ipv6Addr};

/// The interface identifier's first group of an ISATAP address: `0` for an
/// IPv4 address of a network's own, `0x200` for one that is unique the
/// world over (RFC 5214, section 6.1).
const ISATAP_LOCAL: u16 = 0;

/// See [`ISATAP_LOCAL`].
const ISATAP_GLOBAL: u16 = 0x200;

/// The interface identifier's second group of an ISATAP address.
const ISATAP: u16 = 0x5efe;

/// An IPv6 address that carries an IPv4 address, by the form it carries it
/// in, each holding the IPv4 address a connection to it ends at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Carried {
    /// `::ffff:0:0/96`, IPv4-mapped (RFC 4291, section 2.5.5.2): how a
    /// socket of both families shows an IPv4 peer, never sent on a wire.
    Mapped(Ipv4Addr),
    /// `::/96` but `::` and `::1`, IPv4-compatible (RFC 4291, section
    /// 2.5.5.1), deprecated and still read by some stacks. The unspecified
    /// address and loopback are the addresses they are, and carry nothing.
    Compatible(Ipv4Addr),
    /// `::ffff:0:0:0/96`, IPv4-translated (RFC 2765, section 2.1), which a
    /// stateless translator writes for an IPv6 host.
    Translated(Ipv4Addr),
    /// `64:ff9b::/96`, the well-known prefix of NAT64 (RFC 6052, section
    /// 2.1), which a translator reaches the IPv4 address through.
    Nat64(Ipv4Addr),
    /// `2002::/16`, 6to4 (RFC 3056, section 2), whose next 32 bits are the
    /// IPv4 address of the site's relay.
    SixToFour(Ipv4Addr),
    /// `2001::/32`, Teredo (RFC 4380, section 4), which carries its server's
    /// IPv4 address after the prefix and its client's, the one a connection
    /// ends at, in the last 32 bits with every bit inverted.
    Teredo {
        /// The Teredo server.
        server: Ipv4Addr,
        /// The client, as its NAT shows it to the IPv4 internet.
        client: Ipv4Addr,
    },
    /// An ISATAP interface identifier (RFC 5214, section 6.1),
    /// `0:5efe` or `200:5efe` and an IPv4 address, under any prefix. The
    /// prefix is a site's own, so an address is read as one by its last 64
    /// bits alone, and a host that happens to choose such an identifier is
    /// read as one too.
    Isatap(Ipv4Addr),
}

/// The IPv4 address an ISATAP interface identifier carries, whatever prefix
/// it sits under, a prefix that carries one of its own too.
pub(crate) fn isatap(address: Ipv6Addr) -> Option<Ipv4Addr> {
    match address.segments() {
        [_, _, _, _, ISATAP_LOCAL | ISATAP_GLOBAL, ISATAP, high, low] => {
            Some(Ipv4Addr::from_bits(u32::from(high) << 16 | u32::from(low)))
        }
        _ => None,
    }
}

impl Carried {
    /// The IPv4 address `address` carries, and the form it carries it in,
    /// or nothing where it carries none. The forms of a prefix are asked
    /// before ISATAP, whose identifier may sit under any of them.
    #[must_use]
    pub fn of(address: Ipv6Addr) -> Option<Self> {
        // The high half shifted past the low one: their sum is the bits of
        // both, and its mutants change them, where a `|` read as `^` would not.
        let pair =
            |high: u16, low: u16| Ipv4Addr::from_bits((u32::from(high) << 16) + u32::from(low));
        Some(match address.segments() {
            [0, 0, 0, 0, 0, 0xffff, high, low] => Self::Mapped(pair(high, low)),
            [0, 0, 0, 0, 0, 0, 0, 0 | 1] => return None,
            [0, 0, 0, 0, 0, 0, high, low] => Self::Compatible(pair(high, low)),
            [0, 0, 0, 0, 0xffff, 0, high, low] => Self::Translated(pair(high, low)),
            [0x64, 0xff9b, 0, 0, 0, 0, high, low] => Self::Nat64(pair(high, low)),
            [0x2002, high, low, ..] => Self::SixToFour(pair(high, low)),
            [0x2001, 0, high, low, _, _, client_high, client_low] => Self::Teredo {
                server: pair(high, low),
                client: pair(!client_high, !client_low),
            },
            _ => return isatap(address).map(Self::Isatap),
        })
    }

    /// The form's name, in `snake_case`: the same in every language, and
    /// what a vector expects.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Mapped(_) => "mapped",
            Self::Compatible(_) => "compatible",
            Self::Translated(_) => "translated",
            Self::Nat64(_) => "nat64",
            Self::SixToFour(_) => "6to4",
            Self::Teredo { .. } => "teredo",
            Self::Isatap(_) => "isatap",
        }
    }

    /// The IPv4 address a connection to the IPv6 one ends at: for Teredo,
    /// the client's.
    #[must_use]
    pub const fn ipv4(&self) -> Ipv4Addr {
        match *self {
            Self::Mapped(address)
            | Self::Compatible(address)
            | Self::Translated(address)
            | Self::Nat64(address)
            | Self::SixToFour(address)
            | Self::Teredo {
                client: address, ..
            }
            | Self::Isatap(address) => address,
        }
    }

    /// The Teredo server's IPv4 address, which a connection passes through,
    /// where the form is Teredo.
    #[must_use]
    pub const fn server(&self) -> Option<Ipv4Addr> {
        match *self {
            Self::Teredo { server, .. } => Some(server),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
