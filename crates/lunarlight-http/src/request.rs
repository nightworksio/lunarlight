//! A request, before any client sees it.

use std::fmt;
use std::net::IpAddr;
use std::time::Duration;

use lunarlight_secret::{Carried, Misdirected, SecretText};

use crate::base::agreed;
use crate::credential::Credential;
use crate::error::{HttpError, UnansweredKind};
use crate::headers::Headers;
use crate::idempotency::{HEADER, IdempotencyKey};
use crate::method::Method;
use crate::response::bytes;
use crate::withheld::shown;

/// One request, as a value.
///
/// Its URL and its header values may carry secrets, which its `Debug` and
/// its `Display` redact. Both show the URL as an [`HttpError`] does, by
/// [`SecretText::without_credentials`], so a `?token=` given as plain text
/// is not shown either. A body is bytes, in which nothing can be found to
/// redact, so both show its length alone. [`with_body`](Self::with_body)
/// shows the URL's query and the body, unless it is `sealed`, for a dry run.
///
/// A secret bound to hosts is held to them here. The URL and each header
/// value hold their secrets as secrets, binding and all, and a body sealed
/// from a text keeps the name and the hosts of each bound secret written
/// into it. [`misdirected`](Self::misdirected) says which of them the
/// request would take where it may not go, and no client sends a request
/// it answers for, as [`unsendable`](Self::unsendable) says.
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
    /// The bound secrets the request is held to beside those its URL and
    /// its headers hold, each by its name and its hosts alone. They are
    /// those written into the body, where it was
    /// [sealed from](Self::sealed_from) a text that holds any: the body is
    /// bytes, which carry no binding of their own, so the request keeps it
    /// beside them, and the values are in the body alone. And they are
    /// those of a request this one was redirected from, which whatever
    /// follows the redirect puts here, so a secret holds every request its
    /// own led to.
    pub carries: Vec<Carried>,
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
            carries: Vec::new(),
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
    /// A token bound to hosts makes a request to any other host one that
    /// is [`misdirected`](Self::misdirected), and so is not sent.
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
    ///
    /// The bytes are the caller's and are held to no host: a secret bound
    /// to hosts reaches a body through [`sealed_from`](Self::sealed_from)
    /// alone, which keeps its hosts beside the bytes.
    #[must_use]
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.sealed = false;
        self.carries = Vec::new();
        self
    }

    /// The request with `body`, which carries a secret: it is sent as it is,
    /// and shown by its length alone.
    ///
    /// The bytes are the caller's, written from values it exposed by hand,
    /// so a bound secret among them is held to no host here. A body that
    /// holds one is [sealed from](Self::sealed_from) the text it is
    /// written as.
    #[must_use]
    pub fn sealed_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.sealed = true;
        self.carries = Vec::new();
        self
    }

    /// The request with `body` written out as its body, sealed: sent as it
    /// is, shown by its length alone, and held to the hosts of every bound
    /// secret in `body`, which the request [keeps](Self::carries) by name
    /// and hosts beside the bytes.
    ///
    /// It is how a secret reaches a body: a form's field or a JSON
    /// string's value is written into the text as the secret it is, and
    /// the value is exposed here and nowhere before.
    ///
    /// Its twins take a secret as a body too, which this crate's
    /// [`body`](Self::body) cannot, as it takes bytes: the TypeScript
    /// package's request whose body is a `Secret`, and the PHP extension's
    /// `Request::body()` handed one. Each holds the request to that
    /// secret's hosts as this does to those of a text's secrets.
    ///
    /// ```
    /// use lunarlight_http::{Method, Request};
    /// use lunarlight_secret::{Secret, SecretText};
    ///
    /// let secret: Secret<String> = Secret::named("CLIENT_SECRET", "not-a-real-secret");
    /// let secret = secret.only_to(["login.example"])?;
    /// let form = SecretText::plain("grant_type=client_credentials&client_secret=")
    ///     .and_secret(secret);
    /// let url = |url| SecretText::plain(url);
    /// let request = Request::new(Method::Post, url("https://login.example/token"))
    ///     .sealed_from(&form);
    /// assert_eq!(request.misdirected(), None);
    /// let elsewhere = Request::new(Method::Post, url("https://login.evil.example/token"))
    ///     .sealed_from(&form);
    /// let refused = elsewhere.misdirected().expect("another host");
    /// assert_eq!(refused.secret(), Some("CLIENT_SECRET"));
    /// assert_eq!(refused.host(), Some("login.evil.example"));
    /// assert!(elsewhere.unsendable().is_some());
    /// # Ok::<(), lunarlight_secret::BoundError>(())
    /// ```
    #[must_use]
    pub fn sealed_from(mut self, body: &SecretText) -> Self {
        self.body = body.expose().as_bytes().to_vec();
        self.sealed = true;
        self.carries = body.carried().collect();
        self
    }

    /// The bound secret the request would take where it may not go, and
    /// the host, or nothing where every secret it carries may go to its
    /// URL: what [`misdirected_to`](Self::misdirected_to) answers for the
    /// request's own URL.
    #[must_use]
    pub fn misdirected(&self) -> Option<Misdirected> {
        self.misdirected_to(&self.url)
    }

    /// The first bound secret the request carries that may not be sent to
    /// `url`, and the host, or nothing where each may: the secrets of its
    /// own URL, then of its headers in order, then of its sealed body.
    ///
    /// It is the one place a request is held to what its secrets are bound
    /// to. A client asks it of the request's own URL before it sends, and
    /// whatever follows a redirect asks it of the URL the redirect leads
    /// to before it follows, so the two cannot answer differently.
    ///
    /// The host is the one every reader of `url` finds, as an origin's is
    /// (`base::origin_of`), held to the grammar the hosts a secret is
    /// bound to are written in. A URL that is not `http` or `https`, or
    /// whose host a client could read as another, or is not written as a
    /// name or an address is, takes no bound secret. The port is the
    /// URL's own and is not asked: a secret is bound to hosts.
    #[must_use]
    pub fn misdirected_to(&self, url: &SecretText) -> Option<Misdirected> {
        let written = url.expose();
        let place = agreed(&written).map(|(scheme, host, _)| (host, scheme == "https"));
        let host = place.map(|(host, _)| host);
        let secure = place.is_some_and(|(_, secure)| secure);
        self.url
            .carried()
            .chain(self.headers.iter().flat_map(|(_, value)| value.carried()))
            .chain(self.carries.iter().cloned())
            .find_map(|carried| carried.misdirected(host, secure))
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
    /// [`Headers::unsendable`] names it, or else a secret it carries that
    /// is bound to other hosts than its URL's, as
    /// [`misdirected`](Self::misdirected) names it, or else addresses it is
    /// held to that are none.
    ///
    /// Every client asks this before it sends anything, and answers with
    /// the error it gives, so a request is refused alike by every adapter,
    /// and by every double that stands in for one in a test: a test that
    /// passes where production fails tells its writer nothing. The error is
    /// [`Unsendable`](UnansweredKind::Unsendable), its own kind, so it is
    /// not read as a policy that refused a host, and nothing sends it
    /// again; for a bound secret it is [`Refused`](UnansweredKind::Refused),
    /// as the request may not reach the host its URL names, and it holds
    /// the refusal ([`HttpError::misdirected`]). The reason names neither a
    /// header nor its value, which may be a credential.
    #[must_use]
    pub fn unsendable(&self) -> Option<HttpError> {
        let refused = |why: &dyn fmt::Display| {
            Some(HttpError::new(UnansweredKind::Unsendable, &self.url, why))
        };
        if let Some(fault) = self.headers.unsendable() {
            return refused(&fault);
        }
        if let Some(refusal) = self.misdirected() {
            return Some(HttpError::misdirecting(&self.url, refusal));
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

    /// The request with its URL's query and its body in full, for a dry run,
    /// which shows what would be sent. It is not for a log: whatever the
    /// query or the body holds as plain text is shown, a credential among
    /// it. What is held as a secret is redacted still, and a sealed body
    /// shown by its length.
    #[must_use]
    pub const fn with_body(&self) -> WithBody<'_> {
        WithBody(self)
    }

    /// The request as HTTP writes it, its URL as `url` and its body in full
    /// where `whole` says so and it is not sealed, and by its length
    /// otherwise.
    fn written(&self, f: &mut fmt::Formatter<'_>, url: &str, whole: bool) -> fmt::Result {
        write!(f, "{} {url}", self.method)?;
        self.headers
            .iter()
            .try_for_each(|(name, value)| write!(f, "\n{name}: {}", shown(name, value)))?;
        if self.body.is_empty() {
            Ok(())
        } else if whole && !self.sealed {
            write!(f, "\n\n{}", String::from_utf8_lossy(&self.body))
        } else {
            write!(f, "\n\n{} {}", self.body.len(), bytes(self.body.len()))
        }
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Request");
        shown
            .field("method", &self.method)
            .field("url", &self.url.without_credentials())
            .field("headers", &self.headers)
            .field(
                "body",
                &format_args!("{} {}", self.body.len(), bytes(self.body.len())),
            )
            .field("sealed", &self.sealed)
            .field("most", &self.most)
            .field("repeatable", &self.repeatable)
            .field("addresses", &self.addresses)
            .field("connect", &self.connect);
        // Shown where the body carries a bound secret, by name and hosts.
        if !self.carries.is_empty() {
            shown.field("carries", &self.carries);
        }
        shown.finish()
    }
}

/// The request as HTTP writes it, with its secrets redacted, its URL's
/// query withheld and its body shown by its length.
impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.written(f, &self.url.without_credentials(), false)
    }
}

/// A request shown with its URL's query and its body in full, what it holds
/// as a secret still redacted: for a dry run, and not for a log.
#[derive(Debug, Clone, Copy)]
pub struct WithBody<'r>(&'r Request);

impl fmt::Display for WithBody<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(request) = self;
        request.written(f, &request.url.redacted(), true)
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
