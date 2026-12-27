//! What `fetch` can be asked, and what it says of a failure.

use lunarlight_egress::held_to_addresses;
use lunarlight_http::base::origin_of;
use lunarlight_http::local::stays_here;
use lunarlight_http::{HttpError, Method, Request, UnansweredKind};

/// Why `request` cannot be sent with `fetch` as it is, or nothing where it can:
/// first what no client sends, as [`Request::unsendable`] says, such as a
/// header that cannot be written as one header, which `fetch` would refuse in
/// words of its own that may quote it; then what this host cannot keep.
pub(crate) fn unsendable(request: &Request) -> Option<HttpError> {
    if let Some(refused) = request.unsendable() {
        return Some(refused);
    }
    let bodied = match request.method {
        _ if request.body.is_empty() => None,
        Method::Get => Some("it is a GET with a body, which this host does not send"),
        Method::Head => Some("it is a HEAD with a body, which this host does not send"),
        Method::Post | Method::Put | Method::Patch | Method::Delete => None,
    };
    held_to_addresses(request.addresses.as_deref())
        .or(bodied)
        .map(|why| HttpError::new(UnansweredKind::Refused, &request.url, why))
}

/// Why a page of `origin` does not send `request`, or nothing where it does:
/// that it leads elsewhere than to the page's own origin, or that the browser
/// says it is `offline`, and so has nothing to send it over. A server on this
/// machine needs no network, and is asked all the same. A page that names no
/// origin has none a request could be held to.
pub(crate) fn unpaged(request: &Request, origin: Option<&str>, offline: bool) -> Option<HttpError> {
    let own = origin.and_then(origin_of);
    let (unanswered, why) = if own.is_none() || origin_of(&request.url.expose()) != own {
        let why = "it leads to another origin than the page's";
        (UnansweredKind::Refused, why)
    } else if offline && !stays_here(&request.url.expose()) {
        (UnansweredKind::Unconnected, "the browser is offline")
    } else {
        return None;
    };
    Some(HttpError::new(unanswered, &request.url, why))
}

/// `message` without `url`, which is as the host spells it: a secret in it may
/// be percent-encoded there, and would not be recognised as the one to take
/// out.
pub(crate) fn without_url(message: &str, url: &str) -> String {
    message.replace(url, "the URL")
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use lunarlight_secret::SecretText;

    use super::*;

    fn request(method: Method, body: &str) -> Request {
        Request::new(method, SecretText::plain("https://api.example/")).body(body)
    }

    /// Why `request` is refused, where it is, as a refusal.
    fn refused(request: &Request) -> Option<String> {
        unsendable(request).map(|refused| {
            assert_eq!(refused.unanswered(), UnansweredKind::Refused);
            refused.reason().to_owned()
        })
    }

    #[test]
    fn what_fetch_cannot_keep_or_cannot_send_is_refused() {
        assert_eq!(refused(&request(Method::Get, "")), None);
        assert_eq!(refused(&request(Method::Post, "{}")), None);
        assert_eq!(
            refused(&request(Method::Get, "{}")).as_deref(),
            Some("it is a GET with a body, which this host does not send")
        );
        assert_eq!(refused(&request(Method::Head, "")), None);
        assert_eq!(
            refused(&request(Method::Head, "{}")).as_deref(),
            Some("it is a HEAD with a body, which this host does not send")
        );
        let held = Request {
            addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
            ..request(Method::Get, "")
        };
        assert_eq!(
            refused(&held).as_deref(),
            Some("it is held to addresses, and this host looks names up itself")
        );
        // What no client sends is refused as every client refuses it, first.
        for unsent in [
            request(Method::Get, "{}").header("X Test", SecretText::plain("a")),
            Request {
                addresses: Some(Vec::new()),
                ..request(Method::Get, "{}")
            },
        ] {
            assert_eq!(unsendable(&unsent), unsent.unsendable(), "{unsent}");
        }
    }

    #[test]
    fn a_page_sends_to_its_own_origin_and_nothing_while_it_is_offline() {
        let asked = request(Method::Post, "{}");
        let refused = |origin, offline| {
            let refused = unpaged(&asked, origin, offline);
            refused.map(|error| (error.unanswered(), error.reason().to_owned()))
        };
        let own = Some("https://api.example");
        assert_eq!(refused(own, false), None);
        assert_eq!(refused(Some("https://API.example:443"), false), None);
        let elsewhere = "it leads to another origin than the page's".to_owned();
        for origin in [
            Some("https://app.example"),
            Some("http://api.example"),
            Some("https://api.example:8443"),
            Some("null"),
            None,
        ] {
            for offline in [false, true] {
                let expected = Some((UnansweredKind::Refused, elsewhere.clone()));
                assert_eq!(refused(origin, offline), expected, "{origin:?}");
            }
        }
        assert_eq!(
            refused(own, true),
            Some((
                UnansweredKind::Unconnected,
                "the browser is offline".to_owned()
            ))
        );
        // A server on the person's own machine is there without a network.
        for here in [
            "http://localhost:4100",
            "http://127.0.0.1",
            "http://[::1]:4100",
        ] {
            let asked = Request::new(Method::Get, SecretText::plain(format!("{here}/api")));
            for offline in [false, true] {
                assert_eq!(unpaged(&asked, Some(here), offline), None, "{here}");
            }
            assert!(
                unpaged(&asked, own, true).is_some(),
                "{here} is another origin"
            );
        }
        // A URL that is none leads nowhere, a page of no origin among them.
        let none = Request::new(Method::Get, SecretText::plain("/api"));
        assert!(unpaged(&none, None, false).is_some());
    }

    #[test]
    fn a_failure_does_not_quote_the_url() {
        assert_eq!(
            without_url(
                "cannot load: https://a.example/k%20x.",
                "https://a.example/k%20x"
            ),
            "cannot load: the URL."
        );
    }
}
