//! `uri`, `uri-reference`, `iri`, `iri-reference` and `uri-template`: a
//! reference as RFC 3986 writes one, as RFC 3987 widens it to any script,
//! and a template as RFC 6570 writes one.
//!
//! A reference is split into its five parts as `http` splits any text
//! (RFC 3986, appendix B), and each part is then held to its grammar.

use std::net::IpAddr;

use lunarlight_http::reference::split;

/// Which of the four a reference is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    Uri,
    UriReference,
    Iri,
    IriReference,
}

impl Form {
    /// Whether it takes the characters past ASCII that RFC 3987 takes.
    const fn international(self) -> bool {
        matches!(self, Self::Iri | Self::IriReference)
    }

    /// Whether it needs a scheme: a URI or an IRI, and not a reference.
    const fn absolute(self) -> bool {
        matches!(self, Self::Uri | Self::Iri)
    }
}

/// Whether `text` is a reference of `form`.
pub(crate) fn reference(text: &str, form: Form) -> bool {
    let parts = split(text);
    let international = form.international();
    if let Some(scheme) = parts.scheme {
        let mut letters = scheme.chars();
        let first = letters.next().is_some_and(|c| c.is_ascii_alphabetic());
        if !first || !letters.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
            return false;
        }
    } else if form.absolute() {
        return false;
    }
    if let Some(authority) = parts.authority
        && !authority_of(authority, international)
    {
        return false;
    }
    // A relative reference's first segment holds no `:`, which would make
    // what is before it a scheme.
    if parts.scheme.is_none()
        && parts.authority.is_none()
        && parts
            .path
            .split('/')
            .next()
            .is_some_and(|first| first.contains(':'))
    {
        return false;
    }
    let path = parts
        .path
        .split('/')
        .all(|segment| characters(segment, ":@", international, false));
    path && parts
        .query
        .is_none_or(|query| characters(query, ":@/?", international, international))
        && parts
            .fragment
            .is_none_or(|fragment| characters(fragment, ":@/?", international, false))
}

/// `authority`: a user, `@`, a host and a port, the user and the port
/// each where it is written.
fn authority_of(authority: &str, international: bool) -> bool {
    let (user, rest) = match authority.split_once('@') {
        Some((user, rest)) => (Some(user), rest),
        None => (None, authority),
    };
    if user.is_some_and(|user| !characters(user, ":", international, false)) {
        return false;
    }
    let (host, port) = if let Some(literal) = rest.strip_prefix('[') {
        let Some((inside, after)) = literal.split_once(']') else {
            return false;
        };
        if !ip_literal(inside) {
            return false;
        }
        match after.strip_prefix(':') {
            Some(port) => ("", Some(port)),
            None if after.is_empty() => ("", None),
            None => return false,
        }
    } else {
        match rest.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (rest, None),
        }
    };
    characters(host, "", international, false)
        && port.is_none_or(|port| port.bytes().all(|byte| byte.is_ascii_digit()))
}

/// `IP-literal`: an IPv6 address, or `v`, a version in hexadecimal, `.`
/// and what that version writes.
fn ip_literal(inside: &str) -> bool {
    if let Some(future) = inside.strip_prefix(['v', 'V']) {
        return future.split_once('.').is_some_and(|(version, rest)| {
            !version.is_empty()
                && version.bytes().all(|byte| byte.is_ascii_hexdigit())
                && !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| unreserved(c, false) || sub_delim(c) || c == ':')
        });
    }
    matches!(lunarlight_ip::read(inside), Ok(IpAddr::V6(_)))
}

/// Whether every character of `part` is unreserved, a sub-delimiter, one
/// of `more`, or a `%` and two hexadecimal digits. With `international`,
/// RFC 3987's `ucschar` is unreserved, and with `private` its `iprivate`
/// is taken too, as a query takes it.
fn characters(part: &str, more: &str, international: bool, private: bool) -> bool {
    each(part, |character| {
        unreserved(character, international)
            || sub_delim(character)
            || more.contains(character)
            || (private && is_private(character))
    })
}

/// Whether every character of `text` is `taken`, or a `%` and two
/// hexadecimal digits, which stand for any byte.
fn each(text: &str, taken: impl Fn(char) -> bool) -> bool {
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        let kept = if character == '%' {
            characters.next().is_some_and(|c| c.is_ascii_hexdigit())
                && characters.next().is_some_and(|c| c.is_ascii_hexdigit())
        } else {
            taken(character)
        };
        if !kept {
            return false;
        }
    }
    true
}

/// `unreserved`, and `iunreserved` where `international`.
fn unreserved(character: char, international: bool) -> bool {
    character.is_ascii_alphanumeric()
        || "-._~".contains(character)
        || (international && is_ucschar(character))
}

/// `sub-delims`.
fn sub_delim(character: char) -> bool {
    "!$&'()*+,;=".contains(character)
}

/// RFC 3987's `ucschar`: what is past ASCII and is no control, surrogate,
/// private use or noncharacter.
fn is_ucschar(character: char) -> bool {
    let point = u32::from(character);
    matches!(point, 0xa0..=0xd7ff | 0xf900..=0xfdcf | 0xfdf0..=0xffef)
        || ((0x1_0000..0xe_0000).contains(&point) && point & 0xffff < 0xfffe)
        || (0xe_1000..=0xe_fffd).contains(&point)
}

/// RFC 3987's `iprivate`, which a query takes: the private use areas.
fn is_private(character: char) -> bool {
    let point = u32::from(character);
    matches!(point, 0xe000..=0xf8ff | 0xf_0000..=0xf_fffd | 0x10_0000..=0x10_fffd)
}

/// `uri-template` (RFC 6570, section 2): literals, and expressions in
/// braces, each an operator where it has one and variables parted by
/// commas, each a name and a prefix length or `*`.
pub(crate) fn template(text: &str) -> bool {
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('{') {
            let Some((expression, next)) = after.split_once('}') else {
                return false;
            };
            if !expression_of(expression) {
                return false;
            }
            rest = next;
            continue;
        }
        let literal_end = rest.find('{').unwrap_or(rest.len());
        let (literal, next) = rest.split_at(literal_end);
        if !literals(literal) {
            return false;
        }
        rest = next;
    }
    true
}

/// What a template takes outside an expression: printable ASCII but a
/// space, `"`, `'`, `%`, `<`, `>`, `\`, `^`, `` ` ``, `{`, `|` and `}`; a
/// `%` and two hexadecimal digits; and `ucschar` and `iprivate`.
fn literals(literal: &str) -> bool {
    each(literal, |character| match character {
        '!'..='~' => !"\"'<>\\^`{|}".contains(character),
        _ => is_ucschar(character) || is_private(character),
    })
}

/// An expression: an operator where it has one, then variables.
fn expression_of(expression: &str) -> bool {
    let variables = expression
        .strip_prefix(|c: char| "+#./;?&=,!@|".contains(c))
        .unwrap_or(expression);
    variables.split(',').all(variable)
}

/// A `varspec`: a name, then `*` or `:` and a length from 1 to 9999.
fn variable(spec: &str) -> bool {
    let (name, modifier) = match spec.split_once(':') {
        Some((name, length)) => (name, Some(length)),
        None => match spec.strip_suffix('*') {
            Some(name) => (name, None),
            None => (spec, None),
        },
    };
    let length = modifier.is_none_or(|length| {
        (1..=4).contains(&length.len())
            && !length.starts_with('0')
            && length.bytes().all(|byte| byte.is_ascii_digit())
    });
    length
        && !name.is_empty()
        && name
            .split('.')
            .all(|part| !part.is_empty() && var_characters(part))
}

/// What a name is written with: letters, digits, `_` and percent-escapes.
fn var_characters(part: &str) -> bool {
    each(part, |character| {
        character.is_ascii_alphanumeric() || character == '_'
    })
}
