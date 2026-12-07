//! Slack's Socket Mode: a connection asked for with the app-level token,
//! each envelope handed over to be acknowledged, and a new connection
//! whenever Slack ends one.
//!
//! [`Session`] does no I/O. The caller sends the request an
//! [`Effect::Open`] carries through any `Http` and hands the answer to
//! [`answered`](Session::answered), opens the WebSocket at the address an
//! [`Effect::Connect`] names, hands over each text frame with
//! [`received`](Session::received) and the end of the connection with
//! [`closed`](Session::closed), acknowledges each envelope with
//! [`acknowledge`](Session::acknowledge), and calls
//! [`tick`](Session::tick) once the time [`deadline`](Session::deadline)
//! names has come.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_http::{HostName, HttpError, Method, Request, Response, UnansweredKind, status};
use lunarlight_json::{Document, Limits as JsonLimits, Node, Options, Value, parse};
use lunarlight_rand::Random;
use lunarlight_secret::{Secret, SecretText};

use crate::address::{under, wss};
use crate::backoff::{Backoff, draw};
use crate::error::{Error, Reason};
use crate::frame::{self, Limits, count, member, optional, quoted, text};
use crate::later;

/// Where Slack's Web API is, which the request for a connection goes to
/// where the session is told nowhere else.
pub const API: &str = "https://slack.com/api/";

/// The domain Socket Mode's addresses are under, the only one a session
/// connects to unless it is told others.
pub const DOMAIN: &str = "slack.com";

/// The method of Slack's Web API that answers with an address to connect
/// to.
const OPEN: &str = "apps.connections.open";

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

/// The reason a disconnect gives where Socket Mode was turned off for the
/// app.
const LINK_DISABLED: &str = "link_disabled";

/// The error codes with which Slack refuses the token itself, or what it is
/// allowed to do: asking again with the same token is refused again.
const REFUSED: [&str; 8] = [
    "invalid_auth",
    "not_authed",
    "account_inactive",
    "token_revoked",
    "token_expired",
    "not_allowed_token_type",
    "missing_scope",
    "no_permission",
];

/// The longest error code a refusal is named by.
const MOST_CODE: usize = 64;

/// Where a session asks for a connection, where it connects, how long it
/// waits before it asks again, and how much of a frame it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    api: String,
    domains: Vec<HostName>,
    backoff: Backoff,
    hello: Duration,
    limits: Limits,
}

impl Settings {
    /// Slack's own [`API`], connecting only under [`DOMAIN`], waiting as
    /// [`Backoff::STANDARD`], greeted within [`HELLO_WITHIN`] and reading
    /// within the default [`Limits`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            api: API.to_owned(),
            domains: HostName::new(DOMAIN).into_iter().collect(),
            backoff: Backoff::STANDARD,
            hello: HELLO_WITHIN,
            limits: Limits::default(),
        }
    }

    /// The same, asking for a connection of the Web API at `api`, as where a
    /// proxy or a test server stands in for Slack's.
    #[must_use]
    pub fn api(self, api: &str) -> Self {
        let api = if api.ends_with('/') {
            api.to_owned()
        } else {
            format!("{api}/")
        };
        Self { api, ..self }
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
            .field("payload", &format_args!("{} bytes", self.payload.len()))
            .field("accepts_response_payload", &self.accepts_response_payload)
            .field("retry_attempt", &self.retry_attempt)
            .field("retry_reason", &self.retry_reason)
            .finish()
    }
}

/// What the caller does next, as a session tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Effect {
    /// Send this request, and hand what it came to to
    /// [`Session::answered`].
    Open(Request),
    /// Open a WebSocket at this address. Its query holds a ticket, which
    /// the address's `Debug` and `Display` redact.
    Connect(SecretText),
    /// Send this text frame.
    Send(SecretText),
    /// Close the WebSocket with this code. The session does not wait to be
    /// told it closed.
    Close(u16),
    /// Slack greeted the connection, ready to deliver.
    Hello {
        /// How many connections the app holds, this one among them, where
        /// Slack said.
        connections: Option<u64>,
    },
    /// Slack delivered this envelope, which the caller acknowledges.
    Envelope(Envelope),
    /// The session stopped, and asking again cannot help.
    Stop(Error),
}

/// Where a session is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Not started.
    Idle,
    /// The request for a connection is out.
    Asking,
    /// Waiting until it asks again.
    Waiting(Timestamp),
    /// Connected, waiting for Slack's greeting until the instant it holds,
    /// or greeted where it holds none.
    Open(Option<Timestamp>),
    /// Stopped for good.
    Stopped,
}

/// One Socket Mode session of a Slack app.
///
/// It holds the app-level token as a [`Secret`], which its `Debug`
/// redacts, and the source of random bytes its waits are spread with.
pub struct Session<R> {
    token: Secret<String>,
    settings: Settings,
    random: R,
    state: State,
    failures: u32,
}

impl<R: Random> Session<R> {
    /// A session of the app whose app-level token is `token`, spreading its
    /// waits with draws from `random`.
    #[must_use]
    pub const fn new(token: Secret<String>, settings: Settings, random: R) -> Self {
        Self {
            token,
            settings,
            random,
            state: State::Idle,
            failures: 0,
        }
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
    /// `apps.connections.open`, with the app-level token as its bearer.
    #[must_use]
    pub fn opening(&self) -> Request {
        Request::new(
            Method::Post,
            SecretText::plain(format!("{}{OPEN}", self.settings.api)),
        )
        .header(
            "Content-Type",
            SecretText::plain("application/x-www-form-urlencoded"),
        )
        .bearer(self.token.clone())
        .at_most(MOST_ANSWER_BYTES)
    }

    /// When [`tick`](Self::tick) is next to be called: when the wait before
    /// asking again is over, or when the session gives up on a greeting.
    /// Nothing otherwise.
    #[must_use]
    pub const fn deadline(&self) -> Option<Timestamp> {
        match self.state {
            State::Waiting(until) | State::Open(Some(until)) => Some(until),
            _ => None,
        }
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
                self.state = State::Open(Some(later(now, self.settings.hello)));
                vec![Effect::Connect(address)]
            }
            Opened::Stop(error) => {
                self.state = State::Stopped;
                vec![Effect::Stop(error)]
            }
            Opened::Again(named) => {
                self.wait(now, named);
                Vec::new()
            }
        }
    }

    /// What to do with the text `frame` the connection received.
    ///
    /// A frame that comes while no connection is open is the last
    /// connection's, and is not read.
    ///
    /// # Errors
    ///
    /// Where the frame is not JSON, is larger or deeper than the session's
    /// [`Limits`], names a member twice, or is not written as Slack writes
    /// one. The session is then as it was.
    pub fn received(&mut self, now: Timestamp, frame: &str) -> Result<Vec<Effect>, Error> {
        if !matches!(self.state, State::Open(_)) {
            return Ok(Vec::new());
        }
        let document = frame::read(frame, self.settings.limits)?;
        let root = document.root();
        let kind = optional(&root, "type", text)?;
        let id = optional(&root, "envelope_id", text)?;
        match (kind, id) {
            (Some("hello"), _) => {
                let connections = optional(&root, "num_connections", count)?;
                self.state = State::Open(None);
                self.failures = 0;
                Ok(vec![Effect::Hello { connections }])
            }
            (Some("disconnect"), _) => {
                let reason = optional(&root, "reason", text)?;
                if reason == Some(LINK_DISABLED) {
                    self.state = State::Stopped;
                    return Ok(vec![
                        Effect::Close(CLOSE),
                        Effect::Stop(Error::new(Reason::Disabled)),
                    ]);
                }
                self.wait(now, None);
                Ok(vec![Effect::Close(CLOSE)])
            }
            (Some(kind), Some(id)) => Ok(vec![Effect::Envelope(enveloped(&root, kind, id)?)]),
            _ => Ok(Vec::new()),
        }
    }

    /// The frame that acknowledges the envelope `id`, carrying `payload`, a
    /// JSON value, where the envelope accepts one.
    ///
    /// # Errors
    ///
    /// [`Reason::NotReady`] where no connection is open, and
    /// [`Reason::Payload`] where `payload` is not JSON.
    pub fn acknowledge(&self, id: &str, payload: Option<&str>) -> Result<Vec<Effect>, Error> {
        if !matches!(self.state, State::Open(_)) {
            return Err(Error::new(Reason::NotReady));
        }
        let payload = match payload {
            Some(payload) => {
                let limits = JsonLimits::new(MOST_ANSWER_BYTES, self.settings.limits.depth());
                let document: Document<'_> = parse(payload, &Options::new().limits(limits))
                    .map_err(|error| Error::new(Reason::Payload).at(error.at()))?;
                format!(",\"payload\":{}", document.text().trim())
            }
            None => String::new(),
        };
        Ok(vec![Effect::Send(SecretText::plain(format!(
            "{{\"envelope_id\":{}{payload}}}",
            quoted(id)
        )))])
    }

    /// What to do now that the connection closed, was lost or never
    /// opened: ask for another after a wait. Slack keeps nothing of a
    /// connection, so how it closed changes nothing.
    ///
    /// The end of a connection the session closed itself, or of one while
    /// none is open, changes nothing.
    pub fn closed(&mut self, now: Timestamp) -> Vec<Effect> {
        if matches!(self.state, State::Open(_)) {
            self.wait(now, None);
        }
        Vec::new()
    }

    /// What to do now that the time is `now`: ask for a connection where
    /// the wait before asking again is over, and close the connection Slack
    /// did not greet in time, to ask for another after a wait.
    pub fn tick(&mut self, now: Timestamp) -> Vec<Effect> {
        match self.state {
            State::Waiting(until) if until <= now => self.ask(),
            State::Open(Some(until)) if until <= now => {
                self.wait(now, None);
                vec![Effect::Close(CLOSE)]
            }
            _ => Vec::new(),
        }
    }

    /// Ends the session: closes the connection where one is open.
    pub fn stop(&mut self) -> Vec<Effect> {
        let open = matches!(self.state, State::Open(_));
        self.state = State::Stopped;
        if open {
            vec![Effect::Close(CLOSE)]
        } else {
            Vec::new()
        }
    }

    /// Asks for a connection.
    fn ask(&mut self) -> Vec<Effect> {
        self.state = State::Asking;
        vec![Effect::Open(self.opening())]
    }

    /// Waits before asking again: as long as Slack `named`, where that is
    /// longer than the session's own wait.
    fn wait(&mut self, now: Timestamp, named: Option<Duration>) {
        let own = self
            .settings
            .backoff
            .wait(self.failures, draw(&self.random));
        self.failures = self.failures.saturating_add(1);
        let wait = named.map_or(own, |named| named.max(own));
        self.state = State::Waiting(later(now, wait));
    }

    /// What `answer` says of the connection asked for.
    fn address(&self, answer: &Result<Response, HttpError>) -> Opened {
        let response = match answer {
            Ok(response) => response,
            Err(error) if error.unanswered() == UnansweredKind::Refused => {
                return Opened::Stop(Error::new(Reason::Unreachable));
            }
            Err(_) => return Opened::Again(None),
        };
        match response.status {
            status::UNAUTHORIZED | status::FORBIDDEN => {
                return Opened::Stop(Error::refused(response.status, None));
            }
            status::TOO_MANY_REQUESTS => return Opened::Again(response.retry_after()),
            _ if !response.succeeded() => return Opened::Again(None),
            _ => {}
        }
        let Some(document) = response
            .body
            .as_deref()
            .and_then(|body| std::str::from_utf8(body).ok())
            .and_then(|body| frame::read(body, Limits::new(MOST_ANSWER_BYTES, 16)).ok())
        else {
            return Opened::Again(None);
        };
        let root = document.root();
        let ok = member(&root, "ok").map(|node| node.value());
        if ok != Some(Value::Bool(true)) {
            let code = member(&root, "error")
                .and_then(|node| node.as_str())
                .filter(|code| is_code(code));
            return match code {
                Some(code) if REFUSED.contains(&code) => {
                    Opened::Stop(Error::refused(response.status, Some(code)))
                }
                Some("ratelimited") => Opened::Again(response.retry_after()),
                _ => Opened::Again(None),
            };
        }
        let Some((address, url)) = member(&root, "url")
            .and_then(|node| node.as_str())
            .and_then(|address| Some((address, wss(address).ok()?)))
        else {
            return Opened::Again(None);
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
    /// Nothing yet: ask again, after at least the wait Slack named, where
    /// it named one.
    Again(Option<Duration>),
}

/// The envelope `root` is, of `kind`, by `id`.
fn enveloped(root: &Node<'_>, kind: &str, id: &str) -> Result<Envelope, Error> {
    let accepts = optional(root, "accepts_response_payload", |value| match value {
        Value::Bool(accepts) => Some(accepts),
        _ => None,
    })?;
    Ok(Envelope {
        id: id.to_owned(),
        kind: kind.to_owned(),
        payload: member(root, "payload")
            .map_or_else(|| "null".to_owned(), |node| node.raw().to_owned()),
        accepts_response_payload: accepts.unwrap_or(false),
        retry_attempt: optional(root, "retry_attempt", count)?.unwrap_or(0),
        retry_reason: optional(root, "retry_reason", text)?
            .filter(|reason| !reason.is_empty())
            .map(ToOwned::to_owned),
    })
}

/// `address` with its query, which holds the connection's ticket, kept as
/// a secret.
fn ticketed(address: &str) -> SecretText {
    match address.split_once('?') {
        Some((before, query)) => {
            SecretText::plain(format!("{before}?")).then_secret(Secret::new(query))
        }
        None => SecretText::plain(address),
    }
}

/// Whether `code` names a refusal the way Slack names one: a short word of
/// lower-case letters and `_`.
fn is_code(code: &str) -> bool {
    (1..=MOST_CODE).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

#[cfg(test)]
mod tests;
