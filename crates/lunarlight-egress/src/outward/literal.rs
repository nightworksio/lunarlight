//! An address written where a host is expected, in any of its spellings.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The address `host` is, however it is written, or nothing where it is a
/// name.
///
/// IPv6 as the standard text form writes it, in brackets or not, whatever
/// zone follows it. IPv4 as dotted decimal, and as every older form a
/// resolver still reads as an address: one to four parts, each decimal, octal
/// after a leading `0` or hexadecimal after `0x`, the last filling whatever
/// bytes the parts before it leave. Either with the dot that ends a name.
#[must_use]
pub fn literal(host: &str) -> Option<IpAddr> {
    let host = host.strip_suffix('.').unwrap_or(host);
    let bare = host
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(host);
    // A zone says which of this machine's networks a link-local address is
    // on. It changes nothing about what the address is.
    let unzoned = bare.split_once('%').map_or(bare, |(address, _)| address);
    unzoned
        .parse::<Ipv6Addr>()
        .map(IpAddr::V6)
        .ok()
        .or_else(|| older(bare).map(IpAddr::V4))
}

/// An IPv4 address in any of the forms a resolver reads as one.
fn older(host: &str) -> Option<Ipv4Addr> {
    let parts: Vec<u32> = host.split('.').map(number).collect::<Option<_>>()?;
    let (last, leading) = parts.split_last()?;
    if leading.len() > 3 || leading.iter().any(|part| *part > 0xff) {
        return None;
    }
    // What the last part fills: every bit the parts before it leave, so
    // `127.1` is `127.0.0.1` and a single number is the whole address.
    let room = 32_usize.saturating_sub(leading.len().saturating_mul(8));
    let last = u64::from(*last);
    if last >> room != 0 {
        return None;
    }
    let high = leading.iter().fold(0_u64, |high, part| {
        high.saturating_mul(256).saturating_add(u64::from(*part))
    });
    u32::try_from(high.saturating_mul(1 << room).saturating_add(last))
        .ok()
        .map(Ipv4Addr::from)
}

/// One part of an older IPv4 form: decimal, octal after a leading `0`, or
/// hexadecimal after `0x`. A prefix with nothing after it is zero, as a URL
/// parser and some resolvers read it.
fn number(part: &str) -> Option<u32> {
    let hexadecimal = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X"));
    let (digits, radix) = match (hexadecimal, part.strip_prefix('0')) {
        (Some(digits), _) => (digits, 16),
        (None, Some(digits)) => (digits, 8),
        (None, None) => (part, 10),
    };
    if digits.is_empty() {
        return (radix != 10).then_some(0);
    }
    // Asked of every digit, because the parser below takes a sign as well.
    digits
        .chars()
        .all(|digit| digit.is_digit(radix))
        .then(|| u32::from_str_radix(digits, radix).ok())
        .flatten()
}

#[cfg(test)]
mod tests;
