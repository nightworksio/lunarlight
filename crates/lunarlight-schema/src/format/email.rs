//! `email` and `idn-email`: a mailbox as SMTP writes one (RFC 5321,
//! section 4.1.2), and as SMTPUTF8 widens it to any script (RFC 6531).

use std::net::IpAddr;

use lunarlight_http::host::MOST_LABEL_BYTES;

use super::idna;

/// The most bytes of a local part and of a domain (RFC 5321, section
/// 4.5.3.1).
const LOCAL: usize = 64;
const DOMAIN: usize = 255;

/// `Mailbox`: a local part, `@` and a domain or an address in brackets.
/// With `international`, a character past ASCII is taken in the local
/// part, and a label of the domain may be a U-label.
pub(crate) fn email(text: &str, international: bool) -> bool {
    let Some((local, domain)) = text.rsplit_once('@') else {
        return false;
    };
    local.len() <= LOCAL
        && domain.len() <= DOMAIN
        && local_part(local, international)
        && (literal(domain) || named(domain, international))
}

/// `Local-part`: a `Dot-string` of atoms parted by dots, or a
/// `Quoted-string`.
fn local_part(local: &str, international: bool) -> bool {
    match local
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(quoted) => quoted_content(quoted, international),
        None => local
            .split('.')
            .all(|atom| !atom.is_empty() && atom.chars().all(|c| atext(c, international))),
    }
}

/// `atext` (RFC 5322, section 3.2.3), and past ASCII with SMTPUTF8.
fn atext(character: char, international: bool) -> bool {
    character.is_ascii_alphanumeric()
        || "!#$%&'*+-/=?^_`{|}~".contains(character)
        || (international && !character.is_ascii())
}

/// What a `Quoted-string` holds: printable ASCII but `"` and `\`, a space,
/// and a `\` before any of them, and past ASCII with SMTPUTF8.
fn quoted_content(quoted: &str, international: bool) -> bool {
    let mut characters = quoted.chars();
    while let Some(character) = characters.next() {
        let taken = match character {
            '\\' => characters.next().is_some_and(|c| (' '..='~').contains(&c)),
            '"' => false,
            ' '..='~' => true,
            _ => international && !character.is_ascii(),
        };
        if !taken {
            return false;
        }
    }
    true
}

/// `address-literal`: an IPv4 address, or `IPv6:` and an IPv6 address,
/// in brackets. An address literal of another tag needs the tag registered
/// with IANA, and none is.
fn literal(domain: &str) -> bool {
    let Some(inner) = domain
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    else {
        return false;
    };
    match inner.get(..5) {
        Some(tag) if tag.eq_ignore_ascii_case("IPv6:") => matches!(
            inner.get(5..).map(lunarlight_ip::read),
            Some(Ok(IpAddr::V6(_)))
        ),
        _ => ipv4_literal(inner),
    }
}

/// `IPv4-address-literal`: four numbers of up to three digits each, from
/// 0 to 255, parted by dots. SMTP's grammar takes a zero before a digit.
fn ipv4_literal(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            (1..=3).contains(&part.len())
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && part.parse::<u16>().is_ok_and(|number| number <= 255)
        })
}

/// `Domain`: labels parted by dots, each a letter or digit, then letters,
/// digits and hyphens, ending with a letter or digit, of at most 63 bytes;
/// with SMTPUTF8, a U-label too, held to the Bidi rule with the rest as
/// `idn-hostname` holds a name.
fn named(domain: &str, international: bool) -> bool {
    let ascii = domain.split('.').all(|label| {
        !label.is_ascii()
            || (label.len() <= MOST_LABEL_BYTES
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && !label.starts_with('-')
                && !label.ends_with('-')
                && !label.is_empty())
    });
    if !ascii {
        return false;
    }
    if domain.is_ascii() {
        return true;
    }
    international && idna::idn_domain(domain)
}
