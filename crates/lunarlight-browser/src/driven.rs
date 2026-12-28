//! A run carried over the WebSocket a `WebSockets` opens, every wait by
//! the caller's clock and timer.

use std::collections::VecDeque;
use std::fmt;

use lunarlight_clock::{Clock, Timer, wait_until};
use lunarlight_http::HttpError;
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket as _, WebSockets};

use crate::page::Page;
use crate::shots::{Effect, Failed, Shots, Unprepared};

/// The close code a run ends its connection with: all is done.
pub const CLOSE: u16 = 1000;

/// What a driven run hands its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// A step before the pages was not carried out, so no page is shot.
    Unprepared(Unprepared),
    /// A page was shot.
    Page(Page),
    /// A page was not shot.
    Failed(Failed),
}

/// A [`Shots`] carried over the WebSocket `sockets` opens at the browser's
/// endpoint, waiting by `clock` and `timer`.
///
/// It opens the socket on the first [`next`](Self::next), told to read no
/// message longer than the plan's frames may be, sends each frame the run
/// asks for, hands it every text frame, ticks it when its deadline comes,
/// and closes the socket once the run is over. A socket that cannot be
/// opened, closes or breaks off ends the run, each page left failing as
/// closed, and [`lost`](Self::lost) says what the socket came to.
///
/// Nothing is spawned and no runtime is named. The endpoint is whatever
/// the caller hands over, and the only address a driven run connects to:
/// the pages are loaded by the browser, never from here.
pub struct Driven<W, C, T> {
    shots: Shots,
    sockets: W,
    clock: C,
    timer: T,
    endpoint: Option<SecretText>,
    cleartext: bool,
    socket: Option<Box<dyn DynWebSocket>>,
    effects: VecDeque<Effect>,
    lost: Option<HttpError>,
}

impl<W, C, T> Driven<W, C, T> {
    /// `shots`, carried over the socket `sockets` opens at `endpoint`, the
    /// browser's WebSocket address, which holds the id that lets anyone
    /// who has it drive the browser, and is kept as a secret is.
    pub fn new(
        shots: Shots,
        endpoint: impl Into<SecretText>,
        sockets: W,
        clock: C,
        timer: T,
    ) -> Self {
        Self {
            shots,
            sockets,
            clock,
            timer,
            endpoint: Some(endpoint.into()),
            cleartext: false,
            socket: None,
            effects: VecDeque::new(),
            lost: None,
        }
    }

    /// The same run, whose endpoint may be a `ws:` address that holds a
    /// secret: for a browser on this machine, whose endpoint is one, and
    /// a network nobody else is on.
    #[must_use]
    pub fn cleartext_allowed(self) -> Self {
        Self {
            cleartext: true,
            ..self
        }
    }

    /// What the socket came to, where it could not be opened or broke
    /// off. None for a run that goes on or ended as it should, and for a
    /// socket the browser closed.
    #[must_use]
    pub const fn lost(&self) -> Option<&HttpError> {
        self.lost.as_ref()
    }
}

impl<W, C, T> Driven<W, C, T>
where
    W: WebSockets,
    C: Clock,
    T: Timer,
{
    /// The next page, shot or failed, or before them the step that was not
    /// carried out; or none once the run is over, and
    /// ever after.
    pub async fn next(&mut self) -> Option<Event> {
        loop {
            if let Some(effect) = self.effects.pop_front() {
                match effect {
                    Effect::Send(frame) => self.send(frame.into_string()).await,
                    Effect::Unprepared(step) => return Some(Event::Unprepared(step)),
                    Effect::Page(page) => return Some(Event::Page(page)),
                    Effect::Failed(failed) => return Some(Event::Failed(failed)),
                    Effect::Done => self.end().await,
                    // The loop waits by the run's deadline itself.
                    Effect::Wait(_) => {}
                }
                continue;
            }
            if let Some(endpoint) = self.endpoint.take() {
                self.open(endpoint).await;
                continue;
            }
            // With its endpoint taken and no socket left, the run is over.
            let socket = self.socket.as_mut()?;
            let time = wait_until(self.shots.deadline(), &self.clock, &self.timer);
            let raced = first(socket.receive(), time).await;
            let now = self.clock.now();
            match raced {
                Raced::One(Ok(Received::Text(text))) => {
                    self.effects.extend(self.shots.received(now, &text));
                }
                Raced::One(Ok(Received::Closed(_))) => self.broke(None),
                Raced::One(Err(error)) => self.broke(Some(error)),
                // A ping, a pong or bytes, which neither protocol says
                // anything by, or the deadline.
                Raced::One(Ok(_)) | Raced::Other(()) => {}
            }
            // The run is told the time whichever came first, so a browser
            // that never stops talking does not hold its deadline off.
            self.effects.extend(self.shots.tick(now));
        }
    }

    /// The socket opened, and the run started; or the run ended where it
    /// could not be.
    async fn open(&mut self, endpoint: SecretText) {
        let mut handshake = Handshake::new(endpoint).at_most(self.shots.most_bytes());
        if self.cleartext {
            handshake = handshake.cleartext_allowed();
        }
        match self.sockets.open(handshake).await {
            Ok(socket) => {
                self.socket = Some(socket);
                let now = self.clock.now();
                self.effects.extend(self.shots.start(now));
            }
            Err(error) => self.broke(Some(error)),
        }
    }

    /// `frame` sent, where there is a socket to send it over.
    async fn send(&mut self, frame: String) {
        let Some(socket) = self.socket.as_mut() else {
            return;
        };
        if let Err(error) = socket.send(SecretText::plain(frame)).await {
            self.broke(Some(error));
        }
    }

    /// The socket closed and let go of, which leaves the run nothing to
    /// wait for.
    async fn end(&mut self) {
        if let Some(mut socket) = self.socket.take() {
            socket.close(CLOSE).await;
        }
    }

    /// The connection ended, as `error` says where it broke: the run is
    /// told, and what it sends from here on goes nowhere.
    fn broke(&mut self, error: Option<HttpError>) {
        // With no socket, what is still to be sent goes nowhere.
        self.socket = None;
        self.lost = self.lost.take().or(error);
        self.effects.extend(self.shots.closed());
    }
}

impl<W, C, T> fmt::Debug for Driven<W, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Driven")
            .field("shots", &self.shots)
            .field("connected", &self.socket.is_some())
            .field("lost", &self.lost)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
