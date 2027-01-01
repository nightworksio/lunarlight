//! Slack's Socket Mode: a connection asked for with the app-level token,
//! each envelope handed over to be acknowledged, the next connection asked
//! for before Slack ends the one held, and a new one whenever Slack ends
//! one anyway.
//!
//! [`Session`] does no I/O. The caller sends the request an
//! [`Effect::Open`] carries through any `Http` and hands the answer to
//! [`answered`](Session::answered), opens a WebSocket as each
//! [`Effect::Connect`] says, keeping it by its [`Link`], hands over each
//! text frame with [`received`](Session::received) and the end of each
//! connection with [`closed`](Session::closed), each naming the
//! connection, acknowledges each envelope with
//! [`acknowledge`](Session::acknowledge), and calls
//! [`tick`](Session::tick) once the time [`deadline`](Session::deadline)
//! names has come.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::Backoff;
use lunarlight_clock::later;
use lunarlight_http::{
    Credential, Headers, HostName, HttpError, Method, Request, Response, status,
};
use lunarlight_json::{Document, Limits as JsonLimits, Node, Options, Value, parse, parse_frame};
use lunarlight_rand::{Random, draw};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_withheld::Quoted;
// Where Slack's Web API is, with no `/` at its end, which the request for a
// connection goes to where the session is told nowhere else.
use lunarlight_slack::{API, Refusal, is_code};

mod driven;

pub use driven::{Acknowledged, Driven, Event, Handler};

use crate::address::{under, wss};
use crate::error::{Error, Reason};
use crate::frame::{Limits, member, optional, quoted};
use crate::lost::Lost;

/// The domain Socket Mode's addresses are under, the only one a session
/// connects to unless it is told others.
pub const DOMAIN: &str = "slack.com";

/// The method of Slack's Web API that answers with an address to connect
/// to.
pub(crate) const OPEN: &str = "apps.connections.open";

/// The most bytes of the answer to the request for a connection that are
/// read: it is a small object with one address in it.
pub const MOST_ANSWER_BYTES: usize = 64 * 1024;

/// The close code a session closes with: Slack keeps nothing of a
/// connection once it is gone, so there is nothing to keep it for.
pub const CLOSE: u16 = 1000;

/// How long a session waits for Slack's greeting on a connection it opened,
/// unless it is told otherwise.
///
/// Slack greets a connection with its first frame, as soon as it is open,
/// and delivers nothing over it before then, so one that has said nothing
/// for this long is held by something that is not Slack, such as a proxy
/// that took the socket and forwards nothing. The bound covers the opening
/// of the socket too, which takes a few round trips on a slow link. Ten
/// seconds, because what Slack could not deliver meanwhile is not kept for
/// long: it tries an event again a few times over some minutes, and then
/// drops it.
pub const HELLO_WITHIN: Duration = Duration::from_secs(10);

/// How long before Slack ends a connection a session asks for the one that
/// is to take over from it, unless it is told otherwise.
///
/// Slack says about how long a connection lasts, and no more precisely
/// than that, so the margin is wide: five minutes against a lifetime of
/// hours costs one connection opened that much early, while one opened
/// too late leaves the app with none until it is.
pub const RENEW_BEFORE: Duration = Duration::from_mins(5);

/// The shortest lifetime of a connection that a session renews before it
/// ends. Slack limits how often a connection may be asked for, and a
/// session that renewed one of a few seconds would ask that often; one
/// that is to last less than this is left for Slack to end.
pub(crate) const SHORTEST_LIFETIME: Duration = Duration::from_mins(10);

/// The reason a disconnect gives where Socket Mode was turned off for the
/// app.
pub(crate) const LINK_DISABLED: &str = "link_disabled";

/// Where a session asks for a connection, who it says asks, where it
/// connects, how long it waits before it asks again, and how much of a
/// frame it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    api: String,
    agent: Option<String>,
    domains: Vec<HostName>,
    backoff: Backoff,
    hello: Duration,
    renew: Duration,
    limits: Limits,
}

impl Settings {
    /// Slack's own [`API`], asked with no `User-Agent`, connecting only under
    /// [`DOMAIN`], waiting as
    /// [`Backoff::STANDARD`], greeted within [`HELLO_WITHIN`], renewing
    /// [`RENEW_BEFORE`] a connection ends, and reading within the default
    /// [`Limits`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            api: base(API),
            agent: None,
            domains: HostName::new(DOMAIN).into_iter().collect(),
            backoff: Backoff::STANDARD,
            hello: HELLO_WITHIN,
            renew: RENEW_BEFORE,
            limits: Limits::default(),
        }
    }

    /// The same, asking for a connection of the Web API at `api`, as where a
    /// proxy or a test server stands in for Slack's.
    #[must_use]
    pub fn api(self, api: &str) -> Self {
        Self {
            api: base(api),
            ..self
        }
    }

    /// The same, the request for a connection saying it is sent by `agent`
    /// in its `User-Agent`, as an app names itself in each request it sends
    /// Slack's Web API, so that Slack can tell its requests apart from
    /// others' when it looks into them.
    ///
    /// # Errors
    ///
    /// [`Reason::BadAgent`] where `agent` is empty, or holds a byte that is
    /// not printable ASCII, a space or a tab, or a space or a tab at an end:
    /// the header would not carry it as it is written.
    pub fn agent(self, agent: &str) -> Result<Self, Error> {
        if agent.is_empty() || Headers::unwritable("User-Agent", agent).is_some() {
            return Err(Error::new(Reason::BadAgent));
        }
        Ok(Self {
            agent: Some(agent.to_owned()),
            ..self
        })
    }

    /// The same, connecting under `domains` alone.
    #[must_use]
    pub fn domains(self, domains: Vec<HostName>) -> Self {
        Self { domains, ..self }
    }

    /// The same, waiting before it asks again as `backoff` says.
    #[must_use]
    pub fn backoff(self, backoff: Backoff) -> Self {
        Self { backoff, ..self }
    }

    /// The same, closing a connection Slack has not greeted within `hello`
    /// of the session connecting, and asking for another after a wait.
    #[must_use]
    pub fn hello_within(self, hello: Duration) -> Self {
        Self { hello, ..self }
    }

    /// The same, asking for the connection that is to take over `renew`
    /// before Slack said the one held ends, and never sooner than halfway
    /// through its lifetime.
    #[must_use]
    pub fn renew_before(self, renew: Duration) -> Self {
        Self { renew, ..self }
    }

    /// The same, reading each frame within `limits`.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new()
    }
}

/// One delivery Slack made over the connection, which the caller
/// acknowledges by its id within three seconds, or Slack delivers it again.
///
/// The payload is the JSON Slack wrote, as it wrote it. It holds whatever
/// the delivery carries, a `response_url` that answers as the app among
/// it, so `Debug` shows its length and never what it says.
#[derive(Clone, PartialEq, Eq)]
pub struct Envelope {
    id: String,
    kind: String,
    payload: String,
    accepts_response_payload: bool,
    retry_attempt: u64,
    retry_reason: Option<String>,
}

impl Envelope {
    /// The id the acknowledgement names.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What it delivers: `events_api`, `slash_commands`, `interactive`, or
    /// a kind Slack adds.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The payload, the JSON Slack wrote, or `null` where it wrote none.
    #[must_use]
    pub fn payload(&self) -> &str {
        &self.payload
    }

    /// Whether the acknowledgement may carry an answer, as for a slash
    /// command.
    #[must_use]
    pub const fn accepts_response_payload(&self) -> bool {
        self.accepts_response_payload
    }

    /// How many times Slack delivered it before, unacknowledged: 0 for the
    /// first delivery. A caller that acted on an earlier delivery does not
    /// act again.
    #[must_use]
    pub const fn retry_attempt(&self) -> u64 {
        self.retry_attempt
    }

    /// Why Slack delivered it again, where it did.
    #[must_use]
    pub fn retry_reason(&self) -> Option<&str> {
        self.retry_reason.as_deref()
    }
}

impl fmt::Debug for Envelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Envelope")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field(
                "payload",
                &format_args!(
                    "{} {}",
                    self.payload.len(),
                    if self.payload.len() == 1 {
                        "byte"
                    } else {
                        "bytes"
                    }
                ),
            )
            .field("accepts_response_payload", &self.accepts_response_payload)
            .field("retry_attempt", &self.retry_attempt)
            .field("retry_reason", &self.retry_reason)
            .finish()
    }
}

/// One WebSocket a session opened, by the number it gave it: the first is
/// 1, and each after it one more.
///
/// A session holds two connections while it renews one, so each effect
/// that concerns a connection names it, and the caller says which one a
/// frame came over and which one ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Link(u64);

impl Link {
    /// The connection numbered `number`, as a caller that keeps its
    /// connections by number names one back.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// Its number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// What the caller does next, as a session tells it.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Effect {
    /// Send this request, and hand what it came to to
    /// [`Session::answered`].
    Open(Request),
    /// Open a WebSocket at this address, as this connection. Its query
    /// holds a ticket, which the address's `Debug` and `Display` redact.
    Connect {
        /// The connection it is.
        link: Link,
        /// Where it opens.
        address: SecretText,
    },
    /// Send this text frame over this connection.
    Send {
        /// The connection it goes over.
        link: Link,
        /// The frame.
        frame: SecretText,
    },
    /// Close this connection with this code. The session does not wait to
    /// be told it closed.
    Close {
        /// The connection to close.
        link: Link,
        /// The code it closes with.
        code: u16,
    },
    /// Slack greeted a connection, ready to deliver.
    Hello {
        /// How many connections the app holds, this one among them, where
        /// Slack said.
        connections: Option<u64>,
    },
    /// Slack delivered this envelope, which the caller acknowledges.
    Envelope(Envelope),
    /// The connection `link` was lost, or the one asked for was not had
    /// where `link` is none, as `cause` says, and the session asks for
    /// another once `wait` is over: when [`deadline`](Session::deadline)
    /// names. A connection lost while another takes over from it, or while
    /// the session is after one already, is not waited for, and not told.
    /// One Slack said it is about to end, [`Lost::Asked`], serves on until
    /// another takes over from it or Slack ends it.
    Lost {
        /// The connection lost, or none for one that was asked for.
        link: Option<Link>,
        /// Why.
        cause: Lost,
        /// How long the session waits before it asks again.
        wait: Duration,
    },
    /// The session stopped, and asking again cannot help.
    Stop(Error),
}

impl Effect {
    /// Every act's name, in the order of the variants: the same in every
    /// language, as the TypeScript package's `act` writes it.
    pub const ACTS: [&str; 8] = [
        "open", "connect", "send", "close", "hello", "envelope", "lost", "stop",
    ];

    /// What the caller does, in `snake_case`, one of [`ACTS`](Self::ACTS):
    /// a binding names its cases by it, and so has no case for an effect it
    /// does not know.
    #[must_use]
    pub const fn act(&self) -> &'static str {
        match self {
            Self::Open(_) => "open",
            Self::Connect { .. } => "connect",
            Self::Send { .. } => "send",
            Self::Close { .. } => "close",
            Self::Hello { .. } => "hello",
            Self::Envelope(_) => "envelope",
            Self::Lost { .. } => "lost",
            Self::Stop(_) => "stop",
        }
    }
}

/// Each effect with what it holds, and where a connection opens without its
/// query, which holds the ticket.
impl fmt::Debug for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(request) => f.debug_tuple("Open").field(request).finish(),
            Self::Connect { link, address } => f
                .debug_struct("Connect")
                .field("link", link)
                .field("address", &address.without_credentials())
                .finish(),
            Self::Send { link, frame } => f
                .debug_struct("Send")
                .field("link", link)
                .field("frame", frame)
                .finish(),
            Self::Close { link, code } => f
                .debug_struct("Close")
                .field("link", link)
                .field("code", code)
                .finish(),
            Self::Hello { connections } => f
                .debug_struct("Hello")
                .field("connections", connections)
                .finish(),
            Self::Envelope(envelope) => f.debug_tuple("Envelope").field(envelope).finish(),
            Self::Lost { link, cause, wait } => f
                .debug_struct("Lost")
                .field("link", link)
                .field("cause", cause)
                .field("wait", wait)
                .finish(),
            Self::Stop(error) => f.debug_tuple("Stop").field(error).finish(),
        }
    }
}

/// Whether a session is after a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Not started.
    Idle,
    /// After none: it holds the connections it needs.
    Settled,
    /// The request for a connection is out.
    Asking,
    /// Waiting until it asks again.
    Waiting(Timestamp),
    /// Stopped for good.
    Stopped,
}

/// One connection a session opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Socket {
    /// Which one.
    link: Link,
    /// Until when the session waits for Slack's greeting, or none once
    /// Slack greeted it.
    greeting: Option<Timestamp>,
    /// When the session asks for the connection that is to take over from
    /// it, where Slack said how long it lasts.
    renew: Option<Timestamp>,
}

/// One Socket Mode session of a Slack app.
///
/// It holds the app-level token, checked as `http`'s [`Credential`] checks
/// one and redacted by its `Debug`, and the source of random bytes its
/// waits are spread with.
///
/// # Renewing a connection
///
/// Slack ends each connection after a while, and says in its greeting
/// about how long, as `debug_info.approximate_connection_time`, in
/// seconds. A session asks for the next connection a margin before then,
/// [`RENEW_BEFORE`] unless it is told otherwise, and holds both while the
/// new one opens: Slack delivers over either, and every envelope is handed
/// over whichever it came by. Once Slack greets the new connection, the
/// session closes the old one and acknowledges over the new one, so
/// nothing waits on a connection Slack is about to end. Where the new one
/// cannot be had, the old one serves on, and the session asks again after
/// a wait.
///
/// A `disconnect` says that Slack is about to end the connection it comes
/// over, some ten seconds later where its reason is `warning`. The session
/// asks for the next one after its shortest wait, and hands over and
/// acknowledges over the old one until Slack greets the new one or ends the
/// old, so that no time passes with no connection where Slack leaves any.
pub struct Session<R> {
    token: Credential,
    settings: Settings,
    random: R,
    state: State,
    /// The connection the session acknowledges over.
    live: Option<Socket>,
    /// The connection that takes over from `live` once Slack greets it.
    fresh: Option<Socket>,
    /// The number of the last connection opened.
    links: u64,
    failures: u32,
}

impl<R: Random> Session<R> {
    /// A session of the app whose app-level token is `token`, spreading its
    /// waits with draws from `random`.
    ///
    /// # Errors
    ///
    /// [`Reason::BadToken`] where `token` is empty, or holds a byte that is
    /// not printable ASCII or a space, or a space at an end: the header it
    /// is sent in would not carry it as it is, and a line end in it would
    /// end the header and write another.
    pub fn new(token: Secret<String>, settings: Settings, random: R) -> Result<Self, Error> {
        let token = Credential::new(token).map_err(|_| Error::new(Reason::BadToken))?;
        Ok(Self {
            token,
            settings,
            random,
            state: State::Idle,
            live: None,
            fresh: None,
            links: 0,
            failures: 0,
        })
    }

    /// Starts the session: asks for a connection. A session that started
    /// already does nothing more.
    pub fn start(&mut self) -> Vec<Effect> {
        if self.state != State::Idle {
            return Vec::new();
        }
        self.ask()
    }

    /// The request that asks Slack for a connection: a `POST` to
    /// `apps.connections.open`, naming who sends it where the settings
    /// name an [`agent`](Settings::agent), with the app-level token as its
    /// bearer.
    #[must_use]
    pub fn opening(&self) -> Request {
        let request = Request::new(
            Method::Post,
            SecretText::plain(format!("{}{OPEN}", self.settings.api)),
        )
        .header(
            "Content-Type",
            SecretText::plain("application/x-www-form-urlencoded"),
        );
        match &self.settings.agent {
            Some(agent) => request.identified(agent),
            None => request,
        }
        .bearer(&self.token)
        .at_most(MOST_ANSWER_BYTES)
    }

    /// When [`tick`](Self::tick) is next to be called: the soonest of when
    /// the wait before asking again is over, when the session gives up on a
    /// greeting, and when it asks for the connection that is to take over.
    /// Nothing where none of them is to come.
    #[must_use]
    pub fn deadline(&self) -> Option<Timestamp> {
        let waiting = match self.state {
            State::Waiting(until) => Some(until),
            _ => None,
        };
        [
            waiting,
            self.live.and_then(|live| live.greeting),
            self.fresh.and_then(|fresh| fresh.greeting),
            self.renewal(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// What to do with what the request for a connection came to at `now`:
    /// connect where Slack answered with an address, stop where it refused
    /// the token or the address is outside the session's domains, and ask
    /// again after a wait otherwise, as long as Slack asked where it did.
    ///
    /// An answer that comes while no request is out changes nothing.
    pub fn answered(
        &mut self,
        now: Timestamp,
        answer: &Result<Response, HttpError>,
    ) -> Vec<Effect> {
        if self.state != State::Asking {
            return Vec::new();
        }
        match self.address(answer) {
            Opened::At(address) => {
                self.state = State::Settled;
                self.links = self.links.saturating_add(1);
                let socket = Socket {
                    link: Link(self.links),
                    greeting: Some(later(now, self.settings.hello)),
                    renew: None,
                };
                if self.live.is_some() {
                    self.fresh = Some(socket);
                } else {
                    self.live = Some(socket);
                }
                vec![Effect::Connect {
                    link: socket.link,
                    address,
                }]
            }
            Opened::Stop(error) => self.stopped(Some(error)),
            Opened::Again(named, cause) => vec![self.wait(now, named, None, cause)],
        }
    }

    /// What to do with the text `frame` the connection `link` received at
    /// `now`.
    ///
    /// A frame that comes over a connection the session no longer holds is
    /// that connection's last, and is not read.
    ///
    /// # Errors
    ///
    /// Where the frame is not JSON, is larger or deeper than the session's
    /// [`Limits`], names a member twice, or is not written as Slack writes
    /// one. The session is then as it was.
    pub fn received(
        &mut self,
        now: Timestamp,
        link: Link,
        frame: &str,
    ) -> Result<Vec<Effect>, Error> {
        let fresh = match (self.live, self.fresh) {
            (Some(live), _) if live.link == link => false,
            (_, Some(fresh)) if fresh.link == link => true,
            _ => return Ok(Vec::new()),
        };
        let document = parse_frame::<Reason, _, _>(frame, self.settings.limits)?;
        let root = document.root();
        let kind = optional(&root, "type", Node::as_str)?;
        let id = optional(&root, "envelope_id", Node::as_str)?;
        match (kind, id) {
            (Some("hello"), _) => {
                let connections = optional(&root, "num_connections", Node::as_u64)?;
                Ok(self.greeted(now, fresh, lifetime(&root), connections))
            }
            (Some("disconnect"), _) => {
                let reason = optional(&root, "reason", Node::as_str)?;
                if reason == Some(LINK_DISABLED) {
                    return Ok(self.stopped(Some(Error::new(Reason::Disabled))));
                }
                let serves = self.live.is_some_and(|live| live.greeting.is_none());
                if serves && !fresh {
                    return Ok(self.ending(now, link).into_iter().collect());
                }
                let lost = self.ended(now, link, Lost::Asked);
                Ok([Effect::Close { link, code: CLOSE }]
                    .into_iter()
                    .chain(lost)
                    .collect())
            }
            (Some(kind), Some(id)) => Ok(vec![Effect::Envelope(enveloped(&root, kind, id)?)]),
            _ => Ok(Vec::new()),
        }
    }

    /// The frame that acknowledges the envelope `id`, carrying `payload`, a
    /// JSON value, where the envelope accepts one. It goes over the
    /// connection the session holds, the newest Slack greeted, whichever
    /// connection the envelope came by: one that came over a connection the
    /// session has since closed is acknowledged over the one that took
    /// over, and where Slack does not take it there, it delivers the
    /// envelope again, its retry attempt counted up.
    ///
    /// # Errors
    ///
    /// [`Reason::NotReady`] where no connection is open, and
    /// [`Reason::Payload`] where `payload` is not JSON.
    pub fn acknowledge(&self, id: &str, payload: Option<&str>) -> Result<Vec<Effect>, Error> {
        let Some(live) = self.live else {
            return Err(Error::new(Reason::NotReady));
        };
        let payload = match payload {
            Some(payload) => {
                let limits = JsonLimits::default()
                    .bytes(MOST_ANSWER_BYTES)
                    .depth(self.settings.limits.most_depth());
                let document: Document<'_> = parse(payload, &Options::new().limits(limits))
                    .map_err(|error| Error::new(Reason::Payload).at(error.at()))?;
                format!(",\"payload\":{}", document.text().trim())
            }
            None => String::new(),
        };
        Ok(vec![Effect::Send {
            link: live.link,
            frame: SecretText::plain(format!("{{\"envelope_id\":{}{payload}}}", quoted(id))),
        }])
    }

    /// What to do now that the connection `link` closed with `code`, or
    /// was lost or never opened with none: go on over the one that was to
    /// take over from it, or ask for another after a wait. Slack keeps
    /// nothing of a connection, so how it closed changes nothing but what
    /// the session says it was lost for.
    ///
    /// The end of a connection the session closed itself, or no longer
    /// holds, changes nothing.
    pub fn closed(&mut self, now: Timestamp, link: Link, code: Option<u16>) -> Vec<Effect> {
        self.ended(now, link, Lost::Closed(code))
            .into_iter()
            .collect()
    }

    /// What to do now that the time is `now`: close a connection Slack did
    /// not greet in time, ask for the connection that is to take over from
    /// one Slack is about to end, and ask for a connection where the wait
    /// before asking again is over.
    pub fn tick(&mut self, now: Timestamp) -> Vec<Effect> {
        let mut effects = Vec::new();
        for socket in [self.fresh, self.live].into_iter().flatten() {
            if socket.greeting.is_some_and(|until| until <= now) {
                let lost = self.ended(now, socket.link, Lost::Ungreeted);
                effects.push(Effect::Close {
                    link: socket.link,
                    code: CLOSE,
                });
                effects.extend(lost);
            }
        }
        if self.renewal().is_some_and(|renew| renew <= now) {
            if let Some(live) = &mut self.live {
                live.renew = None;
            }
            effects.extend(self.ask());
        }
        if let State::Waiting(until) = self.state
            && until <= now
        {
            effects.extend(self.ask());
        }
        effects
    }

    /// Ends the session: closes every connection it holds.
    pub fn stop(&mut self) -> Vec<Effect> {
        self.stopped(None)
    }

    /// Asks for a connection.
    fn ask(&mut self) -> Vec<Effect> {
        self.state = State::Asking;
        vec![Effect::Open(self.opening())]
    }

    /// When the session asks for the connection that is to take over from
    /// the one it holds: where Slack said how long that one lasts, and the
    /// session is after no other.
    fn renewal(&self) -> Option<Timestamp> {
        if self.state != State::Settled || self.fresh.is_some() {
            return None;
        }
        self.live.and_then(|live| live.renew)
    }

    /// Slack greeted the connection the session holds, or the one that is
    /// to take over from it, at `now`, saying it lasts about `lifetime`.
    /// The one it took over from is closed.
    fn greeted(
        &mut self,
        now: Timestamp,
        fresh: bool,
        lifetime: Option<Duration>,
        connections: Option<u64>,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        if fresh && let (Some(old), Some(new)) = (self.live, self.fresh.take()) {
            effects.push(Effect::Close {
                link: old.link,
                code: CLOSE,
            });
            self.live = Some(new);
        }
        let renew = lifetime.and_then(|lifetime| renewed(now, lifetime, self.settings.renew));
        self.live = self.live.map(|live| Socket {
            greeting: None,
            renew,
            ..live
        });
        self.failures = 0;
        effects.push(Effect::Hello { connections });
        effects
    }

    /// Slack is about to end the connection `link`, which the session holds
    /// and serves on over: another is asked for after a wait, where the
    /// session is after none already, and takes over from it once greeted.
    fn ending(&mut self, now: Timestamp, link: Link) -> Option<Effect> {
        (self.state == State::Settled && self.fresh.is_none())
            .then(|| self.wait(now, None, Some(link), Lost::Asked))
    }

    /// The connection `link` ended at `now`, for `cause`: the one that was
    /// to take over from it does, where it was the one the session holds,
    /// and the session asks for another after a wait where none is left to
    /// take over and it is not after one already, which it says.
    fn ended(&mut self, now: Timestamp, link: Link, cause: Lost) -> Option<Effect> {
        if self.live.is_some_and(|live| live.link == link) {
            self.live = self.fresh.take();
            (self.live.is_none() && self.state == State::Settled)
                .then(|| self.wait(now, None, Some(link), cause))
        } else if self.fresh.is_some_and(|fresh| fresh.link == link) {
            self.fresh = None;
            Some(self.wait(now, None, Some(link), cause))
        } else {
            None
        }
    }

    /// Stops for good, closing every connection the session holds, and
    /// says why where it was not asked to.
    fn stopped(&mut self, error: Option<Error>) -> Vec<Effect> {
        self.state = State::Stopped;
        let mut effects: Vec<Effect> = [self.live.take(), self.fresh.take()]
            .into_iter()
            .flatten()
            .map(|socket| Effect::Close {
                link: socket.link,
                code: CLOSE,
            })
            .collect();
        effects.extend(error.map(Effect::Stop));
        effects
    }

    /// Waits before asking again: as long as Slack `named`, where that is
    /// longer than the session's own wait; and says so, with the connection
    /// `link` lost for `cause`.
    fn wait(
        &mut self,
        now: Timestamp,
        named: Option<Duration>,
        link: Option<Link>,
        cause: Lost,
    ) -> Effect {
        let own = self
            .settings
            .backoff
            .wait(self.failures, draw(&self.random));
        self.failures = self.failures.saturating_add(1);
        let wait = named.map_or(own, |named| named.max(own));
        self.state = State::Waiting(later(now, wait));
        Effect::Lost { link, cause, wait }
    }

    /// What `answer` says of the connection asked for.
    fn address(&self, answer: &Result<Response, HttpError>) -> Opened {
        let response = match answer {
            Ok(response) => response,
            // Neither a request the policy refused nor one no client sends
            // is answered by asking again.
            Err(error) if error.unanswered().refused_before_sending() => {
                return Opened::Stop(Error::new(Reason::Unreachable));
            }
            Err(error) => return Opened::Again(None, Lost::Unanswered(error.clone())),
        };
        let unaddressed = |said: Option<&str>| Lost::Unaddressed {
            status: response.status,
            said: said.map(Quoted::new),
        };
        match response.status {
            status::UNAUTHORIZED | status::FORBIDDEN => {
                return Opened::Stop(Error::refused(response.status, None));
            }
            status::TOO_MANY_REQUESTS => {
                return Opened::Again(response.retry_after(), unaddressed(None));
            }
            _ if !response.succeeded() => return Opened::Again(None, unaddressed(None)),
            _ => {}
        }
        let Some(document) = response
            .body
            .as_deref()
            .and_then(|body| std::str::from_utf8(body).ok())
            .and_then(|body| {
                let limits = Limits::default().bytes(MOST_ANSWER_BYTES).depth(16);
                parse_frame::<Reason, _, _>(body, limits).ok()
            })
        else {
            return Opened::Again(None, unaddressed(None));
        };
        let root = document.root();
        let ok = member(&root, "ok").map(|node| node.value());
        if ok != Some(Value::Bool(true)) {
            let code = member(&root, "error")
                .and_then(|node| node.as_str())
                .filter(|code| is_code(code));
            return match code.and_then(|code| Some((code, Refusal::of(code)?))) {
                Some((code, Refusal::Token)) => {
                    Opened::Stop(Error::refused(response.status, Some(code)))
                }
                Some((code, Refusal::RateLimited)) => {
                    Opened::Again(response.retry_after(), unaddressed(Some(code)))
                }
                _ => Opened::Again(None, unaddressed(code)),
            };
        }
        let Some((address, url)) = member(&root, "url")
            .and_then(|node| node.as_str())
            .and_then(|address| Some((address, wss(address).ok()?)))
        else {
            return Opened::Again(None, unaddressed(None));
        };
        if !under(&url, &self.settings.domains) {
            return Opened::Stop(Error::new(Reason::Outside));
        }
        Opened::At(ticketed(address))
    }
}

impl<R> fmt::Debug for Session<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("token", &self.token)
            .field("state", &self.state)
            .field("live", &self.live)
            .field("fresh", &self.fresh)
            .field("failures", &self.failures)
            .finish_non_exhaustive()
    }
}

/// What the request for a connection came to.
enum Opened {
    /// An address to connect to.
    At(SecretText),
    /// A refusal that asking again cannot help.
    Stop(Error),
    /// Nothing yet, for this cause: ask again, after at least the wait
    /// Slack named, where it named one.
    Again(Option<Duration>, Lost),
}

/// The envelope `root` is, of `kind`, by `id`.
fn enveloped(root: &Node<'_>, kind: &str, id: &str) -> Result<Envelope, Error> {
    let accepts = optional(root, "accepts_response_payload", |node| {
        match node.value() {
            Value::Bool(accepts) => Some(accepts),
            _ => None,
        }
    })?;
    Ok(Envelope {
        id: id.to_owned(),
        kind: kind.to_owned(),
        payload: member(root, "payload")
            .map_or_else(|| "null".to_owned(), |node| node.raw().to_owned()),
        accepts_response_payload: accepts.unwrap_or(false),
        retry_attempt: optional(root, "retry_attempt", Node::as_u64)?.unwrap_or(0),
        retry_reason: optional(root, "retry_reason", Node::as_str)?
            .filter(|reason| !reason.is_empty())
            .map(ToOwned::to_owned),
    })
}

/// How long Slack said in its greeting `root` that the connection lasts:
/// `debug_info.approximate_connection_time`, in seconds, where it is a
/// whole number. Slack writes it among what it writes to debug by, so one
/// written otherwise is taken as unsaid rather than refusing the greeting.
fn lifetime(root: &Node<'_>) -> Option<Duration> {
    member(root, "debug_info")
        .and_then(|debug| member(&debug, "approximate_connection_time"))
        .and_then(|node| node.as_u64())
        .map(Duration::from_secs)
}

/// When a session greeted at `now` on a connection that lasts about
/// `lifetime` asks for the one that is to take over: `renew` before it
/// ends, or halfway through where that is sooner, and never for a
/// connection shorter than [`SHORTEST_LIFETIME`].
fn renewed(now: Timestamp, lifetime: Duration, renew: Duration) -> Option<Timestamp> {
    if lifetime < SHORTEST_LIFETIME {
        return None;
    }
    let half = lifetime.checked_div(2).unwrap_or_default();
    Some(later(now, lifetime.saturating_sub(renew.min(half))))
}

/// `api` as the base a method's name is written after: with one `/` at its
/// end, whether it was written with one or not.
fn base(api: &str) -> String {
    if api.ends_with('/') {
        api.to_owned()
    } else {
        format!("{api}/")
    }
}

/// `address` with its query, which holds the connection's ticket, kept as
/// a secret.
fn ticketed(address: &str) -> SecretText {
    match address.split_once('?') {
        Some((before, query)) => {
            SecretText::plain(format!("{before}?")).and_secret(Secret::new(query))
        }
        None => SecretText::plain(address),
    }
}

#[cfg(test)]
mod tests;
