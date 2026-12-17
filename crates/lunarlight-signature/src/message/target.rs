//! The parts of a request's target URI that RFC 9421 derives components
//! from, split as RFC 3986 Appendix B splits a URI, by
//! [`reference::split`], and normalised as RFC 9421 asks.
//!
//! No general URL parser reads the path and the query: one that resolves
//! `..` or re-encodes a path would hand the signer and the verifier
//! different bytes for the same request, and RFC 9421 signs the path and
//! the query as they were sent. The host alone is read as the URL Standard
//! reads one, by `lunarlight-url`, once: a target whose authority names no
//! host, such as `https://not a host/`, has no signature base, and the host
//! and the port are signed as that reading writes them, which is where a
//! client sends the request.

use lunarlight_http::reference;
use lunarlight_url::{Host, SPECIAL_SCHEMES, default_port};

/// A target URI, split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target<'t> {
    /// The scheme, in lower case.
    pub(crate) scheme: String,
    /// The host, in lower case, and the port where it is not the scheme's
    /// own.
    pub(crate) authority: String,
    /// The path as it was sent, or `/` where it is empty.
    pub(crate) path: &'t str,
    /// The query as it was sent, without its `?`, where there is one.
    pub(crate) query: Option<&'t str>,
}

impl<'t> Target<'t> {
    /// `uri` split, where it is an absolute URI with an authority that
    /// names a host and no user information. A credential before an `@`
    /// has no place in a request's target, and signing one would put it in
    /// the signature base.
    ///
    /// Appendix B splits any text, so the scheme is held to its grammar
    /// here: a letter, then letters, digits, `+`, `-` and `.`.
    pub(crate) fn read(uri: &'t str) -> Option<Self> {
        let parts = reference::split(uri);
        let scheme = parts.scheme?;
        let mut letters = scheme.bytes();
        let first = letters
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic());
        let others = letters.all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte));
        if !first || !others {
            return None;
        }
        let authority = parts.authority?;
        let (path, query) = (parts.path, parts.query);
        let scheme = scheme.to_ascii_lowercase();
        let authority = normalised(&scheme, authority)?;
        Some(Self {
            scheme,
            authority,
            path: if path.is_empty() { "/" } else { path },
            query,
        })
    }

    /// The target URI as RFC 9421 signs it: without its fragment, and with
    /// its scheme, host and port normalised.
    pub(crate) fn uri(&self) -> String {
        match self.query {
            Some(query) => format!("{}://{}{}?{query}", self.scheme, self.authority, self.path),
            None => format!("{}://{}{}", self.scheme, self.authority, self.path),
        }
    }
}

/// `authority` with its host and its port as the URL Standard reads and
/// writes them, a domain in lower case and a port as a number, and without
/// a port that is the scheme's default or empty; nothing where it holds
/// user information, names no host, or a port that is not one.
///
/// A port written `0443` on `https`, or `443` on `wss`, is the scheme's
/// default to a client, which sends no port for it; a verifier that builds
/// the base from the request it received has none either.
///
/// The host of a scheme the URL Standard calls special is a domain or an
/// address, read as a browser reads it; that of any other scheme is
/// opaque, kept as it is written but in lower case, as RFC 9421 asks of a
/// host. Either way a character no host holds, a space among them, is
/// refused rather than signed.
fn normalised(scheme: &str, authority: &str) -> Option<String> {
    if authority.contains('@') {
        return None;
    }
    let authority = authority.to_ascii_lowercase();
    // A port follows the last colon, unless that colon is within an IPv6
    // literal's brackets.
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, Some(port)),
        _ => (authority.as_str(), None),
    };
    // A port is digits alone, read as the number they write, so `0443` is
    // the port 443, as a client reads it.
    let port = match port.filter(|port| !port.is_empty()) {
        Some(port) if port.bytes().all(|byte| byte.is_ascii_digit()) => {
            Some(port.parse::<u16>().ok()?)
        }
        Some(_) => return None,
        None => None,
    };
    let special = SPECIAL_SCHEMES.iter().any(|(name, _)| *name == scheme);
    let host = if special {
        Host::parse(host)
    } else {
        Host::parse_opaque(host)
    };
    let host = match host {
        Ok(Host::Empty) | Err(_) => return None,
        Ok(host) => host.to_string(),
    };
    Some(match port {
        Some(port) if Some(port) != default_port(scheme) => format!("{host}:{port}"),
        _ => host,
    })
}

#[cfg(test)]
mod tests;
