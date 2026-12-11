//! What `fetch` can be asked, and what it says of a failure.

use std::time::Duration;

use lunarlight_egress::{counted, held_to_addresses};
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
