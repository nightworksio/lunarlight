//! Whether a URL is one a credential may be sent to.
//!
//! OAuth sends a client's secret, a code and a token to the URLs it names,
//! and asks for TLS on every one (RFC 6749, sections 3.1 and 3.2; RFC 8414,
//! section 2). So a URL here is `https`, or `http` to this machine's own
//! loopback address alone, where a native app or a test listens (RFC 8252,
//! section 7.3), and never one with a login in it. The rule is read from
//! the text the caller gave, byte by byte, so every language refuses the
//! same URLs.
//!
//! A caller may allow `http` to any host, for a service that is reached
//! over a network it trusts and serves no TLS, such as one on a private
//! network beside it or one a test starts: what crosses it can then be
//! read by whoever is on the way. Nothing else of the rule is lifted.

use crate::error::{Error, Reason};

/// The hosts `http` may be used for: this machine's own.
const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// Where plain `http` may be sent to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Http {
    /// To this machine's own loopback address alone.
    #[default]
    Loopback,
    /// To any host, as the caller allowed.
    Anywhere,
}

/// What a URL may have after its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tail {
    /// A path and a query, and no fragment: an endpoint, whose query is
    /// kept as parameters are added (RFC 6749, section 3.1).
    Query,
    /// A path alone: an issuer (RFC 8414, section 2).
    Path,
}

/// `url`, where a credential may be sent to it, over `http` where `http`
/// allows, and it has no more after its host than `tail` allows.
pub(crate) fn secure(url: &str, tail: Tail, http: Http) -> Result<&str, Error> {
    let refused = || Error::new(Reason::Url);
    if url.bytes().any(|byte| !byte.is_ascii_graphic()) || url.contains('#') {
        return Err(refused());
    }
    if tail == Tail::Path && url.contains('?') {
        return Err(refused());
    }
    let (plain, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(rest), _) => (false, rest),
        (None, Some(rest)) => (true, rest),
        (None, None) => return Err(refused()),
    };
    let authority = rest
        .split(['/', '?'])
        .next()
        .filter(|authority| !authority.contains('@'))
        .ok_or_else(refused)?;
    let host = host(authority).ok_or_else(refused)?;
    if plain
        && http == Http::Loopback
        && !LOOPBACK
            .iter()
            .any(|loopback| host.eq_ignore_ascii_case(loopback))
    {
        return Err(refused());
    }
    Ok(url)
}

/// The host of `authority`, without its port, where it has one and any
/// port is digits.
fn host(authority: &str) -> Option<&str> {
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')?.checked_add(1)?;
        let (host, after) = authority.split_at_checked(end)?;
        let port = match after {
            "" => None,
            after => Some(after.strip_prefix(':')?),
        };
        (host, port)
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    let digits =
        port.is_none_or(|port| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()));
    (!host.is_empty() && host != "[]" && digits).then_some(host)
}

/// `base` with `pairs` added to its query, which it keeps.
pub(crate) fn with_query(base: &str, pairs: &str) -> String {
    let joint = match base.find('?') {
        Some(at) if at.saturating_add(1) == base.len() => "",
        Some(_) => "&",
        None => "?",
    };
    format!("{base}{joint}{pairs}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_is_sent_to_and_http_only_on_this_machine() {
        for url in [
            "https://server.example.com/token",
            "https://server.example.com",
            "https://server.example.com:8443/as/token.oauth2?tenant=a",
            "https://[2001:db8::1]:443/token",
            "http://localhost:8080/realms/test",
            "http://LOCALHOST/token",
            "http://127.0.0.1/token",
            "http://[::1]:9000/token",
        ] {
            assert_eq!(secure(url, Tail::Query, Http::Loopback), Ok(url), "{url}");
            assert_eq!(secure(url, Tail::Query, Http::Anywhere), Ok(url), "{url}");
        }
        for url in [
            "http://server.example.com/token",
            "http://localhost.example.com/token",
            "http://127.0.0.2/token",
            "ftp://server.example.com/token",
            "HTTPS://server.example.com/token",
            "https://",
            "https:///token",
            "https://user:pass@server.example.com/token",
            "https://server.example.com/token#top",
            "https://server.example.com/to ken",
            "https://server.example.com/tökén",
            "https://server.example.com:/token",
            "https://server.example.com:44a3/token",
            "https://[::1/token",
            "https://[]/token",
            "https://[::1]x/token",
            "server.example.com/token",
        ] {
            assert_eq!(
                secure(url, Tail::Query, Http::Loopback),
                Err(Error::new(Reason::Url)),
                "{url}"
            );
        }
    }

    #[test]
    fn http_elsewhere_is_sent_to_where_the_caller_allows_it_and_nothing_else_is() {
        for url in [
            "http://server.example.com/token",
            "http://localhost.example.com/token",
            "http://127.0.0.2/token",
            "http://keycloak:8080/realms/test?tenant=a",
        ] {
            assert_eq!(secure(url, Tail::Query, Http::Anywhere), Ok(url), "{url}");
        }
        for url in [
            "ftp://server.example.com/token",
            "HTTP://server.example.com/token",
            "http://user:pass@server.example.com/token",
            "http://server.example.com/token#top",
            "http://server.example.com:80a/token",
            "http:///token",
        ] {
            assert_eq!(
                secure(url, Tail::Query, Http::Anywhere),
                Err(Error::new(Reason::Url)),
                "{url}"
            );
        }
        assert_eq!(
            secure(
                "http://server.example.com/?tenant=a",
                Tail::Path,
                Http::Anywhere
            ),
            Err(Error::new(Reason::Url))
        );
        assert_eq!(Http::default(), Http::Loopback);
    }

    #[test]
    fn an_issuer_has_no_query() {
        let http = Http::Loopback;
        assert!(secure("https://server.example.com/issuer1", Tail::Path, http).is_ok());
        assert_eq!(
            secure("https://server.example.com/?tenant=a", Tail::Path, http),
            Err(Error::new(Reason::Url))
        );
        assert!(secure("https://server.example.com/?tenant=a", Tail::Query, http).is_ok());
    }

    #[test]
    fn the_hosts_port_is_read_apart_from_it() {
        assert_eq!(host("example.com:443"), Some("example.com"));
        assert_eq!(host("example.com"), Some("example.com"));
        assert_eq!(host("[::1]:80"), Some("[::1]"));
        assert_eq!(host("[::1]"), Some("[::1]"));
        assert_eq!(host(":80"), None);
        assert_eq!(host("a:b:c"), None);
    }

    #[test]
    fn parameters_join_a_query_the_url_has() {
        assert_eq!(with_query("https://a/x", "b=c"), "https://a/x?b=c");
        assert_eq!(with_query("https://a/x?d=e", "b=c"), "https://a/x?d=e&b=c");
        assert_eq!(with_query("https://a/x?", "b=c"), "https://a/x?b=c");
    }
}
