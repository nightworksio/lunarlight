//! What `fetch` can be asked, and what it says of a failure.

use std::time::Duration;

use lunarlight_egress::{counted, held_to_addresses};
use lunarlight_http::{Method, Request};

/// Why `request` cannot be sent with `fetch` as it is, or nothing where it can:
/// first a header that cannot be written as one header, which `fetch` would
/// refuse in words of its own that may quote it.
pub(crate) fn unsendable(request: &Request) -> Option<String> {
    if let Some(refused) = request.headers.unsendable() {
        return Some(refused.to_string());
    }
    let bodied = match request.method {
        _ if request.body.is_empty() => None,
        Method::Get => Some("it is a GET with a body, which this host does not send"),
        Method::Head => Some("it is a HEAD with a body, which this host does not send"),
        Method::Post | Method::Put | Method::Patch | Method::Delete => None,
    };
    held_to_addresses(request.addresses.as_deref())
        .or(bodied)
        .map(str::to_owned)
}

/// `limit` in the milliseconds a JavaScript timer takes. One past the longest
/// timer there is, 24 days, would go off at once, so it is given that.
pub(crate) fn milliseconds(limit: Duration) -> i32 {
    counted(limit.as_millis(), i32::MAX)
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

    #[test]
    fn what_fetch_cannot_keep_or_cannot_send_is_refused() {
        assert_eq!(unsendable(&request(Method::Get, "")), None);
        assert_eq!(unsendable(&request(Method::Post, "{}")), None);
        assert_eq!(
            unsendable(&request(Method::Get, "{}")).as_deref(),
            Some("it is a GET with a body, which this host does not send")
        );
        assert_eq!(unsendable(&request(Method::Head, "")), None);
        assert_eq!(
            unsendable(&request(Method::Head, "{}")).as_deref(),
            Some("it is a HEAD with a body, which this host does not send")
        );
        let broken = request(Method::Get, "{}").header("X Test", SecretText::plain("a"));
        assert_eq!(
            unsendable(&broken).as_deref(),
            Some("a header's name is a token of RFC 9110, at byte 1"),
            "a header that cannot be written is said first"
        );
        let held = Request {
            addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
            ..request(Method::Get, "")
        };
        assert_eq!(
            unsendable(&held).as_deref(),
            Some("it is held to addresses, and this host looks names up itself")
        );
        let both = Request {
            addresses: Some(Vec::new()),
            ..request(Method::Get, "{}")
        };
        assert_eq!(
            unsendable(&both),
            unsendable(&held),
            "the first reason is given"
        );
    }

    #[test]
    fn a_limit_is_whole_milliseconds_and_no_more_than_a_timer_takes() {
        assert_eq!(milliseconds(Duration::from_secs(30)), 30_000);
        assert_eq!(milliseconds(Duration::from_millis(2_147_483_648)), i32::MAX);
        assert_eq!(milliseconds(Duration::MAX), i32::MAX);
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
