//! An address, read as it is written and in no other spelling.

use core::net::{IpAddr, Ipv6Addr};

use crate::Error;

/// The most bytes of an address: eight groups of four hexadecimal digits
/// at most, the last two written as an IPv4 address of fifteen, as
/// `0000:0000:0000:0000:0000:ffff:255.255.255.255` is.
pub const MOST_ADDRESS_BYTES: usize = 45;

/// The most bytes of a range: the longest address, a slash and a prefix of
/// three digits.
pub const MOST_RANGE_BYTES: usize = 49;

/// What follows an IPv6 address to name the zone it is in.
const ZONE: char = '%';

/// `text`, where it is an address as it is written.
///
/// IPv4 is four decimal numbers from 0 to 255, parted by dots, with no zero
/// before a digit: `010.0.0.1` is refused rather than read, because one
/// reader takes it as octal and another as decimal (RFC 6943, section
/// 3.1.1). IPv6 is written as RFC 4291 (section 2.2) writes it: up to
/// eight groups of up to four hexadecimal digits in either case, one `::`
/// for one or more groups of zeros, and the last two groups written as an
/// IPv4 address where the writer chose to. Nothing else is read: no fewer
/// IPv4 parts, no hexadecimal or octal IPv4, no space, no brackets, which
/// belong to a URL and not to an address.
///
/// The address is kept in the family it is written in: `::ffff:192.0.2.1`
/// is an IPv6 address, which [`Range::contains`](crate::Range::contains)
/// and [`key`](crate::key) read as the IPv4 host it maps.
///
/// # Errors
///
/// Where the text is empty, longer than [`MOST_ADDRESS_BYTES`] (refused
/// before it is read), an IPv6 address with a zone, or not an address.
pub fn read(text: &str) -> Result<IpAddr, Error> {
    if text.is_empty() {
        return Err(Error::Empty);
    }
    if text.len() > MOST_ADDRESS_BYTES {
        return Err(Error::TooLong);
    }
    if let Some((address, _)) = text.split_once(ZONE) {
        return Err(if address.parse::<Ipv6Addr>().is_ok() {
            Error::Zone
        } else {
            Error::Address
        });
    }
    text.parse().map_err(|_| Error::Address)
}

#[cfg(test)]
mod tests;
