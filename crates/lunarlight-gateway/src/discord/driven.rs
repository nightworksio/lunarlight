//! A Discord session carried over sockets, waiting by the caller's
//! clock.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use lunarlight_clock::{Clock, Timer};
use lunarlight_rand::Random;
use lunarlight_socket::{Handshake, Received, WebSocket as _, WebSockets};

use super::{Dispatch, Effect, RESUMING_CLOSE, Resumable, Session};
use crate::driven::{Heard, Linked, SILENCE, first, until};
use crate::error::{Error, Reason};

/// What a driven session hands its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// Discord dispatched this event.
    Dispatch(Dispatch),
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
    session: Session<R>,
    sockets: W,
    clock: C,
    timer: T,
    silence: Duration,
    link: Vec<Linked<()>>,
    effects: VecDeque<Effect>,
    started: bool,
    stopped: Option<Error>,
}

impl<R: Random, W: WebSockets, C: Clock, T: Timer> Driven<R, W, C, T> {
    /// `session`, carried over sockets `sockets` opens, waiting by `clock`
    /// and `timer`, and pinging a socket silent for [`SILENCE`]. It starts
    /// on the first [`next`](Self::next).
    #[must_use]
    pub const fn new(session: Session<R>, sockets: W, clock: C, timer: T) -> Self {
        Self {
            session,
            sockets,
            clock,
            timer,
            silence: SILENCE,
            link: Vec::new(),
            effects: VecDeque::new(),
            started: false,
            stopped: None,
        }
    }

    /// The same, pinging a socket that said nothing for `silence`, and
    /// giving it up after as long again.
    #[must_use]
    pub fn silence(self, silence: Duration) -> Self {
        Self { silence, ..self }
    }

    /// The session, as it stands.
    #[must_use]
    pub const fn session(&self) -> &Session<R> {
        &self.session
    }

    /// The next event, once it comes.
    ///
    /// # Errors
    ///
    /// Where the session stopped, and reconnecting cannot help; it is
    /// answered so from then on.
    pub async fn next(&mut self) -> Result<Event, Error> {
        if let Some(stopped) = &self.stopped {
            return Err(stopped.clone());
        }
        if !self.started {
            self.started = true;
            let now = self.clock.now();
            self.effects.extend(self.session.start(now));
        }
        loop {
            if let Some(effect) = self.effects.front().cloned() {
                let answer = self.carry(effect).await;
                self.effects.pop_front();
                match answer {
                    Some(Ok(event)) => return Ok(event),
                    Some(Err(stopped)) => {
                        self.stopped = Some(stopped.clone());
                        return Err(stopped);
                    }
                    None => continue,
                }
            }
            if let Some(event) = self.waited().await? {
                return Ok(event);
            }
        }
    }

    /// Sends `data`, a JSON value, as the payload of opcode `op`, as
    /// [`Session::send`] says, over the socket the session holds.
    ///
    /// # Errors
    ///
    /// As [`Session::send`] refuses it, and [`Reason::NotReady`] where the
    /// socket broke off as it was sent, which the session is told.
    pub async fn send(&mut self, op: u8, data: &str) -> Result<(), Error> {
        let now = self.clock.now();
        for effect in self.session.send(now, op, data)? {
            if let Effect::Send(frame) = effect {
                let sent = match self.link.first_mut() {
                    Some(link) => link.socket.send(frame).await.is_ok(),
                    None => false,
                };
                if !sent {
                    self.lost().await;
                    return Err(Error::new(Reason::NotReady));
                }
            }
        }
        Ok(())
    }

    /// Stops here and keeps the session on Discord's side: closes the
    /// socket with the code that keeps it, and answers with what another
    /// session takes it up from, where Discord took it up.
    pub async fn suspend(mut self) -> Option<Resumable> {
        let resumable = self.session.resumable();
        let effects = self.session.suspend();
        self.closing(effects).await;
        resumable
    }

    /// Ends the session, on Discord's side too: closes the socket with the
    /// code that ends it.
    pub async fn stop(mut self) {
        let effects = self.session.stop();
        self.closing(effects).await;
    }

    /// The closes of `effects` carried out.
    async fn closing(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            if let Effect::Close(code) = effect {
                self.close(code).await;
            }
        }
    }

    /// `effect` carried out, and the event or the stop it is for the caller.
    async fn carry(&mut self, effect: Effect) -> Option<Result<Event, Error>> {
        match effect {
            Effect::Connect(url) => {
                let most = self.session.settings.limits.most_bytes();
                let opened = self.sockets.open(Handshake::new(url).at_most(most)).await;
                let now = self.clock.now();
                match opened {
                    Ok(socket) => self.link = vec![Linked::new((), socket, now)],
                    Err(_) => self.effects.extend(self.session.closed(now, None)),
                }
            }
            Effect::Send(frame) => {
                let sent = match self.link.first_mut() {
                    Some(link) => link.socket.send(frame).await.is_ok(),
                    None => true,
                };
                if !sent {
                    self.lost().await;
                }
            }
            Effect::Close(code) => self.close(code).await,
            Effect::Dispatch(dispatch) => return Some(Ok(Event::Dispatch(dispatch))),
            Effect::Stop(error) => {
                self.link.clear();
                return Some(Err(error));
            }
        }
        None
    }

    /// The session ticked where its deadline came, a silent socket pinged
    /// or given up, or what the socket received handed over; and the event
    /// that is for the caller, where there is one.
    async fn waited(&mut self) -> Result<Option<Event>, Error> {
        let now = self.clock.now();
        if self
            .session
            .deadline()
            .is_some_and(|deadline| deadline <= now)
        {
            self.effects.extend(self.session.tick(now));
            if !self.effects.is_empty() {
                return Ok(None);
            }
        }
        if let Some(link) = self.link.first_mut()
            && !link.alive(now, self.silence).await
        {
            self.lost().await;
            return Ok(None);
        }
        let until = until(self.session.deadline(), now, &self.link, self.silence);
        if until.is_none() && self.link.is_empty() {
            // Nothing will ever happen: the session is neither connected
            // nor waiting to be.
            return Err(Error::new(Reason::NotReady));
        }
        let heard = first(&mut self.link, until, &self.clock, &self.timer).await;
        let now = self.clock.now();
        let Heard::Received((), received) = heard else {
            return Ok(None);
        };
        match received {
            Ok(Received::Text(text)) => {
                self.heard(now);
                match self.session.received(now, &text) {
                    Ok(effects) => self.effects.extend(effects),
                    Err(unread) => return Ok(Some(Event::Unreadable(unread))),
                }
            }
            Ok(Received::Binary(_)) => {
                self.heard(now);
                return Ok(Some(Event::Unreadable(Error::new(Reason::Unreadable))));
            }
            Ok(Received::Closed(code)) => {
                self.link.clear();
                self.effects.extend(self.session.closed(now, code));
            }
            Err(_) => {
                self.link.clear();
                self.effects.extend(self.session.closed(now, None));
            }
            Ok(_) => self.heard(now),
        }
        Ok(None)
    }

    fn heard(&mut self, now: jiff::Timestamp) {
        if let Some(link) = self.link.first_mut() {
            link.heard(now);
        }
    }

    /// The socket closed with `code`, where there is one.
    async fn close(&mut self, code: u16) {
        if let Some(mut link) = self.link.pop() {
            link.socket.close(code).await;
        }
    }

    /// The socket taken as lost: closed with the code that keeps the
    /// session on Discord's side, and the session told.
    async fn lost(&mut self) {
        self.close(RESUMING_CLOSE).await;
        let now = self.clock.now();
        self.effects.extend(self.session.closed(now, None));
    }
}

impl<R, W, C, T> fmt::Debug for Driven<R, W, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Driven")
            .field("session", &self.session)
            .field("silence", &self.silence)
            .field("connected", &!self.link.is_empty())
            .field("stopped", &self.stopped)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
