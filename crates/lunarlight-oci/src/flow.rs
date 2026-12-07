//! A conversation with a registry as values: each request it needs sent,
//! and what it makes of each answer.

use lunarlight_http::{Http, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use url::Url;

use crate::error::Error;
use crate::session::{Answer, Exchange, Session};

/// What a flow asks for after an answer: another request sent, or nothing
/// more, with what it found.
#[derive(Debug)]
pub enum Step<T> {
    /// Send this request, and hand its answer to the flow.
    Send(Request),
    /// The flow is done, and this is what it found.
    Done(T),
}

/// A conversation with a registry, held as values: it asks for each
/// request to be sent, and reads each answer, and sends nothing itself.
///
/// So it runs on any client and in any runtime, a recorded one included:
/// [`run`] sends each request through an [`Http`], and a caller that sends
/// in its own way calls [`start`](Self::start) and then
/// [`answer`](Self::answer) with each response until it is done.
///
/// Every request a flow asks for goes to the registry or to the token
/// service its challenge names. The client is expected to follow a
/// redirect only to the origins the registry's
/// [`redirects`](crate::Registry::redirects) lists, as `egress` follows
/// them, and to hand any other redirect back as the answer.
pub trait Flow {
    /// What the flow finds.
    type Output;

    /// The first request to send.
    fn start(&mut self) -> Request;

    /// What follows `response`, the answer to the last request the flow
    /// asked for.
    ///
    /// # Errors
    ///
    /// As the flow says: where the registry refuses, answers what the flow
    /// cannot read, or answers content that is not what was asked for.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error>;
}

/// What `flow` finds, each request it asks for sent through `http`.
///
/// # Errors
///
/// As the flow fails, and [`Kind::Unanswered`](crate::Kind::Unanswered)
/// where nothing answered a request.
pub async fn run<F, H>(mut flow: F, http: &H) -> Result<F::Output, Error>
where
    F: Flow,
    H: Http + ?Sized,
{
    let mut request = flow.start();
    loop {
        let response = http.send(request).await.map_err(Error::unanswered)?;
        match flow.answer(response)? {
            Step::Send(next) => request = next,
            Step::Done(found) => return Ok(found),
        }
    }
}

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

/// A URL a registry led to: its origin shown, so an error says where it
/// led, and the rest held as a secret, because a registry signs the URLs it
/// hands out, an upload's among them.
pub(crate) fn led(url: &Url) -> SecretText {
    let origin = url.origin().ascii_serialization();
    match url.as_str().strip_prefix(&origin) {
        Some(rest) => SecretText::plain(origin).then_secret(Secret::new(rest)),
        None => SecretText::secret(Secret::new(url.as_str())),
    }
}

/// `target` read against `base`, where both read as URLs.
pub(crate) fn joined(base: &str, target: &str) -> Option<Url> {
    Url::parse(base).and_then(|base| base.join(target)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_led_to_shows_its_origin_alone() {
        let url = Url::parse("https://blobs.example/a?sig=s3cr3t").unwrap();
        let shown = led(&url);
        assert_eq!(shown.redacted(), "https://blobs.example[REDACTED]");
        assert_eq!(
            shown.expose().as_str(),
            "https://blobs.example/a?sig=s3cr3t"
        );
        let opaque = Url::parse("data:text/plain,x").unwrap();
        assert_eq!(led(&opaque).redacted(), "[REDACTED]");
        assert_eq!(led(&opaque).expose().as_str(), "data:text/plain,x");
    }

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
}
