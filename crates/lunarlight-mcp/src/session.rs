//! A session: the messages of one client, read one at a time, and what
//! each is answered with.

use std::fmt;

use lunarlight_json::rpc::{self, Batched, Failure, Id, Invalid, Reply, Request, Version};
use lunarlight_json::{Kind, New, Node, Object, Options, Value, parse_unique};

use crate::content::Outcome;
use crate::error::{Error, Reason};
use crate::limits::Limits;
use crate::method;
use crate::revision::Revision;
use crate::server::Server;
use crate::wire::object_of;

mod calls;
mod exchange;
mod lists;
mod told;

pub use calls::MOST_PLACES;
pub(crate) use exchange::states;
pub use exchange::{Exchange, Opened};
pub use told::List;
use told::Report;

/// How far a session has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Phase {
    /// No `initialize` was answered: only that and `ping` are.
    New,
    /// `initialize` was answered, and the client has not said it is ready.
    Greeted,
    /// The client said it is ready, so it is told of what changes.
    Ready,
}

impl Phase {
    /// The phase's name, in `snake_case`: the word a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Greeted => "greeted",
            Self::Ready => "ready",
        }
    }
}

/// What names a question to the application, which its answer repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticket(u64);

impl Ticket {
    /// The ticket of `number`, as an application that kept one as a number
    /// hands it back.
    #[must_use]
    pub const fn of(number: u64) -> Self {
        Self(number)
    }

    /// The ticket's number, which a session counts up from one.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// What the application is asked.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ask {
    /// To call the tool `name` with `arguments`, a JSON object as the
    /// client wrote it, which meets the tool's input schema.
    Tool {
        /// The tool's name, as the server lists it.
        name: String,
        /// The arguments, a JSON object.
        arguments: String,
    },
    /// To read the resource at `uri`, which is within the limits and may
    /// be one the server lists, one of a template, or none at all.
    Resource {
        /// The URI, as the client wrote it.
        uri: String,
    },
    /// To give the messages of the prompt `name`, with `arguments`: each a
    /// name the prompt takes and its value, in the prompt's own order, and
    /// every one it requires among them.
    Prompt {
        /// The prompt's name, as the server lists it.
        name: String,
        /// Each argument given: its name and its value.
        arguments: Vec<(String, String)>,
    },
}

/// The kind of question and the name the server gave what is asked for,
/// and how long the client's words are, never what they say: arguments
/// may hold a credential.
impl fmt::Debug for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tool { name, arguments } => f
                .debug_struct("Tool")
                .field("name", name)
                .field("arguments_bytes", &arguments.len())
                .finish(),
            Self::Resource { uri } => f
                .debug_struct("Resource")
                .field("uri_bytes", &uri.len())
                .finish(),
            Self::Prompt { name, arguments } => f
                .debug_struct("Prompt")
                .field("name", name)
                .field("arguments", &arguments.len())
                .finish(),
        }
    }
}

/// A question to the application, and the ticket its answer is given by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    ticket: Ticket,
    ask: Ask,
    progress: bool,
}

impl Asked {
    /// The ticket the answer is given by.
    #[must_use]
    pub const fn ticket(&self) -> Ticket {
        self.ticket
    }

    /// What is asked.
    #[must_use]
    pub const fn ask(&self) -> &Ask {
        &self.ask
    }

    /// Whether the client asked to be told how far the request has come,
    /// so a progress reported for it is written.
    #[must_use]
    pub const fn wants_progress(&self) -> bool {
        self.progress
    }
}

/// What a session answers a message with, to be carried out in order.
///
/// A host carries out every one, so it names every one: one it had no arm
/// for would leave a client without its answer.
#[derive(Clone, PartialEq, Eq)]
pub enum Step {
    /// A message to write to the client, as compact JSON on one line.
    Reply(String),
    /// A question to the application, which it answers by the ticket.
    Ask(Asked),
    /// The client wants no answer to the question of this ticket any more:
    /// the application stops, and the session takes no answer to it.
    Cancelled(Ticket),
}

/// How long a reply is, never what it says.
impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reply(reply) => f
                .debug_struct("Reply")
                .field("bytes", &reply.len())
                .finish(),
            Self::Ask(asked) => f.debug_tuple("Ask").field(asked).finish(),
            Self::Cancelled(ticket) => f.debug_tuple("Cancelled").field(ticket).finish(),
        }
    }
}

/// An id a client gave, kept until its request is answered.
#[derive(Clone, PartialEq, Eq)]
enum Held {
    /// A number, as it is written.
    Number(String),
    /// A string.
    Text(String),
}

impl Held {
    /// `id`, kept, where it is a string or a number.
    fn of(id: Id<'_>) -> Option<Self> {
        match id {
            Id::Number(number) => Some(Self::Number(number.written().into_owned())),
            Id::String(text) => Some(Self::Text(text.to_owned())),
            Id::Null => None,
        }
    }

    /// The id, to write or to compare. A number is held only as a reader
    /// read one, which JSON spells as a number, so it is one again.
    fn id(&self) -> Id<'_> {
        match self {
            Self::Number(number) => Id::number(number).unwrap_or(Id::Null),
            Self::Text(text) => Id::String(text),
        }
    }
}

/// What a request the application was asked for is.
#[derive(Clone, PartialEq, Eq)]
enum Wanted {
    /// A call of the tool of this name.
    Tool(String),
    /// A reading of the resource at this URI.
    Resource(String),
    /// The messages of a prompt.
    Prompt,
}

/// A request the application was asked for and has not answered.
#[derive(Clone)]
struct Pending {
    ticket: u64,
    /// The revision its answer is written in.
    revision: Revision,
    id: Held,
    wanted: Wanted,
    /// How far it has come, and whether the client is told.
    report: Report,
    /// The batch its reply is written in, where it came in one.
    batch: Option<u64>,
}

/// The replies of a batch, kept until each of its requests is answered.
#[derive(Clone)]
struct Batch {
    number: u64,
    replies: Vec<String>,
}

/// What a request comes to at once.
enum Done {
    /// A result, as compact JSON.
    Result(String),
    /// A question to the application.
    Ask(Pending, Ask),
}

/// What a request is answered with, or the failure it is refused with.
type Answered<'d> = Result<Done, Failure<'d>>;

/// The messages of one client, read one at a time.
///
/// A session holds how far it has come, the revision it speaks, and the
/// requests the application has not answered. It holds no server: each
/// call is handed the server as it is then, so an application whose lists
/// change hands over a new one.
///
/// [`Session::on_lines`] is one for a transport that has no headers, and
/// also answers a client of `2026-07-28`, which begins none.
#[derive(Clone)]
pub struct Session {
    /// Whether a request that states its own revision is answered by itself.
    alone: bool,
    phase: Phase,
    revision: Revision,
    /// The number of the next ticket or batch.
    next: u64,
    pending: Vec<Pending>,
    batches: Vec<Batch>,
}

/// How far it has come and how many requests it holds, never an id or an
/// argument of one.
impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("phase", &self.phase)
            .field("revision", &self.revision)
            .field("pending", &self.pending.len())
            .finish_non_exhaustive()
    }
}

/// [`Session::new`].
impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// A session no client has begun.
    #[must_use]
    pub const fn new() -> Self {
        Self::resumed(Revision::GREETED, Phase::New)
    }

    /// A session no client has begun, on a transport of lines and no headers:
    /// a program's standard input and output, or a socket.
    ///
    /// It serves clients of every revision, and both kinds at once. An
    /// `initialize` begins a session as in [`new`](Self::new). A request that
    /// states its own revision in its `_meta`, as each of `2026-07-28` does,
    /// is answered by itself, before a session was begun or after, and so is
    /// `server/discover`, by which a client finds out what a server speaks.
    /// Each is held, cancelled and told of as a session's request is.
    ///
    /// Before `initialize`, a request that states no revision is refused as
    /// invalid parameters, and `ping` is answered.
    ///
    /// Behind HTTP a request that states its revision says it in its headers
    /// too, which an [`Exchange`] holds it to. So a session there is a
    /// [`new`](Self::new) one.
    #[must_use]
    pub const fn on_lines() -> Self {
        let mut session = Self::new();
        session.alone = true;
        session
    }

    /// A session taken up where another process left it: in `phase`, and
    /// speaking `revision`. It holds none of the requests the other held.
    ///
    /// A session never speaks a revision that has none, so one of those is
    /// taken as [`Revision::GREETED`].
    #[must_use]
    pub const fn resumed(revision: Revision, phase: Phase) -> Self {
        Self {
            alone: false,
            phase,
            revision: if revision.stateless() {
                Revision::GREETED
            } else {
                revision
            },
            next: 1,
            pending: Vec::new(),
            batches: Vec::new(),
        }
    }

    /// How far it has come.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// The revision it speaks: the one settled on once it was greeted, and
    /// the newest that has sessions before. A request that states its own is
    /// answered in that.
    #[must_use]
    pub const fn revision(&self) -> Revision {
        self.revision
    }

    /// How many requests the application has not answered.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// What `message`, one message a client sent, is answered with: the
    /// steps to carry out, in order, and none for a notification.
    ///
    /// Nothing a client sends is an error here. A message that cannot be
    /// read, that the protocol does not allow, or that asks for what the
    /// server does not have is answered with the reply the protocol names
    /// for it, and the session goes on.
    pub fn receive(&mut self, server: &Server, message: &str) -> Vec<Step> {
        let limits = server.limits();
        let options = Options::new().limits(limits.json());
        let document = match parse_unique(message, &options) {
            Ok(document) => document,
            Err(error) => return vec![Step::Reply(failed(Id::Null, unread(&error)))],
        };
        let root = document.root();
        let mut steps = Vec::new();
        match rpc::requests(&document) {
            Batched::One(read) => {
                let reply = self.one(server, root, read, None, &mut steps);
                steps.extend(reply.map(Step::Reply));
            }
            Batched::Batch(reads) => {
                let taken = self.phase != Phase::New && self.revision.batches();
                if !taken || reads.len() > limits.most_batch() {
                    return vec![Step::Reply(failed(Id::Null, Failure::INVALID_REQUEST))];
                }
                let number = self.number();
                let mut replies = Vec::new();
                for (read, node) in reads.into_iter().zip(root.children()) {
                    replies.extend(self.one(server, node, read, Some(number), &mut steps));
                }
                // The batch is written once each of its requests is
                // answered, which is now where none asked the application.
                self.batches.push(Batch { number, replies });
                steps.extend(self.settled(Some(number), None).map(Step::Reply));
            }
        }
        steps
    }

    /// What one envelope is answered with at once, where it is answered
    /// with a reply; a question it asks is added to `steps`.
    fn one(
        &mut self,
        server: &Server,
        node: Node<'_>,
        read: Result<Request<'_>, Invalid<'_>>,
        batch: Option<u64>,
        steps: &mut Vec<Step>,
    ) -> Option<String> {
        let request = match read {
            Ok(request) => request,
            // A reply to a request this server never sent is passed over,
            // as answering it would start an exchange of errors.
            Err(_) if is_reply(node) => return None,
            Err(invalid) => {
                let id = invalid.id().map_or(Id::Null, answerable);
                return Some(failed(id, Failure::INVALID_REQUEST));
            }
        };
        // The protocol is JSON-RPC 2.0: an envelope of 1.0 is no request
        // of it, and no notification either.
        if request.version() != Version::Two {
            if request.is_notification() {
                return None;
            }
            return request
                .id()
                .map(|id| failed(answerable(id), Failure::INVALID_REQUEST));
        }
        let Some(id) = request.id() else {
            self.notified(&request, steps);
            return None;
        };
        // An id is a string or an integer and never null, and not that of
        // a request still open.
        let Some(held) = Held::of(answerable(id)) else {
            return Some(failed(Id::Null, Failure::INVALID_REQUEST));
        };
        if self.pending.iter().any(|pending| pending.id == held) {
            return Some(failed(id, Failure::INVALID_REQUEST));
        }
        match self.requested(server, &request, held, batch) {
            Ok(Done::Result(result)) => {
                Some(Reply::result(Version::Two, id, New::Raw(&result)).compact())
            }
            Ok(Done::Ask(pending, ask)) => {
                steps.push(Step::Ask(Asked {
                    ticket: Ticket(pending.ticket),
                    ask,
                    progress: pending.report.is_wanted(),
                }));
                self.pending.push(pending);
                None
            }
            Err(failure) => Some(failed(id, failure)),
        }
    }

    /// What the request `request`, named by `id`, comes to.
    fn requested<'d>(
        &mut self,
        server: &Server,
        request: &Request<'d>,
        id: Held,
        batch: Option<u64>,
    ) -> Answered<'d> {
        let name = request.method();
        if name == method::INITIALIZE {
            return self.initialize(server, request);
        }
        let (revision, found) = if self.is_alone(request) {
            // The revisions that state themselves have no batches.
            if batch.is_some() {
                return Err(Failure::INVALID_REQUEST);
            }
            exchange::alone(server, None, request)?
        } else if name == method::PING {
            return Ok(Done::Result("{}".to_owned()));
        } else if self.phase == Phase::New {
            return Err(Failure::INVALID_REQUEST);
        } else {
            (self.revision, sought(server, self.revision, request)?)
        };
        self.come(server.limits(), revision, found, id, batch)
    }

    /// Whether `request` is answered by itself, and not as one of a session:
    /// it states its revision, or is of a method no session has, or no
    /// session was begun that it could be of.
    fn is_alone(&self, request: &Request<'_>) -> bool {
        let name = request.method();
        let unbegun = self.phase == Phase::New && name != method::PING;
        let stated = || params(request).ok().flatten().is_some_and(states);
        self.alone && (unbegun || name == method::DISCOVER || stated())
    }

    /// The answer to `initialize`: the revision settled on, what the
    /// server offers and who it is. It is answered once, and a client that
    /// says neither which revision it speaks nor who it is, is refused.
    fn initialize(&mut self, server: &Server, request: &Request<'_>) -> Answered<'static> {
        if self.phase != Phase::New {
            return Err(Failure::INVALID_REQUEST);
        }
        let params = params(request)?.ok_or(Failure::INVALID_PARAMS)?;
        let said = |object: Object<'_>, key: &str| {
            object.get(key).is_some_and(|node| node.as_str().is_some())
        };
        let asked = params.get("protocolVersion").and_then(|node| node.as_str());
        let client = object_of(params, "clientInfo")
            .filter(|client| said(*client, "name") && said(*client, "version"));
        let capabilities = object_of(params, "capabilities");
        let (Some(asked), Some(_), Some(_)) = (asked, client, capabilities) else {
            return Err(Failure::INVALID_PARAMS);
        };
        self.revision = Revision::negotiate(asked);
        self.phase = Phase::Greeted;
        Ok(Done::Result(lists::greeting(server, self.revision)))
    }

    /// Takes the notification `request`, which is answered with nothing.
    /// One this server does not know is passed over.
    fn notified(&mut self, request: &Request<'_>, steps: &mut Vec<Step>) {
        match request.method() {
            method::INITIALIZED if self.phase == Phase::Greeted => self.phase = Phase::Ready,
            method::CANCELLED => self.cancelled(request, steps),
            _ => {}
        }
    }

    /// Takes a cancellation: the request it names is answered no more, and
    /// the application is told to stop. One that names no request this
    /// session holds is passed over, as the protocol says, since a
    /// cancellation and an answer may cross.
    fn cancelled(&mut self, request: &Request<'_>, steps: &mut Vec<Step>) {
        let named = params(request).ok().flatten().and_then(|params| {
            match params.get("requestId")?.value() {
                Value::String(text) => Some(Held::Text(text.to_owned())),
                Value::Number(number) => Some(Held::Number(number.to_owned())),
                _ => None,
            }
        });
        let found = named.and_then(|id| self.pending.iter().position(|held| held.id == id));
        let Some(index) = found else {
            return;
        };
        let pending = self.pending.remove(index);
        steps.push(Step::Cancelled(Ticket(pending.ticket)));
        steps.extend(self.settled(pending.batch, None).map(Step::Reply));
    }

    /// What the request `id` comes to where `found` is what it asks for in
    /// `revision`: a result, or a question held until the application answers
    /// it, where the session has room for one more.
    fn come(
        &mut self,
        limits: Limits,
        revision: Revision,
        found: Sought,
        id: Held,
        batch: Option<u64>,
    ) -> Answered<'static> {
        let (wanted, ask, token) = match found {
            Sought::Result(result) => return Ok(Done::Result(result)),
            Sought::Ask { wanted, ask, token } => (wanted, ask, token),
        };
        if self.pending.len() >= limits.most_pending() {
            // From `2026-07-28` on the protocol has no server use a code of
            // its own where `BUSY` is.
            let code = if revision.stateless() {
                rpc::INTERNAL_ERROR
            } else {
                method::BUSY
            };
            return Err(Failure::new(code, "Too many requests in flight"));
        }
        let pending = Pending {
            ticket: self.number(),
            revision,
            id,
            wanted,
            report: Report::new(token),
            batch,
        };
        Ok(Done::Ask(pending, ask))
    }

    /// The next number, for a ticket or a batch.
    fn number(&mut self) -> u64 {
        let number = self.next;
        self.next = self.next.saturating_add(1);
        number
    }

    /// What is to be written once a request of `batch` is done with, with
    /// `reply` where it was answered: the reply itself outside a batch,
    /// and within one the whole batch once none of its requests is open,
    /// or nothing where none of them was answered with a reply.
    fn settled(&mut self, batch: Option<u64>, reply: Option<String>) -> Option<String> {
        let Some(number) = batch else {
            return reply;
        };
        let index = self.batches.iter().position(|held| held.number == number)?;
        let held = self.batches.get_mut(index)?;
        held.replies.extend(reply);
        if self.pending.iter().any(|open| open.batch == Some(number)) {
            return None;
        }
        rpc::batch(self.batches.remove(index).replies)
    }

    /// Answers the question of `ticket` with `outcome`, and gives the
    /// message to write to the client: none where the request came in a
    /// batch that has others open, which is written with the last of them.
    ///
    /// # Errors
    ///
    /// [`Reason::Unasked`] where the ticket names no open question;
    /// [`Reason::Mismatched`] where the outcome is of another kind than
    /// the question; [`Reason::Unsupported`] where it holds what the
    /// request's revision has no form for; [`Reason::Structured`] where
    /// what a tool gave is no JSON object within the limits; and
    /// [`Reason::OffSchema`] where it does not meet the tool's output
    /// schema. The question stays open after each, to be answered again.
    pub fn answer(
        &mut self,
        server: &Server,
        ticket: Ticket,
        outcome: &Outcome,
    ) -> Result<Option<String>, Error> {
        let unasked = || Error::new(Reason::Unasked);
        let found = self.pending.iter().position(|held| held.ticket == ticket.0);
        let index = found.ok_or_else(unasked)?;
        let pending = self.pending.get(index).ok_or_else(unasked)?;
        let id = pending.id.id();
        let result = calls::resulted(server, pending.revision, &pending.wanted, outcome)?;
        let reply = replied(id, result);
        let batch = self.pending.remove(index).batch;
        Ok(self.settled(batch, Some(reply)))
    }
}

/// What a request for what a server offers comes to.
enum Sought {
    /// A result, as compact JSON.
    Result(String),
    /// A question to the application.
    Ask {
        /// What the request is of.
        wanted: Wanted,
        /// What the application is asked.
        ask: Ask,
        /// The token the client wants its progress reported by.
        token: Option<Held>,
    },
}

/// What `request` comes to in `revision`, where it asks for something
/// `server` offers: a page of a list, or a call the application answers.
fn sought(
    server: &Server,
    revision: Revision,
    request: &Request<'_>,
) -> Result<Sought, Failure<'static>> {
    let params = || params(request);
    match request.method() {
        method::TOOLS_LIST if lists::offers_tools(server) => {
            lists::tools(server, revision, params()?).map(Sought::Result)
        }
        method::TOOLS_CALL if lists::offers_tools(server) => {
            Ok(match calls::tool(server, revision, params()?)? {
                calls::Called::Off(result) => Sought::Result(result),
                calls::Called::Asked(name, arguments, token) => Sought::Ask {
                    wanted: Wanted::Tool(name.clone()),
                    ask: Ask::Tool { name, arguments },
                    token,
                },
            })
        }
        method::RESOURCES_LIST if lists::offers_resources(server) => {
            lists::resources(server, revision, params()?).map(Sought::Result)
        }
        method::TEMPLATES_LIST if lists::offers_resources(server) => {
            lists::templates(server, revision, params()?).map(Sought::Result)
        }
        method::RESOURCES_READ if lists::offers_resources(server) => {
            let (uri, token) = calls::resource(server.limits(), params()?)?;
            Ok(Sought::Ask {
                wanted: Wanted::Resource(uri.clone()),
                ask: Ask::Resource { uri },
                token,
            })
        }
        method::PROMPTS_LIST if lists::offers_prompts(server) => {
            lists::prompts(server, revision, params()?).map(Sought::Result)
        }
        method::PROMPTS_GET if lists::offers_prompts(server) => {
            let (ask, token) = calls::prompt(server, params()?)?;
            Ok(Sought::Ask {
                wanted: Wanted::Prompt,
                ask,
                token,
            })
        }
        _ => Err(Failure::METHOD_NOT_FOUND),
    }
}

/// The failure a message is refused with that is not read as `error` says.
/// JSON that is too long, too deep or names a member twice is JSON, and is
/// refused as no request; anything else is no JSON at all.
fn unread(error: &lunarlight_json::Error) -> Failure<'static> {
    match error.reason() {
        Kind::TooLarge { .. } | Kind::TooDeep { .. } | Kind::Repeated => Failure::INVALID_REQUEST,
        _ => Failure::PARSE_ERROR,
    }
}

/// The reply to the request named `id`, whose answer is `result`.
fn replied(id: Id<'_>, result: Result<String, Failure<'_>>) -> String {
    match result {
        Ok(result) => Reply::result(Version::Two, id, New::Raw(&result)).compact(),
        Err(failure) => failed(id, failure),
    }
}

/// The reply that the request named `id` failed as `failure` says.
fn failed(id: Id<'_>, failure: Failure<'_>) -> String {
    Reply::error(Version::Two, id, failure).compact()
}

/// The id a reply to `id` names: `id` itself where the protocol takes it,
/// a string or an integer as it is written, and null in place of any other
/// number.
fn answerable(id: Id<'_>) -> Id<'_> {
    match id {
        Id::Number(number) if !calls::whole(&number.written()) => Id::Null,
        _ => id,
    }
}

/// Whether `node` is a reply: an object with a `result` or an `error` and
/// no `method`.
fn is_reply(node: Node<'_>) -> bool {
    let Value::Object(object) = node.value() else {
        return false;
    };
    let has = |key| object.get(key).is_some();
    !has("method") && (has("result") || has("error"))
}

/// The parameters of `request`, where it has them. The protocol's are an
/// object by name, so an array is refused.
fn params<'d>(request: &Request<'d>) -> Result<Option<Object<'d>>, Failure<'static>> {
    match request.params().map(|node| node.value()) {
        None => Ok(None),
        Some(Value::Object(object)) => Ok(Some(object)),
        Some(_) => Err(Failure::INVALID_PARAMS),
    }
}

#[cfg(test)]
mod tests;
