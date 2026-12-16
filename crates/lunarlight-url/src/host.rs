//! A URL's host as the URL Standard reads one (section 3): a domain, an
//! IPv4 or an IPv6 address, an opaque host or the empty host.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use lunarlight_idna::Options;

use crate::error::Error;
use crate::percent::{self, Set};

/// A host, as a URL holds one.
///
/// Where a URL's scheme is special, its host is a domain or an address:
/// its percent-escapes read, mapped and checked as UTS #46 reads a name,
/// and a name that ends in a number read as an IPv4 address in any of the
/// forms a browser takes, `0x7f.1` and `2130706433` among them. Where it is
/// not, its host is opaque: kept as written, a character outside ASCII
/// percent-encoded. A `file` URL's host may be empty, and so may that of a
/// URL whose scheme is not special.
///
/// It is written as a URL writes it: an IPv6 address in brackets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Host<S = String> {
    /// A domain, written in ASCII and in lower case, each label past ASCII
    /// in Punycode after `xn--`.
    Domain(S),
    /// An IPv4 address.
    Ipv4(Ipv4Addr),
    /// An IPv6 address.
    Ipv6(Ipv6Addr),
    /// The host of a URL whose scheme is not special, as written.
    Opaque(S),
    /// The empty host, as `file:///` and `sc://` have.
    Empty,
}

impl Host<String> {
    /// The host of a special URL that `input` writes: a domain or an
    /// address, as the URL Standard's host parser reads one where the
    /// scheme is special.
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// use lunarlight_url::Host;
    ///
    /// assert_eq!(Host::parse("EXAMPLE.com"), Ok(Host::Domain("example.com".to_owned())));
    /// assert_eq!(Host::parse("B%C3%BCcher.example"), Ok(Host::Domain("xn--bcher-kva.example".to_owned())));
    /// assert_eq!(Host::parse("0x7f.1"), Ok(Host::Ipv4(Ipv4Addr::new(127, 0, 0, 1))));
    /// assert_eq!(Host::parse("[::1]").map(|host| host.to_string()).as_deref(), Ok("[::1]"));
    /// assert!(Host::parse("a b").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// When `input` is empty, holds a character no domain holds, is no
    /// name UTS #46 takes, or ends in a number and is no IPv4 address, or
    /// is in brackets and is no IPv6 address.
    pub fn parse(input: &str) -> Result<Self, Error> {
        parse(input, false)
    }

    /// The opaque host of a URL whose scheme is not special that `input`
    /// writes, or the IPv6 address it writes in brackets.
    ///
    /// ```
    /// use lunarlight_url::Host;
    ///
    /// assert_eq!(Host::parse_opaque("EX\u{e9}"), Ok(Host::Opaque("EX%C3%A9".to_owned())));
    /// assert!(Host::parse_opaque("a b").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// When `input` holds a character no host holds, or is in brackets and
    /// is no IPv6 address.
    pub fn parse_opaque(input: &str) -> Result<Self, Error> {
        parse(input, true)
    }

    /// The host, borrowed.
    #[must_use]
    pub fn as_ref(&self) -> Host<&str> {
        match self {
            Self::Domain(domain) => Host::Domain(domain),
            Self::Ipv4(address) => Host::Ipv4(*address),
            Self::Ipv6(address) => Host::Ipv6(*address),
            Self::Opaque(host) => Host::Opaque(host),
            Self::Empty => Host::Empty,
        }
    }
}

impl<S: AsRef<str>> Host<S> {
    /// The host, owned.
    #[must_use]
    pub fn to_owned(&self) -> Host<String> {
        match self {
            Self::Domain(domain) => Host::Domain(domain.as_ref().to_owned()),
            Self::Ipv4(address) => Host::Ipv4(*address),
            Self::Ipv6(address) => Host::Ipv6(*address),
            Self::Opaque(host) => Host::Opaque(host.as_ref().to_owned()),
            Self::Empty => Host::Empty,
        }
    }
}

impl<S: AsRef<str>> fmt::Display for Host<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(text) | Self::Opaque(text) => f.write_str(text.as_ref()),
            Self::Ipv4(address) => write!(f, "{address}"),
            Self::Ipv6(address) => write!(f, "[{}]", Ipv6(*address)),
            Self::Empty => Ok(()),
        }
    }
}

/// The URL Standard's host parser (section 3.5), with `opaque` where the
/// URL's scheme is not special.
pub(crate) fn parse(input: &str, opaque: bool) -> Result<Host, Error> {
    if let Some(inside) = input.strip_prefix('[') {
        let address = inside.strip_suffix(']').ok_or(Error::Ipv6)?;
        return ipv6(address).map(Host::Ipv6).ok_or(Error::Ipv6);
    }
    if opaque {
        return opaque_host(input);
    }
    if input.is_empty() {
        return Err(Error::EmptyHost);
    }
    let decoded = String::from_utf8_lossy(&percent::decode(input)).into_owned();
    let ascii = domain_to_ascii(&decoded)?;
    if ends_in_a_number(&ascii) {
        return ipv4(&ascii).map(Host::Ipv4);
    }
    Ok(Host::Domain(ascii))
}

/// The URL Standard's *domain to ASCII* where it is not strict (section
/// 3.5): a name of ASCII alone in lower case, and any other through UTS
/// #46 as a browser reads it; then refused where it is empty or holds a
/// character no domain holds.
fn domain_to_ascii(domain: &str) -> Result<String, Error> {
    let ascii = if domain.is_ascii() {
        domain.to_ascii_lowercase()
    } else {
        lunarlight_idna::to_ascii(domain, Options::new()).map_err(Error::Domain)?
    };
    if ascii.is_empty() {
        return Err(Error::EmptyHost);
    }
    if ascii.chars().any(forbidden_in_domain) {
        return Err(Error::ForbiddenCodePoint);
    }
    Ok(ascii)
}

/// Whether no host may hold `character` (section 3.5): NUL, a tab, a line
/// feed, a carriage return, the space, `#`, `/`, `:`, `<`, `>`, `?`, `@`,
/// `[`, `\`, `]`, `^` and `|`.
fn forbidden_in_host(character: char) -> bool {
    matches!(
        character,
        '\0' | '\t'
            | '\n'
            | '\r'
            | ' '
            | '#'
            | '/'
            | ':'
            | '<'
            | '>'
            | '?'
            | '@'
            | '['
            | '\\'
            | ']'
            | '^'
            | '|'
    )
}

/// Whether no domain may hold `character`: what no host may, a C0 control,
/// `%` and DELETE.
fn forbidden_in_domain(character: char) -> bool {
    forbidden_in_host(character) || character.is_ascii_control() || character == '%'
}

/// The URL Standard's opaque-host parser (section 3.5).
fn opaque_host(input: &str) -> Result<Host, Error> {
    if input.chars().any(forbidden_in_host) {
        return Err(Error::ForbiddenCodePoint);
    }
    if input.is_empty() {
        return Ok(Host::Empty);
    }
    let mut written = String::with_capacity(input.len());
    for character in input.chars() {
        percent::encode(&mut written, character, Set::Control);
    }
    Ok(Host::Opaque(written))
}

/// The URL Standard's *ends in a number* checker (section 3.5): whether
/// the last label, the root's empty one aside, is all digits or a number
/// IPv4's parser reads. A name that is nothing but the root's label ends
/// in an empty one, which is no number.
fn ends_in_a_number(domain: &str) -> bool {
    let domain = domain.strip_suffix('.').unwrap_or(domain);
    let last = domain.rsplit_once('.').map_or(domain, |(_, last)| last);
    (!last.is_empty() && last.bytes().all(|byte| byte.is_ascii_digit())) || number(last).is_some()
}

/// The URL Standard's IPv4 number parser (section 3.5): decimal, octal
/// after a `0`, or hexadecimal after `0x`, saturating past `u64` where a
/// part so long could never be an address's. A lone `0` is read as the
/// octal number with no digits after its `0`, which is the zero its
/// decimal reading is.
fn number(part: &str) -> Option<u64> {
    if part.is_empty() {
        return None;
    }
    let (digits, radix) =
        if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
            (hex, 16)
        } else if let Some(octal) = part.strip_prefix('0') {
            (octal, 8)
        } else {
            (part, 10)
        };
    let mut value: u64 = 0;
    for character in digits.chars() {
        let digit = character.to_digit(radix)?;
        value = value
            .saturating_mul(u64::from(radix))
            .saturating_add(u64::from(digit));
    }
    Some(value)
}

/// The URL Standard's IPv4 parser (section 3.5): up to four numbers parted
/// by dots, the root's empty one aside, each but the last at most 255 and
/// the last filling the bytes the others leave. Where the root's label is
/// all there is, no part is left, which is no address.
fn ipv4(domain: &str) -> Result<Ipv4Addr, Error> {
    let mut parts: Vec<&str> = domain.split('.').collect();
    if parts.last() == Some(&"") {
        parts.pop();
    }
    if parts.len() > 4 {
        return Err(Error::Ipv4);
    }
    let numbers: Vec<u64> = parts
        .iter()
        .map(|part| number(part))
        .collect::<Option<_>>()
        .ok_or(Error::Ipv4)?;
    let (last, first) = numbers.split_last().ok_or(Error::Ipv4)?;
    if first.iter().any(|number| *number > 255) {
        return Err(Error::Ipv4);
    }
    // The last number fills the bytes the others leave: of the four, the
    // others take one each.
    let left = u32::try_from(4_usize.saturating_sub(first.len())).unwrap_or(0);
    if *last >= 256_u64.saturating_pow(left) {
        return Err(Error::Ipv4);
    }
    let mut address = *last;
    for (at, number) in first.iter().enumerate() {
        let shift = u32::try_from(3_usize.saturating_sub(at))
            .unwrap_or(0)
            .saturating_mul(8);
        address = address.saturating_add(number.checked_shl(shift).unwrap_or(0));
    }
    u32::try_from(address)
        .map(Ipv4Addr::from)
        .map_err(|_| Error::Ipv4)
}

/// The URL Standard's IPv6 parser (section 3.5): eight groups of up to four
/// hex digits, a run of them written as `::` once, and the last two
/// written as an IPv4 address in dotted decimal where it is.
fn ipv6(input: &str) -> Option<Ipv6Addr> {
    let text: Vec<char> = input.chars().collect();
    let mut address = [0_u16; 8];
    let mut piece: usize = 0;
    let mut compress: Option<usize> = None;
    let mut at: usize = 0;
    let get = |at: usize| text.get(at).copied();
    if get(at) == Some(':') {
        if get(at.saturating_add(1)) != Some(':') {
            return None;
        }
        at = at.saturating_add(2);
        piece = piece.saturating_add(1);
        compress = Some(piece);
    }
    while let Some(character) = get(at) {
        if piece == 8 {
            return None;
        }
        if character == ':' {
            if compress.is_some() {
                return None;
            }
            at = at.saturating_add(1);
            piece = piece.saturating_add(1);
            compress = Some(piece);
            continue;
        }
        let mut value: u16 = 0;
        let mut length: usize = 0;
        while length < 4
            && let Some(digit) = get(at).and_then(|digit| digit.to_digit(16))
        {
            value = value
                .checked_mul(16)?
                .checked_add(u16::try_from(digit).ok()?)?;
            at = at.saturating_add(1);
            length = length.saturating_add(1);
        }
        match get(at) {
            // The dotted part is read again from its first digit. Where
            // there is none, or it would fill past the eighth group, the
            // dotted reader refuses it: it starts at a digit and writes
            // two groups.
            Some('.') => {
                at = at.checked_sub(length)?;
                return dotted(&text, at, address, piece, compress).map(Ipv6Addr::from);
            }
            Some(':') => {
                at = at.saturating_add(1);
                get(at)?;
            }
            Some(_) => return None,
            None => {}
        }
        *address.get_mut(piece)? = value;
        piece = piece.saturating_add(1);
    }
    finish(address, piece, compress).map(Ipv6Addr::from)
}

/// The last two groups of an IPv6 address written as an IPv4 address in
/// dotted decimal, from `at`, the groups before it `address` up to
/// `piece`, and the run written as `::` at `compress` placed.
fn dotted(
    text: &[char],
    mut at: usize,
    mut address: [u16; 8],
    mut piece: usize,
    compress: Option<usize>,
) -> Option<[u16; 8]> {
    let mut seen: usize = 0;
    while let Some(character) = text.get(at).copied() {
        // A fifth number is read and refused below, as four are all
        // there may be.
        if seen > 0 {
            if character == '.' {
                at = at.saturating_add(1);
            } else {
                return None;
            }
        }
        let mut part: Option<u16> = None;
        let first = text.get(at).copied()?;
        if !first.is_ascii_digit() {
            return None;
        }
        while let Some(digit) = text.get(at).and_then(|digit| digit.to_digit(10)) {
            let digit = u16::try_from(digit).ok()?;
            part = match part {
                None => Some(digit),
                Some(0) => return None,
                Some(value) => Some(value.checked_mul(10)?.checked_add(digit)?),
            };
            if part > Some(255) {
                return None;
            }
            at = at.saturating_add(1);
        }
        let slot = address.get_mut(piece)?;
        *slot = slot.checked_mul(0x100)?.checked_add(part?)?;
        seen = seen.saturating_add(1);
        if seen == 2 || seen == 4 {
            piece = piece.saturating_add(1);
        }
    }
    if seen != 4 {
        return None;
    }
    finish(address, piece, compress)
}

/// The groups `address` holds up to `piece`, the run written as `::`
/// at `compress` moved to the end, or none where there is no run and fewer
/// than eight groups were written.
fn finish(mut address: [u16; 8], piece: usize, compress: Option<usize>) -> Option<[u16; 8]> {
    match compress {
        Some(compress) => {
            let mut swaps = piece.checked_sub(compress)?;
            let mut piece: usize = 7;
            while piece != 0 && swaps > 0 {
                let other = compress.checked_add(swaps)?.checked_sub(1)?;
                address.swap(piece, other);
                piece = piece.checked_sub(1)?;
                swaps = swaps.checked_sub(1)?;
            }
            Some(address)
        }
        None => (piece == 8).then_some(address),
    }
}

/// An IPv6 address as the URL Standard's serializer writes it (section
/// 3.6): each group in lower-case hex without leading zeros, the first
/// longest run of two or more zero groups written as `::`, and never an
/// IPv4 address in dotted decimal.
pub(crate) struct Ipv6(pub(crate) Ipv6Addr);

impl fmt::Display for Ipv6 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let groups = self.0.segments();
        // The first longest run of two or more zero groups.
        let mut compress: Option<(usize, usize)> = None;
        let mut at = 0;
        while let Some(rest) = groups.get(at..) {
            let run = rest.iter().take_while(|group| **group == 0).count();
            if run >= 2 && compress.is_none_or(|(_, longest)| run > longest) {
                compress = Some((at, run));
            }
            at = at.saturating_add(run.max(1));
        }
        let mut ignoring = false;
        for (at, group) in groups.iter().enumerate() {
            if ignoring && *group == 0 {
                continue;
            }
            ignoring = false;
            if compress.is_some_and(|(start, _)| start == at) {
                f.write_str(if at == 0 { "::" } else { ":" })?;
                ignoring = true;
                continue;
            }
            write!(f, "{group:x}")?;
            if at != 7 {
                f.write_str(":")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
