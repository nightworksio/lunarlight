//! The streamable HTTP transport: what a request is taken as, what it is
//! answered with, and what a stream keeps to be resumed.
//!
//! One endpoint takes `POST`, `GET` and `DELETE`. A client posts each
//! message, and is answered with JSON or with a stream of events; it may
//! listen for what the server says unasked with `GET`, resume a stream it
//! lost by the id of the last event it saw, and end its session with
//! `DELETE`. Nothing here listens or holds a session: a [`Gate`] judges a
//! request by its method and its headers, and a [`Stream`] is a value the
//! application keeps.
//!
//! From `2026-07-28` on the endpoint takes a `POST` alone, and there is no
//! session and no resuming: each request says its revision in its headers
//! and in its body, and [`Entry::exchange`] tells such a post from one of a
//! session's, so one endpoint serves both.

use lunarlight_http::{Headers, MediaType, Method, Response, media};
use lunarlight_json::rpc::{self, Batched, Failure, Id, Reply, Version};
use lunarlight_json::{Options, Value, parse};
use lunarlight_secret::SecretText;
use lunarlight_sse::{Frame, Reconnect};

use crate::error::{Error, Reason};
use crate::limits::Limits;
use crate::method;
use crate::revision::Revision;
use crate::wire::object_of;

mod id;
mod mirrored;
mod stream;

pub use id::{EventId, MOST_SESSION_ID, SessionId};
pub use mirrored::Mirrored;
pub use stream::{Stream, retry};

/// The header that names a session. A header's name is read in any case.
pub const SESSION_HEADER: &str = "Mcp-Session-Id";

/// The header that names the revision a request speaks, from `2025-06-18`
/// on.
pub const VERSION_HEADER: &str = "MCP-Protocol-Version";

/// The header that names a request's method, from `2026-07-28` on.
pub const METHOD_HEADER: &str = "Mcp-Method";

/// The header that names the tool, the prompt or the URI a request is of,
/// from `2026-07-28` on.
pub const NAME_HEADER: &str = "Mcp-Name";

/// The media type of a stream of events.
pub const EVENT_STREAM: &str = "text/event-stream";

/// What a request names: its session, and the revision it says it speaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    session: Option<SessionId>,
    revision: Option<Revision>,
    mirrored: Mirrored,
}

impl Named {
    /// The session the request names, where it names one.
    #[must_use]
    pub const fn session(&self) -> Option<&SessionId> {
        self.session.as_ref()
    }

    /// The session the request names, for a request that has to name one:
    /// every one but the `initialize` that begins it.
    ///
    /// # Errors
    ///
    /// [`Reason::NoSession`] where it names none.
    pub fn required(&self) -> Result<&SessionId, Error> {
        self.session
            .as_ref()
            .ok_or_else(|| Error::new(Reason::NoSession))
    }

    /// The revision the request says it speaks, where it says.
    #[must_use]
    pub const fn stated(&self) -> Option<Revision> {
        self.revision
    }

    /// The revision the request speaks: the one it says, and otherwise
    /// the one the protocol has a server assume, the last that had no
    /// header for it.
    #[must_use]
    pub fn revision(&self) -> Revision {
        self.revision.unwrap_or(Revision::ASSUMED)
    }
}

/// What a request is taken as.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Entry {
    /// A message posted: its body goes to the session it names, or begins
    /// one where it is an `initialize` and names none.
    ///
    /// Its headers do not say it is an exchange, and its body may:
    /// [`Entry::exchange`] tells.
    Post(Named),
    /// A message posted that says it speaks a revision with no session, or
    /// one this server does not know: an [`Exchange`](crate::Exchange)
    /// answers it by itself.
    Exchange(Mirrored),
    /// A stream to listen on for what the server says unasked, or, with
    /// `resume`, the stream that event is of, from the event after it.
    Listen {
        /// What the request names: its session is there.
        named: Named,
        /// The last event the client saw of the stream it resumes.
        resume: Option<EventId>,
    },
    /// The end of the session the request names.
    End(Named),
}

impl Entry {
    /// What the headers of a post say of the request in `body`, where that is
    /// one an [`Exchange`](crate::Exchange) answers: its headers say so, or
    /// its body states its own revision, which no request of a session does.
    /// Nothing where it is a session's, or no post at all.
    #[must_use]
    pub fn exchange(&self, body: &str, limits: Limits) -> Option<&Mirrored> {
        match self {
            Self::Exchange(mirrored) => Some(mirrored),
            Self::Post(named) => states(body, limits).then_some(&named.mirrored),
            Self::Listen { .. } | Self::End(_) => None,
        }
    }
}

/// Whether `body` is a message that states its own revision, in its
/// `_meta`.
fn states(body: &str, limits: Limits) -> bool {
    let Ok(document) = parse(body, &Options::new().limits(limits.json())) else {
        return false;
    };
    let Value::Object(message) = document.root().value() else {
        return false;
    };
    object_of(message, "params")
        .and_then(|params| object_of(params, "_meta"))
        .is_some_and(|meta| meta.get(method::PROTOCOL_VERSION).is_some())
}

/// What judges a request before its body is read.
///
/// A browser sends an `Origin` with what a page makes it send, so a server
/// on a user's own machine that takes any origin can be driven by any page
/// the user visits. A gate takes a request with no `Origin`, as a client
/// that is no browser sends, and one whose origin it was given.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gate {
    origins: Vec<String>,
    stateless: bool,
}

impl Gate {
    /// A gate that takes no origin, and holds sessions.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            origins: Vec::new(),
            stateless: false,
        }
    }

    /// The same, taking a request of the origin `origin`, written as a
    /// browser sends it: `https://app.example`.
    #[must_use]
    pub fn origin(mut self, origin: &str) -> Self {
        self.origins.push(origin.to_owned());
        self
    }

    /// The same, holding no sessions: a session id is neither given nor
    /// read, and there is nothing to listen on or to end.
    #[must_use]
    pub const fn stateless(mut self) -> Self {
        self.stateless = true;
        self
    }

    /// What the request of `method` with `headers` is taken as.
    ///
    /// # Errors
    ///
    /// The first of these that holds, each with the status it is answered
    /// with: [`Reason::Origin`] for an origin the gate was not given;
    /// [`Reason::Method`] for a method the endpoint does not take;
    /// [`Reason::Accept`] where a `POST` does not accept both JSON and a
    /// stream of events, or a `GET` not a stream;
    /// [`Reason::Version`] for a revision header that names none of a
    /// session's, but on a `POST`, which an exchange answers;
    /// [`Reason::SessionId`] for a session id not written as one;
    /// [`Reason::NoSession`] where a `GET` or a `DELETE` names no session;
    /// and [`Reason::EventId`] for a `Last-Event-ID` that is none of a
    /// stream's.
    pub fn judge(&self, method: Method, headers: &Headers) -> Result<Entry, Error> {
        if let Some(origin) = headers.get("origin").map(SecretText::expose) {
            let origin: &str = &origin;
            if !self.origins.iter().any(|taken| taken == origin) {
                return Err(Error::new(Reason::Origin));
            }
        }
        let taken = match method {
            Method::Post => true,
            Method::Get | Method::Delete => !self.stateless,
            _ => false,
        };
        if !taken {
            return Err(Error::new(Reason::Method));
        }
        let stream = accepts(headers, EVENT_STREAM);
        let accepted = match method {
            Method::Post => stream && accepts(headers, media::JSON),
            Method::Get => stream,
            _ => true,
        };
        if !accepted {
            return Err(Error::new(Reason::Accept));
        }
        let mirrored = Mirrored::of(headers);
        let held = |name| Revision::named(name).filter(|revision| !revision.stateless());
        let revision = match mirrored.version().map(held) {
            Some(None) if method == Method::Post => return Ok(Entry::Exchange(mirrored)),
            Some(None) => return Err(Error::new(Reason::Version)),
            Some(Some(revision)) => Some(revision),
            None => None,
        };
        let session = match headers.get(SESSION_HEADER).map(SecretText::expose) {
            Some(id) if !self.stateless => Some(SessionId::read(&id)?),
            _ => None,
        };
        let named = Named {
            session,
            revision,
            mirrored,
        };
        match method {
            Method::Post => Ok(Entry::Post(named)),
            Method::Get => {
                named.required()?;
                let resume = match headers.get(Reconnect::HEADER).map(SecretText::expose) {
                    Some(last) => Some(EventId::read(&last)?),
                    None => None,
                };
                Ok(Entry::Listen { named, resume })
            }
            _ => {
                named.required()?;
                Ok(Entry::End(named))
            }
        }
    }

    /// The answer to a request refused as `error`: its status, `400` where
    /// the reason has none of its own, the methods the endpoint takes
    /// where the method was refused, and a JSON-RPC error that names no
    /// request and says the reason.
    #[must_use]
    pub fn refused(&self, error: &Error) -> Response {
        let mut headers = typed(media::JSON, None);
        if error.reason() == Reason::Method {
            let allowed = if self.stateless {
                "POST"
            } else {
                "GET, POST, DELETE"
            };
            headers.add("Allow", SecretText::plain(allowed));
        }
        let failure = Failure::new(rpc::INVALID_REQUEST, error.reason().says());
        let body = Reply::error(Version::Two, Id::Null, failure).compact();
        Response::new(error.status().unwrap_or(400), headers, body.into_bytes())
    }
}

/// Whether the `Accept` of `headers` takes the media type `wanted`: by
/// its name, by the wildcard of its kind, or by the wildcard of all, and
/// not at a weight of zero, which is how a client says it does not.
fn accepts(headers: &Headers, wanted: &str) -> bool {
    let kind = wanted.split('/').next().unwrap_or(wanted);
    let takes = |media: &MediaType| {
        let refused = media.parameter("q").is_some_and(|weight| {
            weight.starts_with('0') && weight.trim_matches(['0', '.']).is_empty()
        });
        let named = media.essence() == wanted
            || media.essence() == "*/*"
            || (media.subtype() == "*" && media.kind() == kind);
        named && !refused
    };
    headers.all("accept").any(|value| {
        let value = value.expose();
        value
            .split(',')
            .filter_map(|part| MediaType::parse(part.trim()))
            .any(|media| takes(&media))
    })
}

/// The headers of an answer of the media type `media`, with the session
/// `session` named where one is.
fn typed(media: &str, session: Option<&SessionId>) -> Headers {
    let mut headers = Headers::new();
    headers.add("Content-Type", SecretText::plain(media));
    if let Some(session) = session {
        headers.add(SESSION_HEADER, session.header());
    }
    headers
}

/// Whether `body` begins a session: it is one request, `initialize`, and
/// no batch. Such a request names no session, and its answer names the
/// one it began.
#[must_use]
pub fn begins(body: &str, limits: Limits) -> bool {
    let Ok(document) = parse(body, &Options::new().limits(limits.json())) else {
        return false;
    };
    match rpc::requests(&document) {
        Batched::One(Ok(request)) => {
            request.method() == method::INITIALIZE && request.id().is_some()
        }
        _ => false,
    }
}

/// The answer to a post that needs none: notifications alone, or replies.
#[must_use]
pub fn accepted() -> Response {
    Response::new(202, Headers::new(), Vec::<u8>::new())
}

/// The answer to a post as JSON: `reply`, the one message a session
/// wrote for it, with `session` named where the post began one.
#[must_use]
pub fn answered(reply: &str, session: Option<&SessionId>) -> Response {
    Response::new(200, typed(media::JSON, session), reply.as_bytes().to_vec())
}

/// The answer to a post as JSON that an exchange wrote at once: `reply`,
/// with the status the protocol has for it.
#[must_use]
pub fn replied(status: u16, reply: &str) -> Response {
    Response::new(status, typed(media::JSON, None), reply.as_bytes().to_vec())
}

/// `message` as an event of the stream an exchange is answered with, which
/// has no id, as such a stream is not resumed.
#[must_use]
pub fn event(message: &str) -> String {
    Frame::message(message).write()
}

/// The headers of an answer that is a stream of events, with `session`
/// named where the post began one. No cache keeps a stream, and no proxy
/// that heeds `X-Accel-Buffering` holds its events back.
#[must_use]
pub fn streaming(session: Option<&SessionId>) -> Headers {
    let mut headers = typed(EVENT_STREAM, session);
    headers.add("Cache-Control", SecretText::plain("no-cache"));
    headers.add("X-Accel-Buffering", SecretText::plain("no"));
    headers
}

/// The answer to the end of a session.
#[must_use]
pub fn ended() -> Response {
    Response::new(200, Headers::new(), Vec::<u8>::new())
}

#[cfg(test)]
mod tests;
