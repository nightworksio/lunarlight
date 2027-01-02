//! Sockets that answer what a test scripted.

use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Handshake, Received, SocketError, WebSocket, WebSockets};

use crate::StoppedTimer;
use crate::awaited::awaited;
use crate::held::Held;
use crate::script::ScriptError;
use crate::talk::{Arrival, Attempt, Opener, Shared, Shown, Steps, failed, strayed};

/// What a scripted WebSocket does next.
#[derive(Debug)]
enum Step {
    /// One receive's answer, arriving as it says.
    Receive(Received, Arrival),
    /// Nothing, ever.
    Silence,
    /// A text message of exactly this text, its secrets as their values.
    Expect(String),
    /// A binary message of exactly these bytes.
    ExpectBinary(Vec<u8>),
    /// A ping, answered so.
    Ping(bool),
    /// The next receive or send fails so.
    Break(UnansweredKind),
}

impl Shown for Step {
    fn shown(&self) -> String {
        match self {
            Self::Receive(received, _) => format!("S: {received:?}"),
            Self::Silence => "silence".to_owned(),
            Self::Expect(text) => format!("a message of {text}"),
            Self::ExpectBinary(bytes) if bytes.len() == 1 => {
                "a binary message of 1 byte".to_owned()
            }
            Self::ExpectBinary(bytes) => format!("a binary message of {} bytes", bytes.len()),
            Self::Ping(_) => "a ping".to_owned(),
            Self::Break(unanswered) => format!("a socket that is {}", unanswered.name()),
        }
    }

    fn ends(&self) -> bool {
        matches!(self, Self::Silence | Self::Receive(Received::Closed(_), _))
    }
}

/// A [`WebSocket`] that answers as a test scripted, in order, and keeps what
/// was sent over it.
///
/// The script is the other side: what each receive is answered with
/// ([`receives`](Self::receives)), the messages it expects
/// ([`expects`](Self::expects), [`expects_binary`](Self::expects_binary)),
/// and the pings it is sent ([`pings`](Self::pings)). It can answer late
/// ([`receives_at`](Self::receives_at)), say nothing
/// ([`silent`](Self::silent)) or break off ([`breaks`](Self::breaks)). A
/// receive the script has no answer for, or a message it did not expect,
/// fails the code under test and is kept, for [`ScriptedWebSockets::finish`];
/// a receive while the script waits for a message or a ping waits with it.
/// A receive waiting for an answer may be given up on: the next one is
/// answered with what it would have been. After a close the other side
/// sent, every receive is that close.
pub struct ScriptedWebSocket {
    steps: Arc<Held<Steps<Step>>>,
    log: Shared,
    place: SecretText,
}

impl Default for ScriptedWebSocket {
    fn default() -> Self {
        Self {
            steps: Arc::default(),
            log: Arc::default(),
            place: SecretText::plain("a scripted socket"),
        }
    }
}

impl ScriptedWebSocket {
    fn then(self, step: Step) -> Self {
        self.steps.lock().left.push_back(step);
        self
    }

    /// The socket, whose next receive is answered with `received`, at once.
    #[must_use]
    pub fn receives(self, received: Received) -> Self {
        self.then(Step::Receive(received, Arrival::Now))
    }

    /// The socket, whose next receive is answered with `received` once
    /// `timer`'s clock has run `at` since it began.
    #[must_use]
    pub fn receives_at(self, received: Received, at: Duration, timer: &StoppedTimer) -> Self {
        self.then(Step::Receive(received, Arrival::At(at, timer.clone())))
    }

    /// The socket, whose other side next says nothing, ever.
    #[must_use]
    pub fn silent(self) -> Self {
        self.then(Step::Silence)
    }

    /// The socket, over which the text message `text` is sent next, exactly,
    /// its secrets compared as their values.
    #[must_use]
    pub fn expects(self, text: &str) -> Self {
        self.then(Step::Expect(text.to_owned()))
    }

    /// The socket, over which the binary message `bytes` is sent next.
    #[must_use]
    pub fn expects_binary(self, bytes: impl Into<Vec<u8>>) -> Self {
        self.then(Step::ExpectBinary(bytes.into()))
    }

    /// The socket, which is pinged next, and answers whether it could ping.
    #[must_use]
    pub fn pings(self, answered: bool) -> Self {
        self.then(Step::Ping(answered))
    }

    /// The socket, whose next receive or send fails as `unanswered` says.
    #[must_use]
    pub fn breaks(self, unanswered: UnansweredKind) -> Self {
        self.then(Step::Break(unanswered))
    }

    fn note(&self, line: String) {
        self.log.lock().transcript.push(line);
    }

    /// `step`, where it is the one the script has next, taken; or why not.
    fn sent(&self, asked: &str, step: impl Fn(&Step) -> Option<bool>) -> Result<bool, SocketError> {
        self.note(asked.to_owned());
        let mut steps = self.steps.lock();
        if let Some(Step::Break(unanswered)) = steps.left.front() {
            let unanswered = *unanswered;
            steps.left.pop_front();
            return Err(failed(unanswered, &self.place, "the test says so"));
        }
        if let Some(answered) = steps.left.front().and_then(step) {
            steps.left.pop_front();
            return Ok(answered);
        }
        drop(steps);
        Err(strayed(&self.steps, &self.log, &self.place, asked))
    }

    /// What arrives next, once it has.
    ///
    /// While the script's next step is what the code under test sends, the
    /// other side waits for it and sends nothing, so a receive waits too: a
    /// client that always has a receive out, as one that judges silence by
    /// its own clock has, is given up on and asked again once it has sent.
    async fn arrived(&mut self) -> Result<Received, SocketError> {
        let arrival = {
            let mut steps = self.steps.lock();
            match steps.left.front() {
                Some(Step::Receive(_, arrival)) => arrival.clone(),
                Some(Step::Silence) => {
                    steps.ended = true;
                    Arrival::Never
                }
                Some(Step::Expect(_) | Step::ExpectBinary(_) | Step::Ping(_)) => Arrival::Never,
                Some(Step::Break(_)) | None => Arrival::Now,
            }
        };
        arrival.come().await;
        let mut steps = self.steps.lock();
        match steps.left.front() {
            Some(Step::Receive(Received::Closed(code), _)) => {
                let code = *code;
                steps.ended = true;
                Ok(Received::Closed(code))
            }
            Some(Step::Receive(received, _)) => {
                let received = received.clone();
                steps.left.pop_front();
                Ok(received)
            }
            Some(Step::Break(unanswered)) => {
                let unanswered = *unanswered;
                steps.left.pop_front();
                Err(failed(unanswered, &self.place, "the test says so"))
            }
            Some(Step::Silence | Step::Expect(_) | Step::ExpectBinary(_) | Step::Ping(_))
            | None => {
                drop(steps);
                Err(strayed(&self.steps, &self.log, &self.place, "a receive"))
            }
        }
    }
}

impl WebSocket for ScriptedWebSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), SocketError> {
        let asked = format!("T: {}", text.redacted());
        let expected = |step: &Step| match step {
            Step::Expect(expected) => (*expected == *text.expose()).then_some(true),
            _ => None,
        };
        awaited(|| self.sent(&asked, expected)).await.map(drop)
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), SocketError> {
        let asked = match bytes.len() {
            1 => "B: 1 byte".to_owned(),
            length => format!("B: {length} bytes"),
        };
        let expected = |step: &Step| match step {
            Step::ExpectBinary(expected) => (*expected == bytes).then_some(true),
            _ => None,
        };
        awaited(|| self.sent(&asked, expected)).await.map(drop)
    }

    async fn receive(&mut self) -> Result<Received, SocketError> {
        self.arrived().await
    }

    async fn ping(&mut self) -> Result<bool, SocketError> {
        let pinged = |step: &Step| match step {
            Step::Ping(answered) => Some(*answered),
            _ => None,
        };
        awaited(|| self.sent("PING", pinged)).await
    }

    async fn close(&mut self, code: u16) {
        awaited(|| self.note(format!("CLOSE {code}"))).await;
    }
}

/// The place it opened, without the query of its URL, and nothing of what the
/// script holds: an expected message may carry a token.
impl std::fmt::Debug for ScriptedWebSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptedWebSocket")
            .field("place", &self.place.without_credentials())
            .finish_non_exhaustive()
    }
}

/// A [`WebSockets`] that opens the sockets a test scripted, each once, in
/// the order they were scripted for each URL, and keeps every handshake.
///
/// A handshake is matched by its URL, its secrets compared as their values.
/// One that was not scripted is refused, as is one held to no address, and
/// one that would take a bound secret where it may not go, as every adapter
/// refuses it. A URL can be out of reach ([`unreached`](Self::unreached)), fail otherwise
/// ([`failing`](Self::failing)) or never answer ([`silent`](Self::silent)).
/// Its [`transcript`](Self::transcript) holds each opening, `open` and the
/// URL as an error shows it, among what was done over each socket: `T: …`
/// for a text message, `B: n bytes`, `PING` and `CLOSE` with its code.
#[derive(Default)]
pub struct ScriptedWebSockets(Opener<Step, ScriptedWebSocket, Handshake>);

/// How a URL reads in a transcript: as an error shows it, without its
/// credentials and its query.
fn shown(url: &SecretText) -> String {
    format!(
        "open {}",
        SocketError::new(UnansweredKind::Refused, url, "").place()
    )
}

/// How a handshake to `url` is scripted: as it is shown, and by the whole URL,
/// which it is matched by.
fn named(url: &SecretText) -> (String, String) {
    (shown(url), url.expose().to_string())
}

impl ScriptedWebSockets {
    /// The opener, which also answers a handshake to `url` with `socket`.
    #[must_use]
    pub fn opening(self, url: impl Into<SecretText>, socket: ScriptedWebSocket) -> Self {
        let url = url.into();
        let (name, steps) = (named(&url), Arc::clone(&socket.steps));
        let socket = ScriptedWebSocket {
            log: self.0.log(),
            place: url,
            ..socket
        };
        Self(self.0.handing(name, socket, steps))
    }

    /// The opener, which also fails a handshake to `url` as `unanswered`
    /// says.
    #[must_use]
    pub fn failing(self, url: impl Into<SecretText>, unanswered: UnansweredKind) -> Self {
        Self(self.0.failing(named(&url.into()), unanswered))
    }

    /// The opener, which never connects to the host of `url`:
    /// [`UnansweredKind::Unconnected`], at once.
    #[must_use]
    pub fn unreached(self, url: impl Into<SecretText>) -> Self {
        self.failing(url, UnansweredKind::Unconnected)
    }

    /// The opener, which never finishes a handshake to `url`.
    #[must_use]
    pub fn silent(self, url: impl Into<SecretText>) -> Self {
        Self(self.0.silent(named(&url.into())))
    }

    /// Every handshake it was asked for, in order.
    #[must_use]
    pub fn opened(&self) -> Vec<Handshake> {
        self.0.asked()
    }

    /// Every opening, and what was done over each socket, in order, each
    /// secret redacted.
    #[must_use]
    pub fn transcript(&self) -> Vec<String> {
        self.0.transcript()
    }

    /// Whether it was asked each handshake that was scripted and no other,
    /// and each socket was asked what was scripted and no more.
    ///
    /// # Errors
    ///
    /// What was asked and not scripted, and what was scripted and not
    /// asked, without its secrets.
    pub fn finish(&self) -> Result<(), ScriptError> {
        self.0.finish()
    }
}

impl WebSockets for ScriptedWebSockets {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, SocketError> {
        let url = handshake.url.clone();
        let (shown, known) = named(&url);
        let attempt = Attempt {
            shown,
            known,
            unheld: handshake.addresses.as_ref().is_some_and(Vec::is_empty),
            misdirected: handshake
                .misdirected()
                .map(|refused| SocketError::misdirecting(&url, refused)),
            place: url,
            asked: handshake,
        };
        let none = "the test scripted no such socket";
        Ok(Box::new(self.0.open(attempt, none).await?))
    }
}

/// What it was told and asked, and nothing of what that holds.
impl std::fmt::Debug for ScriptedWebSockets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptedWebSockets")
            .field("transcript", &self.transcript())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
