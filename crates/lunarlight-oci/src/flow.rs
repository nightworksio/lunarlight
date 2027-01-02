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

use lunarlight_encoding::percent;
use lunarlight_http::base::led;
use lunarlight_http::{Request, Response};
use lunarlight_secret::SecretText;
use lunarlight_url::{Position, Url};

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
    led(url, LED)
}

/// `target` read against `base`, where both read as URLs.
pub(crate) fn joined(base: &str, target: &str) -> Option<Url> {
    Url::parse(base).and_then(|base| base.join(target)).ok()
}

/// The text of `url` with `pairs` written after its query, each as a form
/// writes a field, and its fragment after them, as a client adds what it
/// asks to a URL a registry handed out.
pub(crate) fn appended(url: &Url, pairs: &[(&str, &str)]) -> String {
    let mut query = url.query().unwrap_or_default().to_owned();
    for (name, value) in pairs {
        if !query.is_empty() {
            query.push('&');
        }
        query.push_str(&percent::form(name.as_bytes()));
        query.push('=');
        query.push_str(&percent::form(value.as_bytes()));
    }
    let before = url.expose_slice(..Position::AfterPath).unwrap_or_default();
    let after = url.expose_slice(Position::AfterQuery..).unwrap_or_default();
    format!("{before}?{query}{after}")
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
            next.as_ref().map(Url::expose_href),
            Some("https://r.example/v2/a/tags/list?n=2&last=b")
        );
        assert!(joined("not a url", "/x").is_none());
        assert!(joined("https://r.example/", "http://[").is_none());
    }

    #[test]
    fn what_is_asked_is_written_after_the_query_as_a_form_writes_it() {
        let asked = |url: &str, pairs: &[(&str, &str)]| appended(&Url::parse(url).unwrap(), pairs);
        let scope = [("scope", "repository:a/b:pull"), ("service", "r e+g")];
        assert_eq!(
            asked("https://auth.example/token", &scope),
            "https://auth.example/token?scope=repository%3Aa%2Fb%3Apull&service=r+e%2Bg"
        );
        assert_eq!(
            asked("https://auth.example/token?", &scope[..1]),
            "https://auth.example/token?scope=repository%3Aa%2Fb%3Apull"
        );
        assert_eq!(
            asked("https://r.example/up?state=x#f", &[("digest", "sha256:0")]),
            "https://r.example/up?state=x&digest=sha256%3A0#f"
        );
        assert_eq!(asked("https://r.example/up", &[]), "https://r.example/up?");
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
    }
}
