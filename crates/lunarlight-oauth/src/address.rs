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

use lunarlight_http::{Base, Plain};

use crate::error::Error;

/// What a URL may have after its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tail {
    /// A path and a query, and no fragment: an endpoint, whose query is
    /// kept as parameters are added (RFC 6749, section 3.1).
    Query,
    /// A path alone: an issuer (RFC 8414, section 2).
    Path,
}

/// `url`, where a credential may be sent to it, over `http` where `plain`
/// allows, and it has no more after its host than `tail` allows: the rule
/// of `http`'s [`Base`], read from the text byte by byte.
pub(crate) fn secure(url: &str, tail: Tail, plain: Plain) -> Result<&str, Error> {
    let read = match tail {
        Tail::Query => Base::endpoint(url, plain),
        Tail::Path => Base::new(url, plain),
    };
    read.map(|_| url)
        .map_err(|refused| Error::url(refused.reason()))
}

/// `url`, a URL [`secure`] took, parted after its host: its scheme and
/// authority, and the path or the query that follows them, where a
/// well-known path is written between the two (RFC 8615).
pub(crate) fn parted(url: &str) -> (&str, &str) {
    let host = url.find("://").map_or(0, |at| at.saturating_add(3));
    let ends = url
        .get(host..)
        .and_then(|rest| rest.find(['/', '?']))
        .map_or(url.len(), |at| at.saturating_add(host));
    url.split_at_checked(ends).unwrap_or((url, ""))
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
    use lunarlight_http::base::Fault;

    use super::*;
    use crate::error::Reason;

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
            assert_eq!(secure(url, Tail::Query, Plain::Loopback), Ok(url), "{url}");
            assert_eq!(secure(url, Tail::Query, Plain::Allowed), Ok(url), "{url}");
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
            let refused = secure(url, Tail::Query, Plain::Loopback).unwrap_err();
            assert_eq!(refused.reason(), Reason::Url, "{url}");
            assert!(refused.fault().is_some(), "{url}");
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
            assert_eq!(secure(url, Tail::Query, Plain::Allowed), Ok(url), "{url}");
        }
        for url in [
            "ftp://server.example.com/token",
            "HTTP://server.example.com/token",
            "http://user:pass@server.example.com/token",
            "http://server.example.com/token#top",
            "http://server.example.com:80a/token",
            "http:///token",
        ] {
            let refused = secure(url, Tail::Query, Plain::Allowed).unwrap_err();
            assert_eq!(refused.reason(), Reason::Url, "{url}");
            assert_ne!(refused.fault(), Some(Fault::Plain), "{url}");
        }
        assert_eq!(
            secure(
                "http://server.example.com/?tenant=a",
                Tail::Path,
                Plain::Allowed
            ),
            Err(Error::url(Fault::Query))
        );
    }

    #[test]
    fn a_refused_url_names_its_fault() {
        for (url, fault) in [
            ("http://server.example.com/token", Fault::Plain),
            ("ftp://server.example.com/token", Fault::Scheme),
            ("https://user:pass@server.example.com/token", Fault::Login),
            ("https://server.example.com/token#top", Fault::Fragment),
            ("https://server.example.com/to ken", Fault::Character),
            ("https:///token", Fault::Host),
        ] {
            assert_eq!(
                secure(url, Tail::Query, Plain::Loopback),
                Err(Error::url(fault)),
                "{url}"
            );
        }
    }

    #[test]
    fn an_issuer_has_no_query() {
        let http = Plain::Loopback;
        assert!(secure("https://server.example.com/issuer1", Tail::Path, http).is_ok());
        assert_eq!(
            secure("https://server.example.com/?tenant=a", Tail::Path, http),
            Err(Error::url(Fault::Query))
        );
        assert!(secure("https://server.example.com/?tenant=a", Tail::Query, http).is_ok());
    }

    #[test]
    fn a_url_is_parted_after_its_host() {
        for (url, origin, tail) in [
            ("https://a", "https://a", ""),
            ("https://a/", "https://a", "/"),
            ("https://a:1/b/c?d", "https://a:1", "/b/c?d"),
            ("https://a?b=/c", "https://a", "?b=/c"),
        ] {
            assert_eq!(parted(url), (origin, tail), "{url}");
        }
    }

    #[test]
    fn parameters_join_a_query_the_url_has() {
        assert_eq!(with_query("https://a/x", "b=c"), "https://a/x?b=c");
        assert_eq!(with_query("https://a/x?d=e", "b=c"), "https://a/x?d=e&b=c");
        assert_eq!(with_query("https://a/x?", "b=c"), "https://a/x?b=c");
    }
}
