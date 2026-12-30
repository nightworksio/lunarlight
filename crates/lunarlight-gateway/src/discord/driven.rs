//! A Discord session carried over sockets, waiting by the caller's
//! clock.

use std::convert::Infallible;
use std::fmt;
use std::future::{Future, ready};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_rand::Random;
use lunarlight_socket::WebSockets;

use super::{Dispatch, Effect, RESUMING_CLOSE, Resumable, Session};
use crate::driven::{Carried, Driver, Flow, Platform, Step, Turn};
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

/// What a bot does with what its driven session hands it, as
/// [`Driven::serve`] hands each over, and whether the session is served on
/// after it.
///
/// A bot implements [`dispatched`](Self::dispatched), and the rest where it
/// minds them: a lost connection and a frame that was not read are served
/// on from unless it says otherwise, and the session's place is kept
/// nowhere unless [`resumable`](Self::resumable) keeps it.
///
/// Every future is `Send`, as a port's is, so the bot runs on a threaded
/// host and in a Durable Object alike. A reference to a handler is one.
pub trait Handler: Sync {
    /// What the bot does with `dispatch`, which Discord dispatched.
    fn dispatched(&self, dispatch: Dispatch) -> impl Future<Output = Flow> + Send;

    /// What the bot does where the connection was lost as `cause` says, and
    /// the session connects again once `wait` is over.
    fn lost(&self, _cause: &Lost, _wait: Duration) -> impl Future<Output = Flow> + Send {
        ready(Flow::On)
    }

    /// What the bot does with a frame that was not read, as `error` says.
    fn unreadable(&self, _error: &Error) -> impl Future<Output = Flow> + Send {
        ready(Flow::On)
    }

    /// Keeps `resumable`, what another session takes this one up from,
    /// each time a dispatch that was handled moves it on: a bot that takes
    /// its session up after a restart, or after its host put it away,
    /// keeps the last one as it keeps the token.
    ///
    /// It is told after [`dispatched`](Self::dispatched) answers, so a
    /// session taken up from it is handed again what was dispatched while
    /// the last one was handled, and nothing is missed.
    fn resumable(&self, _resumable: &Resumable) -> impl Future<Output = ()> + Send {
        ready(())
    }
}

impl<H: Handler + ?Sized> Handler for &H {
    fn dispatched(&self, dispatch: Dispatch) -> impl Future<Output = Flow> + Send {
        (**self).dispatched(dispatch)
    }

    fn lost(&self, cause: &Lost, wait: Duration) -> impl Future<Output = Flow> + Send {
        (**self).lost(cause, wait)
    }

    fn unreadable(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        (**self).unreadable(error)
    }

    fn resumable(&self, resumable: &Resumable) -> impl Future<Output = ()> + Send {
        (**self).resumable(resumable)
    }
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

    /// Serves the session to `handler`: hands it each event as it comes,
    /// and what the session is taken up from each time a dispatch it
    /// handled moves that on, until it answers [`Flow::Stop`].
    ///
    /// The session stands as it was when this answers, so its caller
    /// [`suspend`](Self::suspend)s it, [`stop`](Self::stop)s it, or serves
    /// it again. Given up on while it waits, it loses nothing, as
    /// [`next`](Self::next) does not; given up on while the handler works,
    /// what the handler was handed is its own to have finished.
    ///
    /// # Errors
    ///
    /// Where the session stopped, as [`next`](Self::next) says.
    pub async fn serve<H: Handler>(&mut self, handler: &H) -> Result<(), Error> {
        let mut kept = self.driver.session.resumable();
        loop {
            let flow = match self.next().await? {
                Event::Dispatch(dispatch) => {
                    let flow = handler.dispatched(dispatch).await;
                    let moved = self.driver.session.resumable();
                    if moved != kept {
                        if let Some(resumable) = &moved {
                            handler.resumable(resumable).await;
                        }
                        kept = moved;
                    }
                    flow
                }
                Event::Lost { cause, wait } => handler.lost(&cause, wait).await,
                Event::Unreadable(error) => handler.unreadable(&error).await,
            };
            if flow == Flow::Stop {
                return Ok(());
            }
        }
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
mod served;
#[cfg(test)]
mod tests;
