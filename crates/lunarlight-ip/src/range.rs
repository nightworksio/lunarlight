//! A range of addresses in CIDR notation, and the range a client is
//! counted by.

use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::fmt;
use std::str::FromStr;

use crate::Error;
use crate::read::{MOST_RANGE_BYTES, read};

/// The prefix an IPv6 client is counted by. A household, a phone or a
/// machine at a host is given a whole `/64` at least (RFC 6177, RFC 7934),
/// and picks a new address in it as often as it likes, so a client counted
/// by its whole address is a new one with every address it picks.
pub const KEY_PREFIX_V6: u8 = 64;

/// The bits of an IPv4 address.
const BITS_V4: u8 = 32;

/// The bits of an IPv6 address.
const BITS_V6: u8 = 128;

/// The bits of an IPv6 address before the IPv4 address it maps.
const MAPPED_BITS: u8 = 96;

/// The address before the IPv4-mapped block, `::ffff:0:0/96`.
const BEFORE_MAPPED: Ipv6Addr = Ipv6Addr::new(0, 0, 0, 0, 0, 0xfffe, 0xffff, 0xffff);

/// The most digits of a prefix.
const MOST_PREFIX_DIGITS: usize = 3;

/// A range of addresses: its first address and how many leading bits every
/// address in it shares with that one.
///
/// It is written as CIDR writes it, `192.0.2.0/24` or `2001:db8::/32`: the
/// first address as [`read`](crate::read) reads one, a slash and the
/// prefix. A range is always its first address, with no bit set past its
/// prefix, so one range has one spelling and two ranges are equal where
/// they hold the same addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Range {
    first: IpAddr,
    prefix: u8,
}

impl Range {
    /// `text`, where it is a range: an address and a prefix after a slash,
    /// or an address alone, which is the range of that one address.
    ///
    /// The prefix is a whole number from 0 to 32 for IPv4 and to 128 for
    /// IPv6, with no zero before a digit.
    ///
    /// # Errors
    ///
    /// Where the text is empty, longer than
    /// [`MOST_RANGE_BYTES`](crate::MOST_RANGE_BYTES) (refused before it is
    /// read), its address is not one as [`read`](crate::read) says, its
    /// prefix is no prefix of its address, or a bit of its address past the
    /// prefix is set: `10.0.0.1/8` is refused rather than read as
    /// `10.0.0.0/8` or as `10.0.0.1/32`, since its writer meant one of them
    /// and a list that guessed would hold the other. [`Range::around`] masks
    /// those bits on purpose.
    pub fn read(text: &str) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::Empty);
        }
        if text.len() > MOST_RANGE_BYTES {
            return Err(Error::TooLong);
        }
        let Some((address, prefix)) = text.rsplit_once('/') else {
            let address = read(text)?;
            return Ok(Self {
                first: address,
                prefix: bits(address),
            });
        };
        let address = read(address)?;
        let prefix = prefix_of(prefix, bits(address)).ok_or(Error::Prefix)?;
        let first = masked(address, prefix);
        if first == address {
            Ok(Self { first, prefix })
        } else {
            Err(Error::HostBits)
        }
    }

    /// The range of `prefix` bits that holds `address`: the address with
    /// every bit past the prefix cleared. `192.0.2.77` around 24 is
    /// `192.0.2.0/24`.
    ///
    /// An IPv4-mapped address is the IPv4 host it maps, which
    /// [`contains`](Self::contains) matches only by an IPv4 range or a
    /// range within `::ffff:0:0/96`, so it is held by no range of fewer
    /// than 96 bits: `::ffff:192.0.2.77` around 64 would be `::/64`, which
    /// holds no IPv4 host, and a ban of it would ban everyone but the
    /// client. Such a prefix is refused, and the caller that wants the
    /// client's neighbours asks around the IPv4 address it maps.
    ///
    /// # Errors
    ///
    /// [`Error::Prefix`] where `prefix` is longer than the address, or
    /// shorter than 96 for an IPv4-mapped one.
    pub fn around(address: IpAddr, prefix: u8) -> Result<Self, Error> {
        let mapped = match address {
            IpAddr::V6(six) => six.to_ipv4_mapped().is_some(),
            IpAddr::V4(_) => false,
        };
        if prefix > bits(address) || (mapped && prefix < MAPPED_BITS) {
            return Err(Error::Prefix);
        }
        Ok(Self {
            first: masked(address, prefix),
            prefix,
        })
    }

    /// The first address of the range.
    #[must_use]
    pub const fn first(&self) -> IpAddr {
        self.first
    }

    /// The last address of the range: the first with every bit past the
    /// prefix set.
    ///
    /// An IPv6 range of fewer than 96 bits holds no IPv4-mapped address,
    /// as [`contains`](Self::contains) says, so one that ends with the
    /// IPv4-mapped block, from `::/80` to `::fffe:0:0/95`, ends at the
    /// address before it, `::fffe:ffff:ffff`: the last it holds.
    #[must_use]
    pub fn last(&self) -> IpAddr {
        // Every bit of `first` past the prefix is clear, as each range is
        // made, so `first | !mask` and `first ^ !mask` are one address. The
        // last is written as every bit but those of the prefix `first`
        // leaves clear, which no other operator answers alike.
        match self.first {
            IpAddr::V4(first) => IpAddr::V4(Ipv4Addr::from_bits(
                !(!first.to_bits() & mask_v4(self.prefix)),
            )),
            IpAddr::V6(first) => {
                let last = Ipv6Addr::from_bits(!(!first.to_bits() & mask_v6(self.prefix)));
                if self.prefix < MAPPED_BITS && last.to_ipv4_mapped().is_some() {
                    IpAddr::V6(BEFORE_MAPPED)
                } else {
                    IpAddr::V6(last)
                }
            }
        }
    }

    /// How many leading bits every address of the range shares.
    #[must_use]
    pub const fn prefix(&self) -> u8 {
        self.prefix
    }

    /// Whether `address` is in the range.
    ///
    /// An IPv4-mapped IPv6 address names the IPv4 host it maps, which a
    /// server on a socket of both families sees an IPv4 client as, so each
    /// is matched as that host: `192.0.2.0/24` holds `::ffff:192.0.2.1`, and
    /// `::ffff:192.0.2.0/120` holds `192.0.2.1`. An IPv6 range of a shorter
    /// prefix, such as `::/0`, holds the IPv6 addresses that map none, and
    /// no IPv4 address. Every other address is in a range of its own family
    /// alone.
    #[must_use]
    pub fn contains(&self, address: IpAddr) -> bool {
        let (first, prefix) = self.unmapped();
        match (first, address.to_canonical()) {
            (IpAddr::V4(first), IpAddr::V4(address)) => {
                (first.to_bits() ^ address.to_bits()) & mask_v4(prefix) == 0
            }
            (IpAddr::V6(first), IpAddr::V6(address)) => {
                (first.to_bits() ^ address.to_bits()) & mask_v6(prefix) == 0
            }
            _ => false,
        }
    }

    /// The range as it is matched: an IPv6 range within the IPv4-mapped
    /// block, of a prefix that reaches into the IPv4 part, as the IPv4
    /// range it maps.
    fn unmapped(&self) -> (IpAddr, u8) {
        match (self.first, self.prefix.checked_sub(MAPPED_BITS)) {
            (IpAddr::V6(first), Some(prefix)) => match first.to_ipv4_mapped() {
                Some(first) => (IpAddr::V4(first), prefix),
                None => (self.first, self.prefix),
            },
            _ => (self.first, self.prefix),
        }
    }
}

/// The range a client at `address` is counted by, for a rate limit or a
/// list of clients: an IPv4 address on its own, and an IPv6 address by
/// the range of [`KEY_PREFIX_V6`] bits that holds it. An IPv4-mapped
/// address is counted as the IPv4 host it maps.
///
/// Its text, such as `192.0.2.1/32` or `2001:db8:1:2::/64`, is the same for
/// every address of the client in every language, so it may be the key
/// itself.
#[must_use]
pub fn key(address: IpAddr) -> Range {
    let address = address.to_canonical();
    let prefix = match address {
        IpAddr::V4(_) => BITS_V4,
        IpAddr::V6(_) => KEY_PREFIX_V6,
    };
    Range {
        first: masked(address, prefix),
        prefix,
    }
}

/// `address` with every bit past the first `prefix` cleared.
fn masked(address: IpAddr, prefix: u8) -> IpAddr {
    match address {
        IpAddr::V4(address) => IpAddr::V4(Ipv4Addr::from_bits(address.to_bits() & mask_v4(prefix))),
        IpAddr::V6(address) => IpAddr::V6(Ipv6Addr::from_bits(address.to_bits() & mask_v6(prefix))),
    }
}

/// The bits of an address of `address`'s family.
const fn bits(address: IpAddr) -> u8 {
    match address {
        IpAddr::V4(_) => BITS_V4,
        IpAddr::V6(_) => BITS_V6,
    }
}

/// `written` as a prefix of at most `most` bits: digits alone, at most
/// three of them and no zero before a digit, so one prefix has one
/// spelling, as an address has.
fn prefix_of(written: &str, most: u8) -> Option<u8> {
    let digits = !written.is_empty()
        && written.len() <= MOST_PREFIX_DIGITS
        && written.bytes().all(|byte| byte.is_ascii_digit())
        && (written == "0" || !written.starts_with('0'));
    digits
        .then(|| written.parse::<u8>().ok())
        .flatten()
        .filter(|prefix| *prefix <= most)
}

/// The leading `prefix` bits of an IPv4 address set. A prefix of 0 takes
/// every address: a shift by the whole width is none, and answers as one.
fn mask_v4(prefix: u8) -> u32 {
    u32::MAX
        .checked_shl(u32::from(BITS_V4.saturating_sub(prefix)))
        .unwrap_or(0)
}

/// The leading `prefix` bits of an IPv6 address set, as [`mask_v4`] sets
/// them.
fn mask_v6(prefix: u8) -> u128 {
    u128::MAX
        .checked_shl(u32::from(BITS_V6.saturating_sub(prefix)))
        .unwrap_or(0)
}

impl FromStr for Range {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::read(text)
    }
}

/// The first address, a slash and the prefix: `192.0.2.0/24`.
impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.first, self.prefix)
    }
}

#[cfg(test)]
mod tests;
