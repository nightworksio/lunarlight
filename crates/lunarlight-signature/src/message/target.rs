//! The parts of a request's target URI that RFC 9421 derives components
//! from, read as RFC 3986 splits a URI and normalised as RFC 9421 asks.
//!
//! No general URL parser is used: one that resolves `..` or re-encodes a
//! path would hand the signer and the verifier different bytes for the same
//! request, and RFC 9421 signs the path and the query as they were sent.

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
    /// `uri` split, where it is an absolute URI with an authority and no
    /// user information. A credential before an `@` has no place in a
    /// request's target, and signing one would put it in the signature
    /// base.
    pub(crate) fn read(uri: &'t str) -> Option<Self> {
        let (scheme, rest) = uri.split_once(':')?;
        let mut letters = scheme.bytes();
        let first = letters
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic());
        let others = letters.all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte));
        if !first || !others {
            return None;
        }
        let rest = rest.strip_prefix("//")?;
        let rest = rest.split_once('#').map_or(rest, |(before, _)| before);
        let end = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, rest) = rest.split_at_checked(end)?;
        let (path, query) = match rest.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (rest, None),
        };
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

/// `authority` in lower case, without a port that is the scheme's own or
/// empty; nothing where it holds user information or no host.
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
    if host.is_empty() || !port.is_none_or(|port| port.bytes().all(|byte| byte.is_ascii_digit())) {
        return None;
    }
    let default = match scheme {
        "http" => Some("80"),
        "https" => Some("443"),
        _ => None,
    };
    Some(match port {
        Some(port) if !port.is_empty() && Some(port) != default => format!("{host}:{port}"),
        _ => host.to_owned(),
    })
}

#[cfg(test)]
mod tests;
