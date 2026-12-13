//! What the conversations with a registry share: each request asked for
//! through its exchange with the registry, and the URLs a registry leads
//! to, read against where they were found. A URL a registry led to is
//! shown by its origin alone, through `lunarlight_http::base::led`,
//! because a registry signs the URLs it hands out, an upload's among them,
//! and the rest of it is a secret named [`LED`], so that a caller that
//! refuses a secret with no name can send it.
//!
//! Every request a flow asks for goes to the registry or to the token
//! service its challenge names. The client is expected to follow a redirect
//! only to the origins the registry's [`redirects`](crate::Registry::redirects)
//! lists, as `egress` follows them, and to hand any other redirect back as
//! the answer.

use lunarlight_http::base::led;
use lunarlight_http::{Request, Response};
use lunarlight_secret::{Secret, SecretText, Segment};
use url::Url;

use crate::error::Error;
use crate::session::{Answer, Exchange, Session};

/// One request a flow asks for, through its exchange with the registry.
#[derive(Debug, Clone)]
pub(crate) struct Asking {
    exchange: Exchange,
    first: Request,
}

impl Asking {
    /// `request`, to be sent with what `session` holds.
    pub(crate) fn new(session: &Session, request: Request) -> Self {
        let (exchange, first) = Exchange::begin(session, request);
        Self { exchange, first }
    }

    /// The request to send first.
    pub(crate) fn first(&self) -> Request {
        self.first.clone()
    }

    /// The registry's answer, or the request that comes before it.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Answer, Error> {
        self.exchange.answer(session, response)
    }
}

/// What the secret part of a URL a registry led to is named.
pub(crate) const LED: &str = "a URL the registry led to";

/// `url`, a URL a registry led to, as [`led`] holds it, its secret named
/// [`LED`].
pub(crate) fn led_to(url: &str) -> SecretText {
    named(&led(url))
}

/// `text` with each of its secrets named [`LED`], and its plain pieces as
/// they are: a URL a registry led to, as `http` hands one back.
pub(crate) fn named(text: &SecretText) -> SecretText {
    text.segments()
        .iter()
        .fold(SecretText::default(), |named, segment| match segment {
            Segment::Plain(plain) => named.then(plain.clone()),
            Segment::Secret(secret) => {
                named.then_secret(Secret::named(LED, secret.expose().clone()))
            }
        })
}

/// `target` read against `base`, where both read as URLs.
pub(crate) fn joined(base: &str, target: &str) -> Option<Url> {
    Url::parse(base).and_then(|base| base.join(target)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_read_against_where_it_was_found() {
        let next = joined(
            "https://r.example/v2/a/tags/list?n=2",
            "/v2/a/tags/list?n=2&last=b",
        );
        assert_eq!(
            next.map(String::from).as_deref(),
            Some("https://r.example/v2/a/tags/list?n=2&last=b")
        );
        assert!(joined("not a url", "/x").is_none());
        assert!(joined("https://r.example/", "http://[").is_none());
    }

    #[test]
    fn a_url_led_to_is_shown_by_its_origin_and_its_rest_named() {
        let shown = led_to("https://blobs.example/a?sig=s3cr3t");
        assert_eq!(
            shown.redacted(),
            "https://blobs.example[REDACTED:a URL the registry led to]"
        );
        assert_eq!(
            shown.expose().as_str(),
            "https://blobs.example/a?sig=s3cr3t"
        );
        assert!(shown.secrets().all(|secret| secret.name() == Some(LED)));
        let whole = led_to("HTTPS://blobs.example/a");
        assert_eq!(whole.redacted(), "[REDACTED:a URL the registry led to]");
        assert_eq!(whole.expose().as_str(), "HTTPS://blobs.example/a");
        let plain = named(&SecretText::plain("https://r.example/v2/"));
        assert!(!plain.holds_secret());
        assert_eq!(plain.expose().as_str(), "https://r.example/v2/");
    }
}
