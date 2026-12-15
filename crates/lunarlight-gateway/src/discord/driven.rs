//! A Discord session carried over sockets, waiting by the caller's
//! clock.

use std::convert::Infallible;
use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_rand::Random;
use lunarlight_socket::WebSockets;

use super::{Dispatch, Effect, RESUMING_CLOSE, Resumable, Session};
use crate::driven::{Carried, Driver, Platform, Step, Turn};
use crate::error::Error;
use crate::lost::Lost;

/// What a driven session hands its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// Discord dispatched this event.
    Dispatch(Dispatch),
    /// The connection was lost, or could not be opened, as `cause` says,
    /// and the session connects again once `wait` is over. A caller that
    /// checks whether the bot can reach Discord at all takes the first as
    /// its answer; one that serves on reports it and goes on.
    Lost {
        /// Why.
        cause: Lost,
        /// How long the session waits before it connects again.
        wait: Duration,
    },
    /// A frame was not read, as the error says, and the session is as it
    /// was: a binary frame, which Discord in JSON sends none of, is not
    /// JSON either.
    Unreadable(Error),
}

/// A [`Session`] carried over the sockets a [`WebSockets`] opens, every
/// wait by the caller's [`Clock`] and [`Timer`].
///
/// [`next`](Self::next) carries out what the session asks, in its order,
/// hands each frame received to it, ticks it when its deadline comes, and
/// answers with the next event for the caller. A socket that cannot be
/// opened, breaks off or closes is told to the session as a lost connection,
/// and the session waits and connects again as it says. A socket that says
/// nothing for its [`silence`](Self::silence) is pinged, and is taken as lost
/// where it says nothing for as long again. Each socket reads no frame
/// longer than the session's limits.
///
/// Nothing is spawned and no runtime is named, so a driven session runs in a
/// threaded server, in a Worker's Durable Object and in a test on fake time
/// alike. A wait for the next frame is given up on without loss, so
/// `next` may be raced against a caller's own work; given up on while it
/// opens a socket or sends a frame, the next call does that again.
pub struct Driven<R, W, C, T> {
    driver: Driver<Session<R>, W, C, T>,
}

impl<R: Random, W: WebSockets, C: Clock, T: Timer> Driven<R, W, C, T> {
    /// `session`, carried over sockets `sockets` opens, waiting by `clock`
    /// and `timer`, and pinging a socket silent for
    /// [`SILENCE`](crate::SILENCE). It starts on the first
    /// [`next`](Self::next).
    #[must_use]
    pub const fn new(session: Session<R>, sockets: W, clock: C, timer: T) -> Self {
        Self {
            driver: Driver::new(session, sockets, clock, timer),
        }
    }

    /// The same, pinging a socket that said nothing for `silence`, and
    /// giving it up after as long again. A zero `silence` pings no socket,
    /// and leaves one that died without a word to the session's own
    /// deadlines.
    #[must_use]
    pub fn silence(self, silence: Duration) -> Self {
        Self {
            driver: self.driver.silence(silence),
        }
    }

    /// The session, as it stands.
    #[must_use]
    pub const fn session(&self) -> &Session<R> {
        &self.driver.session
    }

    /// The next event, once it comes.
    ///
    /// # Errors
    ///
    /// Where the session stopped, and reconnecting cannot help; it is
    /// answered so from then on.
    pub async fn next(&mut self) -> Result<Event, Error> {
        // A Discord session asks nothing but over its socket.
        let Turn::Event(answer) = self.driver.next().await;
        answer
    }

    /// Sends `data`, a JSON value, as the payload of opcode `op`, as
    /// [`Session::send`] says, over the socket the session holds.
    ///
    /// # Errors
    ///
    /// As [`Session::send`] refuses it, and
    /// [`Reason::NotReady`](crate::Reason::NotReady) where the socket broke
    /// off as it was sent, which the session is told.
    pub async fn send(&mut self, op: u8, data: &str) -> Result<(), Error> {
        let now = self.driver.clock.now();
        // The session sends only over a connection open, which the driver
        // holds until it is lost; and one lost as the frame went is gone.
        let effects = self.driver.session.send(now, op, data)?;
        self.driver.carried(effects).await
    }

    /// Stops here and keeps the session on Discord's side: closes the
    /// socket with the code that keeps it, and answers with what another
    /// session takes it up from, where Discord took it up.
    pub async fn suspend(mut self) -> Option<Resumable> {
        let resumable = self.driver.session.resumable();
        let effects = self.driver.session.suspend();
        self.driver.carry_all(effects).await;
        resumable
    }

    /// Ends the session, on Discord's side too: closes the socket with the
    /// code that ends it.
    pub async fn stop(self) {
        self.driver.stop().await;
    }
}

impl<R, W, C, T> fmt::Debug for Driven<R, W, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.driver.fmt(f)
    }
}

/// A Discord session holds one socket at a time, so it names none, and
/// closes one taken as lost with the code that keeps the session on
/// Discord's side.
impl<R> Platform for Session<R> {
    type Key = ();
    type Effect = Effect;
    type Event = Event;
    type Ask = Infallible;

    const LOST: u16 = RESUMING_CLOSE;

    fn step(effect: Effect) -> Step<(), Event, Infallible> {
        match effect {
            Effect::Connect(url) => Step::Connect((), url.into()),
            Effect::Send(frame) => Step::Send((), frame),
            Effect::Close(code) => Step::Close((), code),
            Effect::Dispatch(dispatch) => Step::Event(Event::Dispatch(dispatch)),
            Effect::Lost { cause, wait } => Step::Event(Event::Lost { cause, wait }),
            Effect::Stop(error) => Step::Stop(error),
        }
    }

    fn unreadable(error: Error) -> Event {
        Event::Unreadable(error)
    }
}

impl<R: Random> Carried for Session<R> {
    fn start(&mut self, now: Timestamp) -> Vec<Effect> {
        Self::start(self, now)
    }

    fn deadline(&self) -> Option<Timestamp> {
        Self::deadline(self)
    }

    fn tick(&mut self, now: Timestamp) -> Vec<Effect> {
        Self::tick(self, now)
    }

    fn received(&mut self, now: Timestamp, (): (), frame: &str) -> Result<Vec<Effect>, Error> {
        Self::received(self, now, frame)
    }

    fn closed(&mut self, now: Timestamp, (): (), lost: Lost) -> Vec<Effect> {
        let mut effects = Self::closed(self, now, lost.code());
        for effect in &mut effects {
            if let Effect::Lost { cause, .. } = effect {
                cause.clone_from(&lost);
            }
        }
        effects
    }

    fn stop(&mut self) -> Vec<Effect> {
        Self::stop(self)
    }

    fn most_bytes(&self) -> usize {
        self.settings.limits.most_bytes()
    }
}

#[cfg(test)]
mod tests;
