//! One request of a revision with no session, answered by itself.

use std::fmt;

use lunarlight_json::rpc::{self, Batched, Failure, Id, Request, Version};
use lunarlight_json::{New, Object, Options, parse_unique};

use super::told::Report;
use super::{
    Ask, Held, Sought, Wanted, answerable, calls, failed, lists, params, replied, sought, unread,
};
use crate::content::Outcome;
use crate::error::Error;
use crate::http::Mirrored;
use crate::method;
use crate::revision::Revision;
use crate::server::Server;
use crate::wire::object_of;

/// The status of a request refused for a method the server does not have.
const NOT_FOUND: u16 = 404;

/// The status of a request refused for any other reason.
const BAD_REQUEST: u16 = 400;

/// What a post of one request comes to.
#[derive(Clone)]
#[non_exhaustive]
pub enum Opened {
    /// It is a notification, which is answered with nothing, and none that
    /// a server of this revision acts on: `http::accepted`.
    Passed,
    /// It is answered at once.
    Reply {
        /// The status its answer has over HTTP: `200` with a result, `404`
        /// for a method the server does not have, and `400` for any other
        /// refusal.
        status: u16,
        /// The message to write, as compact JSON on one line.
        reply: String,
    },
    /// It asks the application.
    Ask(Exchange),
}

/// How long a reply is, never what it says.
impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Passed => f.write_str("Passed"),
            Self::Reply { status, reply } => f
                .debug_struct("Reply")
                .field("status", status)
                .field("bytes", &reply.len())
                .finish(),
            Self::Ask(exchange) => f.debug_tuple("Ask").field(exchange).finish(),
        }
    }
}

/// One request of `2026-07-28` that asks the application, until it is
/// answered.
///
/// It holds all there is to hold of the request, so nothing is kept between
/// two of them, and a client that goes away takes it with it: what answers
/// it is dropped, as the protocol has a closed connection cancel a request.
///
/// ```
/// use lunarlight_http::Headers;
/// use lunarlight_mcp::http::Mirrored;
/// use lunarlight_mcp::{
///     Content, Exchange, Info, Limits, Opened, Outcome, Server, Tool, ToolResult,
/// };
///
/// let server = Server::new(Info::new("weather", "1.0.0"), Limits::new())
///     .tool(Tool::new("forecast", r#"{"type":"object"}"#))?;
/// let headers = Headers::received([
///     ("MCP-Protocol-Version", "2026-07-28"),
///     ("Mcp-Method", "tools/call"),
///     ("Mcp-Name", "forecast"),
/// ]);
/// let call = concat!(
///     r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"forecast","_meta":{"#,
///     r#""io.modelcontextprotocol/protocolVersion":"2026-07-28","#,
///     r#""io.modelcontextprotocol/clientCapabilities":{}}}}"#,
/// );
/// let Opened::Ask(exchange) = Exchange::open(&server, &Mirrored::of(&headers), call) else {
///     unreachable!()
/// };
/// let given = Outcome::Tool(ToolResult::new(vec![Content::text("Rain.")]));
/// let reply = exchange.answer(&server, &given)?;
/// assert!(reply.contains(r#""resultType":"complete""#));
/// # Ok::<(), lunarlight_mcp::Error>(())
/// ```
#[derive(Clone)]
pub struct Exchange {
    revision: Revision,
    id: Held,
    wanted: Wanted,
    ask: Ask,
    report: Report,
}

/// The revision and the question, as [`Ask`] prints it, and never the id.
impl fmt::Debug for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exchange")
            .field("revision", &self.revision)
            .field("ask", &self.ask)
            .finish_non_exhaustive()
    }
}

impl Exchange {
    /// What `message`, the body of a post whose headers say `mirrored`, comes
    /// to for `server`.
    ///
    /// Nothing a client sends is an error here: what cannot be read, what
    /// states no revision or one this server does not speak, what its
    /// headers do not agree with and what the server does not have are each
    /// answered with the reply the protocol names for it.
    #[must_use]
    pub fn open(server: &Server, mirrored: &Mirrored, message: &str) -> Opened {
        let options = Options::new().limits(server.limits().json());
        let document = match parse_unique(message, &options) {
            Ok(document) => document,
            Err(error) => return refused(Id::Null, unread(&error)),
        };
        let request = match rpc::requests(&document) {
            Batched::One(Ok(request)) => request,
            Batched::One(Err(invalid)) => {
                let id = invalid.id().map_or(Id::Null, answerable);
                return refused(id, Failure::INVALID_REQUEST);
            }
            Batched::Batch(_) => return refused(Id::Null, Failure::INVALID_REQUEST),
        };
        if request.version() != Version::Two {
            let id = request.id().map_or(Id::Null, answerable);
            return refused(id, Failure::INVALID_REQUEST);
        }
        let Some(id) = request.id() else {
            return Opened::Passed;
        };
        let Some(held) = Held::of(answerable(id)) else {
            return refused(Id::Null, Failure::INVALID_REQUEST);
        };
        match alone(server, Some(mirrored), &request) {
            Ok((_, Sought::Result(result))) => Opened::Reply {
                status: 200,
                reply: replied(id, Ok(result)),
            },
            Ok((revision, Sought::Ask { wanted, ask, token })) => Opened::Ask(Self {
                revision,
                id: held,
                wanted,
                ask,
                report: Report::new(token),
            }),
            Err(failure) => refused(id, failure),
        }
    }

    /// What is asked.
    #[must_use]
    pub const fn ask(&self) -> &Ask {
        &self.ask
    }

    /// Whether the client asked to be told how far the request has come, so
    /// a progress reported for it is written.
    #[must_use]
    pub const fn wants_progress(&self) -> bool {
        self.report.is_wanted()
    }

    /// The notification that the request has come as far as `progress`, of
    /// `total` where that is known, with `message` said of it: an event of
    /// the stream the request is answered with, before its answer. None
    /// where the client did not ask to be told.
    ///
    /// # Errors
    ///
    /// [`Reason::Progress`](crate::Reason::Progress) as
    /// [`Session::progress`](crate::Session::progress) has it.
    pub fn progress(
        &mut self,
        progress: f64,
        total: Option<f64>,
        message: Option<&str>,
    ) -> Result<Option<String>, Error> {
        self.report.come(progress, total, message)
    }

    /// The message that answers the request with `outcome`, whose status is
    /// `200` whatever it says.
    ///
    /// # Errors
    ///
    /// As [`Session::answer`](crate::Session::answer), but that no ticket is
    /// asked for.
    pub fn answer(&self, server: &Server, outcome: &Outcome) -> Result<String, Error> {
        let result = calls::resulted(server, self.revision, &self.wanted, outcome)?;
        Ok(replied(self.id.id(), result))
    }
}

/// Whether a request with `params` states its own revision, in its `_meta`:
/// it is answered by itself, whatever was said before it.
pub(crate) fn states(params: Object<'_>) -> bool {
    object_of(params, "_meta").is_some_and(|meta| meta.get(method::PROTOCOL_VERSION).is_some())
}

/// What `request` comes to by itself, and the revision it states. Its
/// headers say `mirrored`, where its transport has headers.
pub(super) fn alone<'d>(
    server: &Server,
    mirrored: Option<&Mirrored>,
    request: &Request<'d>,
) -> Result<(Revision, Sought), Failure<'d>> {
    let revision = stated(mirrored, request)?;
    let found = if request.method() == method::DISCOVER {
        Sought::Result(lists::discovered(server, revision))
    } else {
        sought(server, revision, request)?
    };
    Ok((revision, found))
}

/// The revision `request` states, where this server answers it by itself,
/// the request says what its client can do, and its headers, where it has
/// any, say what it says.
fn stated<'d>(mirrored: Option<&Mirrored>, request: &Request<'d>) -> Result<Revision, Failure<'d>> {
    let params = params(request)?.ok_or(Failure::INVALID_PARAMS)?;
    let meta = object_of(params, "_meta").ok_or(Failure::INVALID_PARAMS)?;
    let version = meta
        .get(method::PROTOCOL_VERSION)
        .and_then(|node| node.as_str())
        .ok_or(Failure::INVALID_PARAMS)?;
    object_of(meta, method::CLIENT_CAPABILITIES).ok_or(Failure::INVALID_PARAMS)?;
    let mismatch = || Failure::new(method::HEADER_MISMATCH, "Header mismatch");
    if mirrored.is_some_and(|said| said.version() != Some(version)) {
        return Err(mismatch());
    }
    let spoken = Revision::named(version).filter(|revision| revision.stateless());
    let revision = spoken.ok_or_else(|| {
        let data = vec![
            ("supported", lists::spoken()),
            ("requested", New::String(version)),
        ];
        Failure::new(method::UNSUPPORTED_VERSION, "Unsupported protocol version")
            .data(New::Object(data))
    })?;
    let name = match request.method() {
        method::TOOLS_CALL | method::PROMPTS_GET => params.get("name"),
        method::RESOURCES_READ => params.get("uri"),
        _ => None,
    };
    let name = name.and_then(|node| node.as_str());
    let method = request.method();
    if mirrored.is_some_and(|said| {
        said.method() != Some(method) || (name.is_some() && said.name() != name)
    }) {
        return Err(mismatch());
    }
    Ok(revision)
}

/// The answer to the request named `id`, refused as `failure` says before
/// the application was asked.
fn refused(id: Id<'_>, failure: Failure<'_>) -> Opened {
    let status = if failure.code() == rpc::METHOD_NOT_FOUND {
        NOT_FOUND
    } else {
        BAD_REQUEST
    };
    Opened::Reply {
        status,
        reply: failed(id, failure),
    }
}

#[cfg(test)]
mod tests;
