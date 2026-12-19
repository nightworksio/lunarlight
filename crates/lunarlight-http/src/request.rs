//! A request, before any client sees it.

use std::fmt;
use std::net::IpAddr;
use std::time::Duration;

use lunarlight_secret::SecretText;

use crate::credential::Credential;
use crate::error::{HttpError, UnansweredKind};
use crate::headers::Headers;
use crate::idempotency::{HEADER, IdempotencyKey};
use crate::method::Method;
use crate::response::bytes;

/// One request, as a value.
///
/// Its URL and its header values may carry secrets, which its `Debug` and
/// its `Display` redact. A body is bytes, in which nothing can be found to
/// redact, so both show its length alone. [`with_body`](Self::with_body)
/// shows it in full for a dry run, unless it is `sealed`.
///
/// Its fields are public because everything that stands between a component
/// and the network reads or changes one: the egress policy writes
/// `addresses` and `connect`, a recorder reads the body, the client takes
/// all of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// What it does to the resource.
    pub method: Method,
    /// The absolute URL.
    pub url: SecretText,
    /// The headers, in order.
    pub headers: Headers,
    /// The body, empty where there is none.
    pub body: Vec<u8>,
    /// Whether the body carries a secret, so that it is shown by its length
    /// alone even where bodies are shown.
    pub sealed: bool,
    /// The most bytes of the response's body the caller asked to read, or
    /// nothing where it asked for no ceiling of its own. A longer body is
    /// not cut short: the response is answered without it. A request that
    /// asks for none reads what it is let read where it is sent: what an
    /// egress policy allows, where it is sent through one, and
    /// [`MOST`](Self::MOST) where nothing says, as [`reads`](Self::reads)
    /// tells.
    pub most: Option<usize>,
    /// Whether sending it again changes nothing that sending it once did not,
    /// though its method is not `GET` or `HEAD`: a query sent as a `POST`,
    /// as GraphQL sends one. What sends a request again where it failed in a
    /// way that may pass sends only one that [`repeats`](Self::repeats).
    pub repeatable: bool,
    /// The only addresses the request may connect to for the host its URL
    /// names, where they were checked before it was sent. Nothing where the
    /// client asks the resolver itself, and an empty list where there is no
    /// address it may connect to, so it is not sent.
    ///
    /// On the request rather than beside it, so a client that wraps another,
    /// one that retries or one that records, carries it as it carries the
    /// rest. A host held to them is not resolved again, so a name that stands
    /// for somewhere else by the time the call is made leads nowhere new. The
    /// port is the URL's: only the address is held.
    pub addresses: Option<Vec<IpAddr>>,
    /// How long the connection it is sent over may take to open, where
    /// whoever looked its host's name up spent part of the time a policy
    /// gives a connection on that lookup. Nothing where the client's own
    /// time holds.
    ///
    /// A client that opens its own connections holds the opening, and not
    /// the answer, to it: an answer still arriving is never cut off by it.
    pub connect: Option<Duration>,
}

impl Request {
    /// The most bytes of a response's body a request reads where neither
    /// the caller nor a policy it is sent through says otherwise: 32 MiB,
    /// more than any API answers and little enough to hold.
    pub const MOST: usize = 32 << 20;

    /// A request with no headers and no body, asking for no ceiling of its
    /// own on what it reads, held to no address, and not said to be
    /// repeatable.
    #[must_use]
    pub const fn new(method: Method, url: SecretText) -> Self {
        Self {
            method,
            url,
            headers: Headers::new(),
            body: Vec::new(),
            sealed: false,
            most: None,
            repeatable: false,
            addresses: None,
            connect: None,
        }
    }

    /// The request with the header `name` added, where it can be written
    /// as one header, as [`Headers::unwritable`] says: a name that is a
    /// token, and a value that is a field-value. One that cannot is not
    /// held, and the request is not sent: [`unsendable`](Self::unsendable)
    /// says why.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: SecretText) -> Self {
        self.headers.add(name, value);
        self
    }

    /// The request with the header `name` set to `value` alone, in place of
    /// any value it held, and held only as [`header`](Self::header) holds
    /// one: a header of that name that was refused stays refused.
    #[must_use]
    pub fn replacing(mut self, name: &str, value: SecretText) -> Self {
        self.headers.set(name, value);
        self
    }

    /// The request carrying `token` as its bearer token. A token is a
    /// [`Credential`], checked when it was given, so no request carries
    /// one that a client would cut short or send otherwise than another.
    #[must_use]
    pub fn bearer(self, token: &Credential) -> Self {
        self.header("Authorization", token.under("Bearer"))
    }

    /// The request asking for a body of the media type `kind`, by its
    /// `Accept`.
    #[must_use]
    pub fn accepting(self, kind: &str) -> Self {
        self.header("Accept", SecretText::plain(kind))
    }

    /// The request saying who sends it, by its `User-Agent`. Many services
    /// refuse a request that does not, and the rest can only complain to a
    /// sender they can name.
    #[must_use]
    pub fn identified(self, agent: &str) -> Self {
        self.header("User-Agent", SecretText::plain(agent))
    }

    /// The request, asking only for what changed since `etag` and
    /// `last_modified`, each where an earlier response gave it and a header
    /// can carry it back. One that none can, as an `ETag` past ASCII that a
    /// server answered and a caller stored, is left out: the request then
    /// asks for its answer whatever it is, where sending it would make one
    /// that no client sends, every time it is asked.
    #[must_use]
    pub fn conditional(mut self, etag: Option<&str>, last_modified: Option<&str>) -> Self {
        for (name, validator) in conditions(etag, last_modified) {
            if let Some(validator) = validator {
                self = self.header(name, SecretText::plain(validator));
            }
        }
        self
    }

    /// The request with `body`.
    #[must_use]
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.sealed = false;
        self
    }

    /// The request with `body`, which carries a secret: it is sent as it is,
    /// and shown by its length alone.
    #[must_use]
    pub fn sealed_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.sealed = true;
        self
    }

    /// The request reading at most `bytes` of its response's body, for the
    /// caller that knows how long an answer it asks for.
    #[must_use]
    pub fn at_most(mut self, bytes: usize) -> Self {
        self.most = Some(bytes);
        self
    }

    /// The most bytes of its response's body the request reads: the
    /// ceiling it asked for, or [`MOST`](Self::MOST) where it asked for
    /// none. A client reads this many.
    #[must_use]
    pub const fn reads(&self) -> usize {
        match self.most {
            Some(most) => most,
            None => Self::MOST,
        }
    }

    /// How long the connection it is sent over may take to open where the
    /// client's own time is `most`: its [`connect`](Self::connect) where
    /// that is shorter, and `most` otherwise, so whoever wrote the request
    /// never gives it more than the client does.
    #[must_use]
    pub fn connect_within(&self, most: Duration) -> Duration {
        self.connect.map_or(most, |connect| connect.min(most))
    }

    /// The request reading no more than `bytes` of its response's body, nor
    /// more than the ceiling it asked for: for a policy, which may only
    /// narrow what the caller asked for, and which sets what a request that
    /// asked for none reads, more than [`MOST`](Self::MOST) or less.
    #[must_use]
    pub fn within(mut self, bytes: usize) -> Self {
        self.most = Some(self.most.map_or(bytes, |most| most.min(bytes)));
        self
    }

    /// The request, said to change nothing when it is sent again, though its
    /// method is not `GET` or `HEAD`.
    ///
    /// Only the caller can say so. A `PUT` and a `DELETE` are idempotent to
    /// HTTP, and still answer otherwise the second time: a `DELETE` that was
    /// carried out before its answer was lost is answered `404`, and a caller
    /// that reads that as "not there" is told something untrue.
    #[must_use]
    pub const fn repeatable(mut self) -> Self {
        self.repeatable = true;
        self
    }

    /// The request carrying `key` as its `Idempotency-Key`, in place of any
    /// it carried, and said to be [`repeatable`](Self::repeatable): a
    /// service that honours the key carries out a request it receives
    /// twice once, so sending it again where it went unanswered changes
    /// nothing. Whether the service honours it is the caller's to know.
    #[must_use]
    pub fn idempotent(self, key: &IdempotencyKey) -> Self {
        self.replacing(HEADER, SecretText::plain(key.as_str()))
            .repeatable()
    }

    /// Why no client sends the request, or nothing where one may: a header
    /// given that cannot be written as one header, as
    /// [`Headers::unsendable`] names it, or else addresses it is held to
    /// that are none.
    ///
    /// Every client asks this before it sends anything, and answers with
    /// the error it gives, so a request is refused alike by every adapter,
    /// and by every double that stands in for one in a test: a test that
    /// passes where production fails tells its writer nothing. The error is
    /// [`Unsendable`](UnansweredKind::Unsendable), its own kind, so it is
    /// not read as a policy that refused a host, and nothing sends it
    /// again. The reason names neither a header nor its value, which may be
    /// a credential.
    #[must_use]
    pub fn unsendable(&self) -> Option<HttpError> {
        let refused = |why: &dyn fmt::Display| {
            Some(HttpError::new(UnansweredKind::Unsendable, &self.url, why))
        };
        if let Some(fault) = self.headers.unsendable() {
            return refused(&fault);
        }
        match self.addresses.as_deref() {
            Some([]) => refused(&"there is no address it may connect to"),
            _ => None,
        }
    }

    /// Whether the request may be sent again where it failed in a way that
    /// may pass: it is a `GET` or a `HEAD`, which only read, or it was said
    /// to be [`repeatable`](Self::repeatable).
    #[must_use]
    pub const fn repeats(&self) -> bool {
        matches!(self.method, Method::Get | Method::Head) || self.repeatable
    }

    /// The request as its `Display` shows it, with its body in full in place
    /// of its length: for a dry run, which shows what would be sent. A
    /// sealed body is still shown by its length.
    #[must_use]
    pub const fn with_body(&self) -> WithBody<'_> {
        WithBody(self)
    }

    /// What comes before the body.
    fn head(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.method, self.url)?;
        self.headers
            .iter()
            .try_for_each(|(name, value)| write!(f, "\n{name}: {value}"))
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("url", &self.url.redacted())
            .field("headers", &self.headers)
            .field(
                "body",
                &format_args!("{} {}", self.body.len(), bytes(self.body.len())),
            )
            .field("sealed", &self.sealed)
            .field("most", &self.most)
            .field("repeatable", &self.repeatable)
            .field("addresses", &self.addresses)
            .field("connect", &self.connect)
            .finish()
    }
}

/// The request as HTTP writes it, with its secrets redacted and its body
/// shown by its length.
impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.head(f)?;
        if self.body.is_empty() {
            return Ok(());
        }
        write!(f, "\n\n{} {}", self.body.len(), bytes(self.body.len()))
    }
}

/// A request shown with its body in full, its secrets still redacted.
#[derive(Debug, Clone, Copy)]
pub struct WithBody<'r>(&'r Request);

impl fmt::Display for WithBody<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(request) = self;
        if request.sealed || request.body.is_empty() {
            return fmt::Display::fmt(request, f);
        }
        request.head(f)?;
        write!(f, "\n\n{}", String::from_utf8_lossy(&request.body))
    }
}

/// The headers that carry `etag` and `last_modified` back, each with its
/// validator where the header can carry it: the one rule a conditional
/// request and the validators a poll keeps are held to, so a validator
/// kept is one a request sends.
pub(crate) fn conditions<'a>(
    etag: Option<&'a str>,
    last_modified: Option<&'a str>,
) -> [(&'static str, Option<&'a str>); 2] {
    [
        ("If-None-Match", etag),
        ("If-Modified-Since", last_modified),
    ]
    .map(|(name, validator)| {
        let carried = validator.filter(|validator| Headers::unwritable(name, validator).is_none());
        (name, carried)
    })
}

#[cfg(test)]
mod tests;
