//! A request and an answer as plain values, for whoever writes a host.
//!
//! A runtime hands a request over in types of its own and takes an answer
//! in others. [`Received`] is the request between the two, made of texts and
//! bytes any runtime has, and [`Sent`] the answer: so a host is the few lines
//! that read the one out of its runtime and write the other into it, and what
//! is easy to get wrong between them is done once, here, for the hosts of the
//! kit and for one of an application's own alike.
//!
//! A host hands the request on with [`App::answer_from`](crate::App::answer_from):
//! its head, and its body as a [`HostBody`], which says how the runtime reads
//! one. Whether the body is read whole or piece by piece, and how one that
//! could not be read is refused, is decided there, once for every host.
//!
//! Nothing here names a runtime. A host that has the `http` crate's types
//! already, as one over `hyper` does, needs only [`HostBody`] and [`Handed`].
//!
//! ```
//! use http::Request;
//! use lunarlight_moth::App;
//! use lunarlight_moth::handover::{Received, Sent, Target, TrustedHeaders};
//!
//! let app = App::new(()).get("/hello", || async { "hello" })?;
//!
//! let url = "https://notes.example/hello".to_owned();
//! let head = Received::of("GET", Target::Url(url))
//!     .text("accept", "text/plain")
//!     .head(&TrustedHeaders::none())?;
//! let method = head.method.clone();
//! let answering = app.answer(Request::from_parts(head, Vec::new()));
//! let std::task::Poll::Ready(response) = lunarlight_port::poll_once(answering) else {
//!     return Err("a handler that answers at once answers when it is first polled".into());
//! };
//!
//! let sent = Sent::answering(&method, response).fetchable();
//! assert_eq!(sent.status, 200);
//! assert_eq!(sent.body.as_deref(), Some(&b"hello"[..]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Whose word on the client is taken
//!
//! A request does not say where it came from, and whatever it does say its
//! client may have written. A runtime that knows says so in one of two ways:
//!
//! - as a value of its own, beside the request: hand it to
//!   [`Received::client_at`], and no client can forge it;
//! - in a header it writes: name that header in [`TrustedHeaders`]. **Name one
//!   only where the runtime writes it over, or takes it out of, whatever the
//!   client sent.** Of any other the client writes the value itself.
//!
//! [`TrustedHeaders::none`], which is the default, takes no header's word. The
//! application then sees no [`Peer`], a rate limit by the client holds nobody,
//! and each of its other guards is as it was. What a wrong name costs is on
//! [`TrustedHeaders::client`] and [`TrustedHeaders::scheme`].

use std::fmt;
use std::future::Future;
use std::net::IpAddr;

use http::header::{AUTHORIZATION, CONTENT_LENGTH, COOKIE, HOST, PROXY_AUTHORIZATION};
use http::request::Parts;
use http::uri::{Authority, PathAndQuery, Scheme};
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, StatusCode, Uri};
use lunarlight_http::{isomorphic, isomorphic_bytes};

use crate::answer::Response;
use crate::cors::once;
use crate::peer::{Encrypted, Peer};
use crate::stream::read::BodySource;
use crate::taken::Taken;
use crate::unread::Unread;
use crate::unserved::Unserved;

/// The headers whose word on a request's client a host takes, because its
/// runtime writes them itself: none until one is named.
///
/// ```
/// use http::HeaderName;
/// use lunarlight_moth::handover::TrustedHeaders;
///
/// // A runtime that writes this header over whatever the client sent.
/// let trusted = TrustedHeaders::none().client(HeaderName::from_static("x-runtime-client"));
/// assert_ne!(trusted, TrustedHeaders::default());
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[must_use]
pub struct TrustedHeaders {
    client: Option<HeaderName>,
    scheme: Option<HeaderName>,
}

impl TrustedHeaders {
    /// No header's word is taken, which is safe on every runtime.
    pub const fn none() -> Self {
        Self {
            client: None,
            scheme: None,
        }
    }

    /// The same, the address of a request's client read from `name`, alone or
    /// with its port, where it is sent once.
    ///
    /// **A name the runtime does not write itself lets a client be anyone.**
    /// It writes another address in each request and no rate limit by the
    /// client ever holds it; it writes a victim's, and the victim is refused in
    /// its place; it is given the answer kept under the `Idempotency-Key` of
    /// another, where keys are kept by the client; and where
    /// [`App::trusting`](crate::App::trusting) names proxies, it writes one of
    /// theirs and is believed on the rest too.
    ///
    /// A header several write to in turn, as proxies add to
    /// `X-Forwarded-For`, is none for here: hand over the address that
    /// connected, with [`Received::client_at`], and name the proxies with
    /// [`App::trusting`](crate::App::trusting), which reads such a list from
    /// the end a client cannot write.
    pub fn client(mut self, name: HeaderName) -> Self {
        self.client = Some(name);
        self
    }

    /// The same, the scheme the client's connection has read from `name`,
    /// `https` or `http` in any case, where it is sent once: for a runtime
    /// behind what ends TLS in front of it, whose own URL says `http` of every
    /// request.
    ///
    /// **A name the runtime does not write itself lets a client say its
    /// connection is encrypted where it is not, or the reverse.** The
    /// application then answers in plain text with a
    /// `Strict-Transport-Security`, or leaves it out over TLS, and whatever
    /// reads the scheme of the request's URI, to write a link or to refuse
    /// plain text, reads what the client chose.
    pub fn scheme(mut self, name: HeaderName) -> Self {
        self.scheme = Some(name);
        self
    }
}

/// Where a request was sent, in one of the two ways runtimes say it.
#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    /// The whole URL, as a `Request` of Fetch has it.
    Url(String),
    /// The parts of one, as `wasi:http` has them, each where the runtime
    /// names it.
    Parts {
        /// The scheme of the connection it arrived on.
        scheme: Option<String>,
        /// The host and the port it was sent to.
        authority: Option<String>,
        /// Its path and its query; one that is missing is `/`.
        path_and_query: Option<String>,
    },
}

/// Which of the two it is: a login or a query may carry a credential.
impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Url(_) => "Url(..)",
            Self::Parts { .. } => "Parts { .. }",
        })
    }
}

/// A header as a runtime handed it over.
#[derive(Clone, PartialEq, Eq)]
struct Field {
    name: String,
    /// Its value, or none where it was a text that holds no bytes.
    value: Option<Vec<u8>>,
    secret: bool,
}

/// The head of a request, as a runtime hands it over: its method, where it was
/// sent, its headers in the order they came, and the address of its client
/// where the runtime says it.
///
/// [`Received::head`] makes the `http` crate's head of it, which the
/// application is handed with the body, as far as [`App::taken`] reads one.
///
/// [`App::taken`]: crate::App::taken
#[derive(Clone, PartialEq, Eq)]
#[must_use]
pub struct Received {
    method: String,
    target: Target,
    fields: Vec<Field>,
    client: Option<Peer>,
}

/// The method and the names of the headers: a value, or the target, may carry
/// a credential.
impl fmt::Debug for Received {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        f.debug_struct("Received")
            .field("method", &self.method)
            .field("fields", &names)
            .finish_non_exhaustive()
    }
}

impl Received {
    /// A request made with `method`, `GET` or one of its own, for `target`,
    /// with no header yet.
    pub fn of(method: impl Into<String>, target: Target) -> Self {
        Self {
            method: method.into(),
            target,
            fields: Vec::new(),
            client: None,
        }
    }

    /// The same, with the header `name` of the bytes `value`, after those it
    /// has.
    pub fn field(self, name: impl Into<String>, value: impl Into<Vec<u8>>) -> Self {
        self.holding(name.into(), Some(value.into()), false)
    }

    /// The same, `value` one that whoever handed it over knows to be a secret:
    /// it is marked sensitive, so that nothing prints it.
    ///
    /// The headers whose every value is a credential, `Authorization`,
    /// `Proxy-Authorization` and `Cookie`, are marked so however they are
    /// given.
    pub fn secret_field(self, name: impl Into<String>, value: impl Into<Vec<u8>>) -> Self {
        self.holding(name.into(), Some(value.into()), true)
    }

    /// The same, with the header `name` of `value`, a text of one character
    /// for each byte.
    ///
    /// That is how JavaScript holds a header's value, which Fetch calls a byte
    /// string. So each character is read back as the byte of its own number,
    /// and a value past ASCII comes to the application as the bytes it arrived
    /// as. Written as UTF-8 instead, it would come as others.
    pub fn text(self, name: impl Into<String>, value: &str) -> Self {
        self.holding(name.into(), isomorphic_bytes(value).ok(), false)
    }

    /// The same, sent from `address`, which the runtime says beside the
    /// request: the connection's, or what its platform tells it. No client can
    /// write it, as it can a header.
    ///
    /// Where [`TrustedHeaders::client`] names a header and the request has it,
    /// the client is the one it names.
    pub fn client_at(mut self, address: IpAddr) -> Self {
        self.client = Some(Peer::new(address));
        self
    }

    /// The same, with one header more.
    fn holding(mut self, name: String, value: Option<Vec<u8>>, secret: bool) -> Self {
        self.fields.push(Field {
            name,
            value,
            secret,
        });
        self
    }

    /// The `http` crate's head of the request, with the [`Peer`] of its client
    /// beside it where the runtime said one, by itself or in a header
    /// `trusted` names.
    ///
    /// Its URI is whole, its scheme and its authority before its path, where
    /// the runtime names both, as RFC 9110 §7.1 puts a target URI together; it
    /// is the path alone where it names either not. A request with no `Host`
    /// gains one of the authority it was sent to, as every request in HTTP/1.1
    /// has one, so that whatever reads `Host` reads where it was sent.
    ///
    /// Where the scheme `trusted` names is `https`, an [`Encrypted`] is beside
    /// it too. The URL's own scheme puts none there: it is what the runtime
    /// was told, and a runtime that ends TLS itself puts one there itself.
    ///
    /// # Errors
    ///
    /// [`HandoverError`], for the request to be answered
    /// [`Unserved::Unread`], `400`, as every host answers one it cannot hand
    /// over. The header of `trusted` that says no address, or is sent twice, is
    /// no error: the client is then the one the runtime said, or nobody.
    pub fn head(self, trusted: &TrustedHeaders) -> Result<Parts, HandoverError> {
        let method =
            Method::from_bytes(self.method.as_bytes()).map_err(|_| HandoverError::Method)?;
        let mut headers = HeaderMap::new();
        for field in self.fields {
            let (name, value) = field.read().ok_or(HandoverError::Field)?;
            headers.append(name, value);
        }
        let scheme = trusted
            .scheme
            .as_ref()
            .and_then(|name| scheme_in(&headers, name));
        let encrypted = scheme == Some(Scheme::HTTPS);
        let (uri, authority) = self.target.read(scheme).ok_or(HandoverError::Target)?;
        if !headers.contains_key(HOST)
            && let Some(authority) = authority
        {
            headers.insert(HOST, host_of(&authority).ok_or(HandoverError::Target)?);
        }
        let named = trusted
            .client
            .as_ref()
            .and_then(|name| Peer::from_header(&headers, name.as_str()));
        let (mut parts, ()) = Request::new(()).into_parts();
        parts.method = method;
        parts.uri = uri;
        parts.headers = headers;
        if let Some(peer) = named.or(self.client) {
            parts.extensions.insert(peer);
        }
        if encrypted {
            parts.extensions.insert(Encrypted);
        }
        Ok(parts)
    }
}

impl Field {
    /// The header as the `http` crate holds one, where it does.
    fn read(self) -> Option<(HeaderName, HeaderValue)> {
        let name = HeaderName::from_bytes(self.name.as_bytes()).ok()?;
        let mut value = HeaderValue::from_bytes(&self.value?).ok()?;
        let credentials = [AUTHORIZATION, PROXY_AUTHORIZATION, COOKIE];
        value.set_sensitive(self.secret || credentials.contains(&name));
        Some((name, value))
    }
}

impl Target {
    /// The URI it is, its scheme `scheme` where that is there and the URI is
    /// whole, and the authority it was sent to where it names one; none where
    /// it is no URI.
    fn read(self, scheme: Option<Scheme>) -> Option<(Uri, Option<Authority>)> {
        let (own, authority, path) = match self {
            Self::Url(url) => {
                let parts = Uri::try_from(url).ok()?.into_parts();
                // A host alone is a URI to the `http` crate, and no URL.
                (parts.scheme, parts.authority, parts.path_and_query?)
            }
            Self::Parts {
                scheme,
                authority,
                path_and_query,
            } => {
                let scheme = scheme.map(|scheme| Scheme::try_from(scheme.as_str()));
                // A runtime may say it knows of none with a text of nothing.
                let authority = authority.filter(|authority| !authority.is_empty());
                let authority = authority.map(Authority::try_from);
                let path = path_of(path_and_query.unwrap_or_default())?;
                (scheme.transpose().ok()?, authority.transpose().ok()?, path)
            }
        };
        let uri = Uri::builder().path_and_query(path);
        let uri = match (own, &authority) {
            (Some(own), Some(authority)) => uri
                .scheme(scheme.unwrap_or(own))
                .authority(authority.clone()),
            _ => uri,
        };
        Some((uri.build().ok()?, authority))
    }
}

/// `text` as a path and a query, one of nothing as `/`. A path is held to
/// begin with its `/`: the one beside it is the `*` of an `OPTIONS` for the
/// whole of a server.
fn path_of(text: String) -> Option<PathAndQuery> {
    if text.is_empty() {
        return Some(PathAndQuery::from_static("/"));
    }
    let from_the_root = text.starts_with(['/', '?']) || text == "*";
    from_the_root.then(|| PathAndQuery::try_from(text).ok())?
}

/// The `Host` a request sent to `authority` has: its host and its port, and
/// never the login before them.
fn host_of(authority: &Authority) -> Option<HeaderValue> {
    let whole = authority.as_str();
    let host = whole.rsplit_once('@').map_or(whole, |(_, host)| host);
    HeaderValue::from_str(host).ok()
}

/// The scheme the header `name` says, where it is sent once and says one of
/// the two.
fn scheme_in(headers: &HeaderMap, name: &HeaderName) -> Option<Scheme> {
    let said = once(headers, name)?.trim();
    [Scheme::HTTPS, Scheme::HTTP]
        .into_iter()
        .find(|scheme| said.eq_ignore_ascii_case(scheme.as_str()))
}

/// Why what a runtime handed over is no request the `http` crate holds.
///
/// It says what was wrong, and never the part that was: that is the sender's,
/// and may carry anything. So a host writes it whole to its log, and answers
/// the request with [`Unserved::Unread`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HandoverError {
    /// Its method is no token.
    Method,
    /// Its URL, or a part of one, is no URI's.
    Target,
    /// A header's name is no token, or its value holds what no header may.
    Field,
}

impl HandoverError {
    /// Its kind, in `snake_case`: `method`, `target` or `field`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Method => "method",
            Self::Target => "target",
            Self::Field => "field",
        }
    }
}

impl fmt::Display for HandoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Method => "the request's method is no token",
            Self::Target => "where the request was sent is no URI",
            Self::Field => "a header of the request cannot be held as one",
        })
    }
}

/// So that a host that answers with an error of its own may write `?`.
impl std::error::Error for HandoverError {}

/// A request's body as its runtime holds it, not read yet: what a host hands
/// [`App::answer_from`](crate::App::answer_from) beside the request's head.
///
/// A host says how its runtime reads a body, and nothing of when: whether the
/// application reads it whole or its handler piece by piece is asked of the
/// application, and the one of the two it asks for is called. So no host
/// decides it, and none decides it otherwise.
pub trait HostBody {
    /// The body, read as its handler asks for each piece.
    type Pieces: BodySource;

    /// The body read into `taken`, as far as the application reads one:
    /// [`Taken::wanted`] says how much more, and nothing once it says none.
    ///
    /// # Errors
    ///
    /// [`Unread::Late`] where it had not arrived by the time the host waits
    /// for one, and [`Unread::Broken`] where it broke off before its end or
    /// was written as no body is. A host whose runtime holds that time itself
    /// says [`Unread::Late`] where the runtime tells it the time is up.
    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send;

    /// The body, unread, for its handler to ask for piece by piece.
    fn pieces(self) -> Self::Pieces;
}

/// What the application answered a request a host handed it with
/// [`App::answer_from`](crate::App::answer_from).
///
/// Nothing of it is printed: a body may carry a token the application hands
/// out.
#[must_use]
#[non_exhaustive]
pub struct Handed {
    /// The answer, which may hold a [`Connection`](crate::Connection) for the
    /// host to carry on.
    pub response: Response,
    /// Why the request's body could not be read, where it could not: the
    /// answer is then the application's refusal of it, and the host says in
    /// a line of its own what became of the body, and lets go of a connection
    /// it could read no more of.
    pub unread: Option<Unread>,
}

/// An answer as a runtime is handed one: its status, its headers in order, and
/// its body.
///
/// A [`Connection`](crate::Connection) the application answered with is taken
/// out of its response before, with
/// [`Connection::taken`](crate::Connection::taken): the pieces of a body still
/// to be written follow these headers, in place of the body here.
#[derive(Clone, PartialEq, Eq)]
pub struct Sent {
    /// Its status code.
    pub status: u16,
    /// Each header's name, in lower case, and its value.
    pub fields: Vec<(String, Vec<u8>)>,
    /// Its body whole; none where its status has none, `1xx`, `204`, `205` and
    /// `304`, whatever the application wrote: a client reads the next answer
    /// where one was sent all the same, and Fetch makes no such `Response`.
    pub body: Option<Vec<u8>>,
}

/// The status, the names of the headers and the body's length: a value or the
/// body may carry a token the application hands out.
impl fmt::Debug for Sent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.fields.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Sent")
            .field("status", &self.status)
            .field("fields", &names)
            .field("body", &self.body.as_ref().map(Vec::len))
            .finish()
    }
}

/// Whether an answer of `status` has a body, as RFC 9110 has it.
const fn has_body(status: u16) -> bool {
    !matches!(status, 100..=199 | 204 | 205 | 304)
}

impl Sent {
    /// `response`, the answer to a request made with `method`, on any runtime.
    ///
    /// The application answers a `HEAD` with the headers of its `GET` and no
    /// body, and a `304` with no body either. A runtime may hold a body to the
    /// length a `Content-Length` announces, and fail one that is shorter. So
    /// where no body is sent, a length is left out, which RFC 9110 §8.6 lets
    /// every server do; every other answer keeps its own.
    ///
    /// A runtime that sends such a length as it is written, and holds no body
    /// to it, is handed [`Sent::keeping_length`].
    #[must_use]
    pub fn answering(method: &Method, response: Response) -> Self {
        let mut sent = Self::keeping_length(response);
        if *method == Method::HEAD || sent.body.is_none() {
            sent.fields
                .retain(|(name, _)| name != CONTENT_LENGTH.as_str());
        }
        sent
    }

    /// `response`, each of its headers as the application wrote it, the length
    /// a `HEAD` is told of its `GET`'s body among them.
    ///
    /// It is for a runtime known to hold the answer to a `HEAD`, and a `304`,
    /// to no length. On one that does, that answer fails.
    #[must_use]
    pub fn keeping_length(response: Response) -> Self {
        let (parts, body) = response.into_parts();
        let status = parts.status.as_u16();
        let fields = parts
            .headers
            .iter()
            .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
            .collect();
        Self {
            status,
            fields,
            body: has_body(status).then_some(body),
        }
    }

    /// The same, as Fetch's `Response` can be made of it.
    ///
    /// Its constructor throws at a status outside 200 to 599. The answer the
    /// application meant cannot be sent there, so it is `500` with nothing
    /// else, and a runtime that threw instead would tell the client no more.
    #[must_use]
    pub fn fetchable(self) -> Self {
        if (200..=599).contains(&self.status) {
            return self;
        }
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR.as_u16(),
            fields: Vec::new(),
            body: None,
        }
    }

    /// Each header, its value a text of one character for each byte, as Fetch
    /// reads a byte string: so a value past ASCII leaves as the bytes the
    /// application wrote.
    pub fn texts(&self) -> impl Iterator<Item = (&str, String)> {
        self.fields
            .iter()
            .map(|(name, value)| (name.as_str(), isomorphic(value)))
    }
}

/// What a host answers where its application could not: a status alone.
impl From<Unserved> for Sent {
    fn from(unserved: Unserved) -> Self {
        Self::keeping_length(unserved.response())
    }
}

#[cfg(test)]
mod tests;
