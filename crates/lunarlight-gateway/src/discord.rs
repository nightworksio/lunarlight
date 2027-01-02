//! Discord's Gateway: a session that identifies as the bot, beats as often
//! as Discord asks, resumes where it can, and hands over each event Discord
//! dispatches.
//!
//! [`Session`] does no I/O. The caller opens the WebSocket at the address an
//! [`Effect::Connect`] names, hands over each text frame with
//! [`received`](Session::received) and the end of the connection with
//! [`closed`](Session::closed), and calls [`tick`](Session::tick) once the
//! time [`deadline`](Session::deadline) names has come. Each answers with
//! the [`Effect`]s to carry out, in their order.
//!
//! A process that restarts takes the session up where the last one left
//! it: it keeps what [`Session::resumable`] answers, ends the last with
//! [`Session::suspend`] where it can, and starts the next with
//! [`Session::resume_from`], which resumes rather than identifying afresh,
//! so no identification is spent and no event is missed.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::{Backoff, share};
use lunarlight_clock::later;
use lunarlight_http::HostName;
use lunarlight_json::{Kind, Limits as JsonLimits, Node, Options, Value, parse, parse_frame};
use lunarlight_rand::{Random, draw};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_url::Url;

mod driven;
mod standing;

pub use driven::{Driven, Event, Handler};

use crate::address::{queried, under, wss};
use crate::error::{Error, Reason};
use crate::frame::{Limits, member, optional, quoted, quoted_secret};
use crate::lost::Lost;

/// Where a session connects where it was told nowhere else: version 10 of
/// the Gateway, in JSON, uncompressed. A bot that asks Discord's `GET
/// /gateway/bot` first connects where that answers.
pub const GATEWAY: &str = "wss://gateway.discord.gg/?v=10&encoding=json";

/// The domain the Gateway is under, the only one where a session resumes
/// unless it is told others.
pub const DOMAIN: &str = "discord.gg";

/// The most frames a connection may send in [`RATE_WINDOW`], Discord's
/// rate limit. One that sends more is closed by Discord.
pub const MOST_SENT: usize = 120;

/// The window [`MOST_SENT`] is counted over.
pub const RATE_WINDOW: Duration = Duration::from_mins(1);

/// The most bytes of one frame a session sends. Discord closes a connection
/// that sends a longer one.
pub const MOST_PAYLOAD_BYTES: usize = 4096;

/// The close code a session closes with where it means to resume: any code
/// but `1000` and `1001` keeps the session on Discord's side, and this one
/// is no code Discord sends itself.
pub const RESUMING_CLOSE: u16 = 4200;

/// The close code a session closes with where it ends the session on
/// Discord's side: once it is closed so, it cannot be resumed.
pub const ENDING_CLOSE: u16 = 1000;

/// An event Discord dispatches.
pub(crate) const DISPATCH: u64 = 0;
/// A beat, sent by either side.
pub(crate) const HEARTBEAT: u64 = 1;
/// The bot naming itself.
pub(crate) const IDENTIFY: u64 = 2;
/// A session taken up again.
pub(crate) const RESUME: u64 = 6;
/// Discord asking the session to reconnect.
pub(crate) const RECONNECT: u64 = 7;
/// Discord refusing the session.
pub(crate) const INVALID_SESSION: u64 = 9;
/// Discord greeting the connection with how often to beat.
pub(crate) const HELLO: u64 = 10;
/// Discord acknowledging a beat.
pub(crate) const HEARTBEAT_ACK: u64 = 11;

/// How long a session waits for Discord's greeting on a connection it
/// opened, unless it is told otherwise.
///
/// Discord greets a connection with its first frame, as soon as it is
/// open, so one that has said nothing for this long is held by something
/// that is not Discord's Gateway, such as a proxy that took the socket and
/// forwards nothing. The bound covers the opening of the socket too, which
/// takes a few round trips on a slow link. Twenty seconds is short against
/// what waiting costs: a session that resumes is handed every event it
/// missed, so a late greeting loses nothing, while one that gives up early
/// on a gateway that is merely slow waits out a backoff for nothing.
pub const HELLO_WITHIN: Duration = Duration::from_secs(20);

/// How often to beat where Discord's greeting names no interval it can be.
pub(crate) const BEAT: Duration = Duration::from_millis(41_250);
/// The shortest interval a session beats at, whatever Discord's greeting
/// names: a greeting that asks for a beat each millisecond would otherwise
/// have the session spend its rate limit on beats alone.
pub(crate) const SHORTEST_BEAT: Duration = Duration::from_secs(1);
/// The shortest wait before identifying afresh after Discord refused a
/// session; Discord asks for a wait of one to five seconds.
pub(crate) const AFRESH_FROM: Duration = Duration::from_secs(1);
/// How far the wait before identifying afresh is spread past the shortest.
pub(crate) const AFRESH_SPREAD: Duration = Duration::from_secs(4);
/// The close codes after which reconnecting cannot help: the token was
/// refused, the shard or the API version is wrong, or the intents are not
/// allowed.
pub(crate) const FATAL: [u16; 6] = [4004, 4010, 4011, 4012, 4013, 4014];
/// The close codes after which the session cannot be taken up again: the
/// sequence sent was wrong, or the session timed out.
pub(crate) const UNRESUMABLE: [u16; 2] = [4007, 4009];

/// How the bot names itself to Discord when it identifies.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Identify {
    intents: u64,
    os: String,
    browser: String,
    device: String,
    shard: Option<[u32; 2]>,
}

impl Identify {
    /// The bot, asking for the events of `intents`, Discord's bit field,
    /// on the host's operating system, as a library named `lunarlight`, in
    /// one shard.
    #[must_use]
    pub fn new(intents: u64) -> Self {
        Self {
            intents,
            os: std::env::consts::OS.to_owned(),
            browser: "lunarlight".to_owned(),
            device: "lunarlight".to_owned(),
            shard: None,
        }
    }

    /// The same, naming the operating system, the library and the device
    /// as the caller says: Discord shows none of them to anyone, and reads
    /// them for its own statistics.
    #[must_use]
    pub fn properties(self, os: &str, browser: &str, device: &str) -> Self {
        Self {
            os: os.to_owned(),
            browser: browser.to_owned(),
            device: device.to_owned(),
            ..self
        }
    }

    /// The same, as shard `id` of `count`, where `id` is below `count`.
    #[must_use]
    pub fn shard(self, id: u32, count: u32) -> Option<Self> {
        (id < count).then_some(Self {
            shard: Some([id, count]),
            ..self
        })
    }

    /// The intents it asks for.
    #[must_use]
    pub const fn intents(&self) -> u64 {
        self.intents
    }
}

/// Where a session connects and resumes, how long it waits before it
/// connects again, and how much of a frame it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    gateway: String,
    query: Option<String>,
    domains: Vec<HostName>,
    backoff: Backoff,
    hello: Duration,
    limits: Limits,
    caller_waits: bool,
}

impl Settings {
    /// The [`GATEWAY`], resuming only under [`DOMAIN`], waiting as
    /// [`Backoff::STANDARD`], greeted within [`HELLO_WITHIN`] and reading
    /// within the default [`Limits`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            gateway: GATEWAY.to_owned(),
            query: GATEWAY.split_once('?').map(|(_, query)| query.to_owned()),
            domains: HostName::new(DOMAIN).into_iter().collect(),
            backoff: Backoff::STANDARD,
            hello: HELLO_WITHIN,
            limits: Limits::default(),
            caller_waits: false,
        }
    }

    /// The same, connecting first at `url`, as `GET /gateway/bot` answers
    /// it, with the query of [`GATEWAY`] where it names none. A session
    /// resumes with the same query.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `url` is not a `wss` URL with a host and no
    /// login.
    pub fn gateway(self, url: &str) -> Result<Self, Error> {
        let gateway = wss(url)?;
        let query = gateway
            .query()
            .or(self.query.as_deref())
            .map(ToOwned::to_owned);
        Ok(Self {
            gateway: queried(&gateway, query.as_deref()),
            query,
            ..self
        })
    }

    /// The same, resuming under `domains` alone, as where a proxy stands in
    /// front of Discord.
    #[must_use]
    pub fn domains(self, domains: Vec<HostName>) -> Self {
        Self { domains, ..self }
    }

    /// The same, waiting before it connects again as `backoff` says.
    #[must_use]
    pub fn backoff(self, backoff: Backoff) -> Self {
        Self { backoff, ..self }
    }

    /// The same, closing a connection Discord has not greeted within
    /// `hello` of the session asking for it, and connecting again after a
    /// wait.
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

/// What a session needs to be taken up again, by this process or another:
/// the session Discord took up, the last sequence number it gave, and
/// where it said to resume.
///
/// The session id is a credential of sorts: with the token, it takes over
/// the session and every event Discord holds for it. So it is held as a
/// [`Secret`], which `Debug` redacts, and nothing here serialises it: a
/// caller that stores it writes each part, the id by `expose`, and keeps
/// it as it keeps the token.
#[derive(Clone, PartialEq, Eq)]
pub struct Resumable {
    id: Secret<String>,
    sequence: u64,
    url: Option<Url>,
}

impl Resumable {
    /// The session `session_id`, whose last sequence number is `sequence`,
    /// to be resumed at `url`, or at the gateway where it is none.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `url` is not a `wss` URL with a host and no
    /// login.
    pub fn new(
        session_id: Secret<String>,
        sequence: u64,
        url: Option<&str>,
    ) -> Result<Self, Error> {
        Ok(Self {
            id: session_id,
            sequence,
            url: url.map(wss).transpose()?,
        })
    }

    /// The session Discord took up.
    #[must_use]
    pub const fn session_id(&self) -> &Secret<String> {
        &self.id
    }

    /// The last sequence number Discord gave.
    #[must_use]
    pub const fn sequence(&self) -> u64 {
        self.sequence
    }

    /// Where Discord said to resume, where it said so somewhere the
    /// session would go.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_ref().map(Url::expose_href)
    }
}

impl fmt::Debug for Resumable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resumable")
            .field("id", &self.id)
            .field("sequence", &self.sequence)
            .field("url", &self.url.as_ref().map(ToString::to_string))
            .finish()
    }
}

/// One event Discord dispatched: its name, its sequence number and its data.
///
/// The data is the JSON Discord wrote, as it wrote it. It holds whatever
/// the event carries, an interaction's token among it, so `Debug` shows its
/// length and never what it says.
#[derive(Clone, PartialEq, Eq)]
pub struct Dispatch {
    name: String,
    sequence: Option<u64>,
    data: String,
}

impl Dispatch {
    /// The event's name, such as `READY` or `INTERACTION_CREATE`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its sequence number, where Discord gave one.
    #[must_use]
    pub const fn sequence(&self) -> Option<u64> {
        self.sequence
    }

    /// Its data, the JSON Discord wrote as `d`, or `null` where it wrote
    /// none.
    #[must_use]
    pub fn data(&self) -> &str {
        &self.data
    }
}

impl fmt::Debug for Dispatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dispatch")
            .field("name", &self.name)
            .field("sequence", &self.sequence)
            .field(
                "data",
                &format_args!(
                    "{} {}",
                    self.data.len(),
                    if self.data.len() == 1 {
                        "byte"
                    } else {
                        "bytes"
                    }
                ),
            )
            .finish()
    }
}

/// What the caller does next, as a session tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Effect {
    /// Open a WebSocket at this address. What it receives goes to
    /// [`Session::received`], and its end to [`Session::closed`].
    Connect(String),
    /// Send this text frame. An identification and a resumption carry the
    /// token, which the frame's `Debug` and `Display` redact.
    Send(SecretText),
    /// Close the WebSocket with this code. The session does not wait to be
    /// told it closed.
    Close(u16),
    /// Discord dispatched this event. `READY` and `RESUMED` say the session
    /// was taken up.
    Dispatch(Dispatch),
    /// The connection was lost, as `cause` says, and the session connects
    /// again once `wait` is over: when [`deadline`](Session::deadline)
    /// names.
    Lost {
        /// Why.
        cause: Lost,
        /// How long the session waits before it connects again.
        wait: Duration,
    },
    /// The session stopped, and reconnecting cannot help.
    Stop(Error),
}

impl Effect {
    /// Every act's name, in the order of the variants: the same in every
    /// language, as the TypeScript package's `act` writes it.
    pub const ACTS: [&str; 6] = ["connect", "send", "close", "dispatch", "lost", "stop"];

    /// What the caller does, in `snake_case`, one of [`ACTS`](Self::ACTS):
    /// a binding names its cases by it, and so has no case for an effect it
    /// does not know.
    #[must_use]
    pub const fn act(&self) -> &'static str {
        match self {
            Self::Connect(_) => "connect",
            Self::Send(_) => "send",
            Self::Close(_) => "close",
            Self::Dispatch(_) => "dispatch",
            Self::Lost { .. } => "lost",
            Self::Stop(_) => "stop",
        }
    }
}

/// Where a session is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// Not started.
    Idle,
    /// Waiting until it connects again.
    Waiting(Timestamp),
    /// Connected, waiting for Discord's greeting until this instant.
    Greeting(Timestamp),
    /// Connected and greeted, beating.
    Open(Beat),
    /// Stopped for good.
    Stopped,
}

/// The beats of one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Beat {
    /// How often.
    every: Duration,
    /// When the next is due.
    next: Timestamp,
    /// Whether Discord acknowledged the last.
    acknowledged: bool,
    /// Whether Discord took the session up on this connection.
    ready: bool,
}

/// One session with Discord's Gateway.
///
/// It holds the token as a [`Secret`], which its `Debug` redacts, and the
/// source of random bytes its waits are spread with.
pub struct Session<R> {
    token: Secret<String>,
    identify: Identify,
    settings: Settings,
    random: R,
    state: State,
    sequence: Option<u64>,
    id: Option<Secret<String>>,
    resume: Option<Url>,
    resuming: bool,
    failures: u32,
    sent: VecDeque<Timestamp>,
}

impl<R: Random> Session<R> {
    /// A session for the bot whose token is `token`, identifying as
    /// `identify` says, spreading its waits with draws from `random`.
    #[must_use]
    pub fn new(token: Secret<String>, identify: Identify, settings: Settings, random: R) -> Self {
        Self {
            token,
            identify,
            settings,
            random,
            state: State::Idle,
            sequence: None,
            id: None,
            resume: None,
            resuming: false,
            failures: 0,
            sent: VecDeque::new(),
        }
    }

    /// A session that takes up `resumable`, as another process left it:
    /// its first connection opens where Discord said to resume, where that
    /// is under the session's domains, and resumes rather than identifying.
    /// Where Discord will not have it, it identifies afresh, as any session
    /// does whose resumption Discord refuses.
    #[must_use]
    pub fn resume_from(
        token: Secret<String>,
        identify: Identify,
        settings: Settings,
        random: R,
        resumable: Resumable,
    ) -> Self {
        let resume = resumable.url.filter(|url| under(url, &settings.domains));
        Self {
            sequence: Some(resumable.sequence),
            id: Some(resumable.id),
            resume,
            resuming: true,
            ..Self::new(token, identify, settings, random)
        }
    }

    /// Starts the session at `now`: connects to the gateway. A session that
    /// started already does nothing more.
    pub fn start(&mut self, now: Timestamp) -> Vec<Effect> {
        if self.state != State::Idle {
            return Vec::new();
        }
        self.connect(now)
    }

    /// Where the next connection opens: where Discord said to resume, while
    /// the session is taken up again there, or the gateway.
    #[must_use]
    pub fn url(&self) -> String {
        match (&self.resume, self.resuming) {
            (Some(resume), true) => queried(resume, self.settings.query.as_deref()),
            _ => self.settings.gateway.clone(),
        }
    }

    /// The last sequence number Discord gave, which a beat and a resumption
    /// carry.
    #[must_use]
    pub const fn sequence(&self) -> Option<u64> {
        self.sequence
    }

    /// The session Discord took up, where it did.
    #[must_use]
    pub const fn session_id(&self) -> Option<&Secret<String>> {
        self.id.as_ref()
    }

    /// What another session needs to take this one up, where Discord took
    /// it up and gave a sequence number, and it was not ended on Discord's
    /// side.
    #[must_use]
    pub fn resumable(&self) -> Option<Resumable> {
        Some(Resumable {
            id: self.id.clone()?,
            sequence: self.sequence?,
            url: self.resume.clone(),
        })
    }

    /// When [`tick`](Self::tick) is next to be called: when the next beat
    /// is due, when the session gives up on a greeting, or when it connects
    /// again. Nothing before it starts and once it stopped.
    #[must_use]
    pub const fn deadline(&self) -> Option<Timestamp> {
        match &self.state {
            State::Waiting(until) | State::Greeting(until) => Some(*until),
            State::Open(beat) => Some(beat.next),
            State::Idle | State::Stopped => None,
        }
    }

    /// What to do with the text `frame` the connection received at `now`.
    ///
    /// A frame that comes while no connection is open is the last
    /// connection's, and is not read.
    ///
    /// # Errors
    ///
    /// Where the frame is not JSON, is larger or deeper than the session's
    /// [`Limits`], names a member twice, or is not written as Discord writes
    /// one. The session is then as it was.
    pub fn received(&mut self, now: Timestamp, frame: &str) -> Result<Vec<Effect>, Error> {
        if !self.connected() {
            return Ok(Vec::new());
        }
        let document = parse_frame::<Reason, _, _>(frame, self.settings.limits)?;
        let root = document.root();
        let op = match member(&root, "op") {
            Some(node) => node.as_u64(),
            None => None,
        }
        .ok_or_else(|| Error::new(Reason::Malformed).at(0))?;
        let sequence = optional(&root, "s", Node::as_u64)?;
        let name = optional(&root, "t", Node::as_str)?;
        let data = member(&root, "d");
        if op == DISPATCH && name.is_none() {
            return Err(Error::new(Reason::Malformed).at(0));
        }
        if let Some(sequence) = sequence {
            self.sequence = Some(sequence);
        }
        Ok(match op {
            HELLO => self.hello(now, data.as_ref()),
            HEARTBEAT => vec![self.beat(now)],
            HEARTBEAT_ACK => {
                if let State::Open(beat) = &mut self.state {
                    beat.acknowledged = true;
                }
                Vec::new()
            }
            RECONNECT => {
                self.reconnect(now, true, Some(RESUMING_CLOSE), Duration::ZERO, Lost::Asked)
            }
            INVALID_SESSION => {
                let resumable = data.is_some_and(|node| node.value() == Value::Bool(true));
                if resumable && self.id.is_some() {
                    self.reconnect(
                        now,
                        true,
                        Some(RESUMING_CLOSE),
                        Duration::ZERO,
                        Lost::Invalid,
                    )
                } else {
                    let afresh = AFRESH_FROM.saturating_add(
                        draw(&self.random)
                            .map_or(AFRESH_SPREAD, |drawn| share(AFRESH_SPREAD, drawn)),
                    );
                    self.reconnect(now, false, Some(ENDING_CLOSE), afresh, Lost::Invalid)
                }
            }
            DISPATCH => self.dispatched(name.unwrap_or_default(), sequence, data.as_ref()),
            _ => Vec::new(),
        })
    }

    /// What to do now that the connection closed with `code`, or was lost
    /// or never opened with none: stop where reconnecting cannot help,
    /// start the session afresh where it cannot be taken up again, and
    /// otherwise take it up again, each after a wait.
    ///
    /// The end of a connection the session closed itself, or of one while
    /// none is open, changes nothing.
    pub fn closed(&mut self, now: Timestamp, code: Option<u16>) -> Vec<Effect> {
        if !self.connected() {
            return Vec::new();
        }
        match code {
            Some(code) if FATAL.contains(&code) => {
                self.state = State::Stopped;
                vec![Effect::Stop(Error::closed(code))]
            }
            Some(code) if UNRESUMABLE.contains(&code) => {
                self.reconnect(now, false, None, Duration::ZERO, Lost::Closed(Some(code)))
            }
            _ => self.reconnect(now, true, None, Duration::ZERO, Lost::Closed(code)),
        }
    }

    /// What to do now that the time is `now`: beat where a beat is due, or
    /// reconnect where Discord did not acknowledge the last one or did not
    /// greet the connection in time, and connect where the wait before
    /// connecting is over.
    pub fn tick(&mut self, now: Timestamp) -> Vec<Effect> {
        match self.state.clone() {
            State::Waiting(until) if until <= now => self.connect(now),
            State::Greeting(until) if until <= now => self.reconnect(
                now,
                true,
                Some(RESUMING_CLOSE),
                Duration::ZERO,
                Lost::Ungreeted,
            ),
            State::Open(beat) if beat.next <= now => {
                if !beat.acknowledged {
                    return self.reconnect(
                        now,
                        true,
                        Some(RESUMING_CLOSE),
                        Duration::ZERO,
                        Lost::Unacknowledged,
                    );
                }
                self.state = State::Open(Beat {
                    next: later(now, beat.every),
                    acknowledged: false,
                    ..beat
                });
                vec![self.beat(now)]
            }
            _ => Vec::new(),
        }
    }

    /// Sends `data`, a JSON value, as the payload of opcode `op`, such as a
    /// presence update (`3`) or a request for a guild's members (`8`).
    ///
    /// A connection may send [`MOST_SENT`] frames in [`RATE_WINDOW`], and
    /// the session holds back room in each window for the beats it sends
    /// itself, so a caller that sends as fast as it can never costs the
    /// connection a beat.
    ///
    /// # Errors
    ///
    /// [`Reason::NotReady`] before Discord took the session up on this
    /// connection; [`Reason::Reserved`] for a heartbeat, an identification or
    /// a resumption, which the session sends itself; [`Reason::Payload`]
    /// where `data` is not JSON; [`Reason::Oversized`] where the frame would
    /// be longer than [`MOST_PAYLOAD_BYTES`]; and [`Reason::Limited`], with
    /// how long until one more may go, where it would pass the rate limit.
    pub fn send(&mut self, now: Timestamp, op: u8, data: &str) -> Result<Vec<Effect>, Error> {
        let State::Open(beat) = &self.state else {
            return Err(Error::new(Reason::NotReady));
        };
        if !beat.ready {
            return Err(Error::new(Reason::NotReady));
        }
        if [HEARTBEAT, IDENTIFY, RESUME].contains(&u64::from(op)) {
            return Err(Error::new(Reason::Reserved));
        }
        let limits = JsonLimits::default()
            .bytes(MOST_PAYLOAD_BYTES)
            .depth(self.settings.limits.most_depth());
        let document =
            parse(data, &Options::new().limits(limits)).map_err(|error| match error.reason() {
                Kind::TooLarge { .. } => Error::new(Reason::Oversized),
                _ => Error::new(Reason::Payload).at(error.at()),
            })?;
        let written = format!("{{\"op\":{op},\"d\":{}}}", document.text().trim());
        if written.len() > MOST_PAYLOAD_BYTES {
            return Err(Error::new(Reason::Oversized));
        }
        let reserved = held_for_beats(beat.every);
        self.forget_sent(now);
        if self.sent.len().saturating_add(reserved) >= MOST_SENT {
            let opened = self
                .sent
                .get(
                    self.sent
                        .len()
                        .saturating_sub(MOST_SENT.saturating_sub(reserved)),
                )
                .copied()
                .unwrap_or(now);
            let free = later(opened, RATE_WINDOW);
            let wait = free.duration_since(now).unsigned_abs();
            return Err(Error::limited(wait));
        }
        Ok(vec![self.sending(now, SecretText::plain(written))])
    }

    /// Ends the session: closes the connection where one is open, with the
    /// code that ends the session on Discord's side too, so it is not
    /// [`resumable`](Self::resumable) any more.
    pub fn stop(&mut self) -> Vec<Effect> {
        let open = self.connected();
        self.state = State::Stopped;
        self.id = None;
        self.sequence = None;
        self.resume = None;
        if open {
            vec![Effect::Close(ENDING_CLOSE)]
        } else {
            Vec::new()
        }
    }

    /// Stops the session here and keeps it on Discord's side, for another
    /// to take up from what [`resumable`](Self::resumable) answers: closes
    /// the connection where one is open, with the code that keeps the
    /// session, and does nothing more.
    pub fn suspend(&mut self) -> Vec<Effect> {
        let open = self.connected();
        self.state = State::Stopped;
        if open {
            vec![Effect::Close(RESUMING_CLOSE)]
        } else {
            Vec::new()
        }
    }

    /// Whether a connection is open, greeted or not.
    const fn connected(&self) -> bool {
        matches!(self.state, State::Greeting(_) | State::Open(_))
    }

    /// Opens a connection where the session is to, at `now`, to be greeted
    /// within the bound its settings name.
    fn connect(&mut self, now: Timestamp) -> Vec<Effect> {
        self.state = State::Greeting(later(now, self.settings.hello));
        self.sent.clear();
        vec![Effect::Connect(self.url())]
    }

    /// Discord's greeting, which names how often to beat: the first beat
    /// at a share of the interval, so bots that connected together do not
    /// all beat together, and the session named or taken up again.
    fn hello(&mut self, now: Timestamp, data: Option<&Node<'_>>) -> Vec<Effect> {
        let every = data
            .and_then(|data| member(data, "heartbeat_interval"))
            .and_then(|node| node.as_u64())
            .filter(|millis| *millis > 0)
            .map_or(BEAT, Duration::from_millis)
            .max(SHORTEST_BEAT);
        let first = draw(&self.random).map_or(every, |drawn| share(every, drawn));
        self.state = State::Open(Beat {
            every,
            next: later(now, first),
            acknowledged: true,
            ready: false,
        });
        let introduced = self.introduced();
        vec![self.sending(now, introduced)]
    }

    /// The frame that names the session: a resumption, where the session is
    /// taken up again and Discord gave it what that needs, or else an
    /// identification, which starts a session afresh.
    ///
    /// The token in it is derived from the session's, so a token bound to
    /// hosts is bound in the frame too, and whatever writes the frame to a
    /// socket can ask it where it may go.
    fn introduced(&mut self) -> SecretText {
        let resuming = std::mem::take(&mut self.resuming);
        if let (true, Some(session), Some(sequence)) = (resuming, &self.id, self.sequence) {
            return SecretText::plain(format!("{{\"op\":{RESUME},\"d\":{{\"token\":"))
                .and_secret(
                    self.token
                        .derived(quoted_secret(self.token.expose()).as_str()),
                )
                .and(",\"session_id\":")
                .and_secret(Secret::new(quoted_secret(session.expose()).as_str()))
                .and(format!(",\"seq\":{sequence}}}}}"));
        }
        self.id = None;
        self.sequence = None;
        self.resume = None;
        let identify = &self.identify;
        let shard = identify
            .shard
            .map(|[id, count]| format!(",\"shard\":[{id},{count}]"))
            .unwrap_or_default();
        SecretText::plain(format!("{{\"op\":{IDENTIFY},\"d\":{{\"token\":"))
            .and_secret(self.token.derived(quoted_secret(self.token.expose()).as_str()))
            .and(format!(
                ",\"intents\":{},\"properties\":{{\"os\":{},\"browser\":{},\"device\":{}}}{shard}}}}}",
                identify.intents,
                quoted(&identify.os),
                quoted(&identify.browser),
                quoted(&identify.device),
            ))
    }

    /// An event Discord dispatched, read where it takes the session up.
    fn dispatched(
        &mut self,
        name: &str,
        sequence: Option<u64>,
        data: Option<&Node<'_>>,
    ) -> Vec<Effect> {
        if name == "READY" || name == "RESUMED" {
            if name == "READY" {
                self.id = data
                    .and_then(|data| member(data, "session_id"))
                    .and_then(|node| node.as_str())
                    .map(Secret::new);
                self.resume = data
                    .and_then(|data| member(data, "resume_gateway_url"))
                    .and_then(|node| node.as_str())
                    .and_then(|url| wss(url).ok())
                    .filter(|url| under(url, &self.settings.domains));
            }
            if let State::Open(beat) = &mut self.state {
                beat.ready = true;
            }
            self.failures = 0;
        }
        vec![Effect::Dispatch(Dispatch {
            name: name.to_owned(),
            sequence,
            data: data.map_or_else(|| "null".to_owned(), |node| node.raw().to_owned()),
        })]
    }

    /// The beat, carrying the last sequence number Discord gave.
    fn beat(&mut self, now: Timestamp) -> Effect {
        let sequence = self
            .sequence
            .map_or_else(|| "null".to_owned(), |sequence| sequence.to_string());
        self.sending(
            now,
            SecretText::plain(format!("{{\"op\":{HEARTBEAT},\"d\":{sequence}}}")),
        )
    }

    /// Sends `frame`, counting it against the rate limit.
    fn sending(&mut self, now: Timestamp, frame: SecretText) -> Effect {
        self.forget_sent(now);
        if self.sent.len() >= MOST_SENT {
            self.sent.pop_front();
        }
        self.sent.push_back(now);
        Effect::Send(frame)
    }

    /// Forgets the frames sent longer ago than the rate limit's window.
    fn forget_sent(&mut self, now: Timestamp) {
        while self
            .sent
            .front()
            .is_some_and(|sent| later(*sent, RATE_WINDOW) <= now)
        {
            self.sent.pop_front();
        }
    }

    /// Closes the connection with `close` where it is the session's to
    /// close, and connects again after a wait of at least `floor`: taking
    /// the session up again where `resume` and Discord gave it one, and
    /// afresh otherwise. The caller is told the connection was lost for
    /// `cause`, and how long the session waits.
    fn reconnect(
        &mut self,
        now: Timestamp,
        resume: bool,
        close: Option<u16>,
        floor: Duration,
        cause: Lost,
    ) -> Vec<Effect> {
        // First, as it draws: a source of random bytes that never answers, as
        // one a host ends the work of does not, leaves the session as it was.
        let wait = self.waited(floor);
        self.resuming = resume && self.id.is_some();
        if !self.resuming {
            self.id = None;
            self.sequence = None;
            self.resume = None;
        }
        self.state = State::Waiting(later(now, wait));
        close
            .map(Effect::Close)
            .into_iter()
            .chain([Effect::Lost { cause, wait }])
            .collect()
    }
}

impl<R> fmt::Debug for Session<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("token", &self.token)
            .field("identify", &self.identify)
            .field("state", &self.state)
            .field("sequence", &self.sequence)
            .field("id", &self.id)
            .field("resuming", &self.resuming)
            .field("failures", &self.failures)
            .finish_non_exhaustive()
    }
}

/// The frames a window holds back for the beats of a connection that beats
/// `every`: as many as fall in the window, one for a beat Discord asks for,
/// and one for the identification or resumption.
fn held_for_beats(every: Duration) -> usize {
    let beats = RATE_WINDOW
        .as_millis()
        .checked_div(every.as_millis())
        .unwrap_or_default();
    usize::try_from(beats)
        .unwrap_or(MOST_SENT)
        .saturating_add(2)
        .min(MOST_SENT)
}

#[cfg(test)]
mod tests;
