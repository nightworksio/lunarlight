//! A Slack session carried over sockets and an `Http`, waiting by the
//! caller's clock.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, Request};
use lunarlight_rand::Random;
use lunarlight_socket::WebSockets;

use super::{CLOSE, Effect, Envelope, Link, Session};
use crate::driven::{Carried, Driver, Platform, Step, Turn};
use crate::error::Error;
use crate::lost::Lost;

/// What a driven session hands its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// Slack greeted a connection, ready to deliver.
    Hello {
        /// How many connections the app holds, this one among them, where
        /// Slack said.
        connections: Option<u64>,
    },
    /// Slack delivered this envelope, which the caller acknowledges with
    /// [`Driven::acknowledge`] within three seconds.
    Envelope(Envelope),
    /// A frame was not read, as the error says, and the session is as it
    /// was: a binary frame, which Slack sends none of, is not JSON either.
    Unreadable(Error),
    /// The connection `link` was lost, or could not be opened, or the one
    /// asked for was not had where `link` is none, as `cause` says, and the
    /// session asks for another once `wait` is over. A caller that checks
    /// whether the app can reach Slack at all takes the first as its
    /// answer; one that serves on reports it and goes on.
    Lost {
        /// The connection lost, or none for one that was asked for.
        link: Option<Link>,
        /// Why.
        cause: Lost,
        /// How long the session waits before it asks again.
        wait: Duration,
    },
}

/// A [`Session`] carried over the sockets a [`WebSockets`] opens and the
/// requests an [`Http`] sends, every wait by the caller's [`Clock`] and
/// [`Timer`].
///
/// [`next`](Self::next) carries out what the session asks, in its order:
/// it asks Slack for an address through the `Http`, opens a socket there,
/// holds two while one takes over from the other, hands each frame
/// received on either to the session, ticks it when its deadline comes, and
/// answers with the next event for the caller. A socket that cannot be
/// opened, breaks off or closes is told to the session as a lost
/// connection. Slack pings its clients, so a socket that says nothing for
/// its [`silence`](Self::silence) is pinged, and is taken as lost where it
/// says nothing for as long again; one on a host that cannot ping is left
/// to the session's own deadlines. Each socket reads no frame longer than
/// the session's limits.
///
/// Nothing is spawned and no runtime is named. A wait for the next frame is
/// given up on without loss; given up on while it asks for an address,
/// opens a socket or sends a frame, the next call does that again.
pub struct Driven<R, W, H, C, T> {
    driver: Driver<Session<R>, W, C, T>,
    http: H,
}

impl<R, W, H, C, T> Driven<R, W, H, C, T>
where
    R: Random,
    W: WebSockets,
    H: Http,
    C: Clock,
    T: Timer,
{
    /// `session`, asking for addresses through `http`, carried over sockets
    /// `sockets` opens, waiting by `clock` and `timer`, and pinging a socket
    /// silent for [`SILENCE`](crate::SILENCE). It starts on the first
    /// [`next`](Self::next).
    #[must_use]
    pub const fn new(session: Session<R>, sockets: W, http: H, clock: C, timer: T) -> Self {
        Self {
            driver: Driver::new(session, sockets, clock, timer),
            http,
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
            ..self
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
    /// Where the session stopped, and asking again cannot help; it is
    /// answered so from then on.
    pub async fn next(&mut self) -> Result<Event, Error> {
        loop {
            match self.driver.next().await {
                Turn::Event(answer) => return answer,
                Turn::Ask(request) => {
                    let answer = self.http.send(request).await;
                    self.driver
                        .asked(|session, now| session.answered(now, &answer));
                }
            }
        }
    }

    /// Acknowledges the envelope `id`, carrying `payload` where it accepts
    /// one, as [`Session::acknowledge`] says, over the socket the session
    /// holds.
    ///
    /// # Errors
    ///
    /// As [`Session::acknowledge`] refuses it, and
    /// [`Reason::NotReady`](crate::Reason::NotReady) where the socket broke
    /// off as it was sent, which the session is told.
    pub async fn acknowledge(&mut self, id: &str, payload: Option<&str>) -> Result<(), Error> {
        // The session acknowledges only over a connection it holds, which
        // the driver holds until it is lost; and one lost as the
        // acknowledgement went is one fewer held.
        let effects = self.driver.session.acknowledge(id, payload)?;
        self.driver.carried(effects).await
    }

    /// Ends the session: closes every socket it holds.
    pub async fn stop(self) {
        self.driver.stop().await;
    }
}

impl<R, W, H, C, T> fmt::Debug for Driven<R, W, H, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.driver.fmt(f)
    }
}

/// A Slack session names each socket by its [`Link`], asks for an address
/// through the caller's `Http`, and closes a socket taken as lost as it
/// closes any: Slack keeps nothing of a connection once it is gone.
impl<R> Platform for Session<R> {
    type Key = Link;
    type Effect = Effect;
    type Event = Event;
    type Ask = Request;

    const LOST: u16 = CLOSE;

    fn step(effect: Effect) -> Step<Link, Event, Request> {
        match effect {
            Effect::Open(request) => Step::Ask(request),
            Effect::Connect { link, address } => Step::Connect(link, address),
            Effect::Send { link, frame } => Step::Send(link, frame),
            Effect::Close { link, code } => Step::Close(link, code),
            Effect::Hello { connections } => Step::Event(Event::Hello { connections }),
            Effect::Envelope(envelope) => Step::Event(Event::Envelope(envelope)),
            Effect::Lost { link, cause, wait } => Step::Event(Event::Lost { link, cause, wait }),
            Effect::Stop(error) => Step::Stop(error),
        }
    }

    fn unreadable(error: Error) -> Event {
        Event::Unreadable(error)
    }
}

/// Slack's session starts with no time, as asking for an address waits for
/// nothing.
impl<R: Random> Carried for Session<R> {
    fn start(&mut self, _: Timestamp) -> Vec<Effect> {
        Self::start(self)
    }

    fn deadline(&self) -> Option<Timestamp> {
        Self::deadline(self)
    }

    fn tick(&mut self, now: Timestamp) -> Vec<Effect> {
        Self::tick(self, now)
    }

    fn received(&mut self, now: Timestamp, link: Link, frame: &str) -> Result<Vec<Effect>, Error> {
        Self::received(self, now, link, frame)
    }

    fn closed(&mut self, now: Timestamp, link: Link, lost: Lost) -> Vec<Effect> {
        let mut effects = Self::closed(self, now, link, lost.code());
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
