//! A Slack session carried over sockets and an `Http`, waiting by the
//! caller's clock.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_socket::{Handshake, Received, WebSocket as _, WebSockets};

use super::{CLOSE, Effect, Envelope, Link, Session};
use crate::driven::{Heard, Linked, SILENCE, first, until};
use crate::error::{Error, Reason};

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
    session: Session<R>,
    sockets: W,
    http: H,
    clock: C,
    timer: T,
    silence: Duration,
    links: Vec<Linked<Link>>,
    effects: VecDeque<Effect>,
    started: bool,
    stopped: Option<Error>,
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
    /// silent for [`SILENCE`]. It starts on the first [`next`](Self::next).
    #[must_use]
    pub const fn new(session: Session<R>, sockets: W, http: H, clock: C, timer: T) -> Self {
        Self {
            session,
            sockets,
            http,
            clock,
            timer,
            silence: SILENCE,
            links: Vec::new(),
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
    /// Where the session stopped, and asking again cannot help; it is
    /// answered so from then on.
    pub async fn next(&mut self) -> Result<Event, Error> {
        if let Some(stopped) = &self.stopped {
            return Err(stopped.clone());
        }
        if !self.started {
            self.started = true;
            self.effects.extend(self.session.start());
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

    /// Acknowledges the envelope `id`, carrying `payload` where it accepts
    /// one, as [`Session::acknowledge`] says, over the socket the session
    /// holds.
    ///
    /// # Errors
    ///
    /// As [`Session::acknowledge`] refuses it, and [`Reason::NotReady`]
    /// where the socket broke off as it was sent, which the session is told.
    pub async fn acknowledge(&mut self, id: &str, payload: Option<&str>) -> Result<(), Error> {
        for effect in self.session.acknowledge(id, payload)? {
            if let Effect::Send { link, frame } = effect {
                let sent = match self.linked(link) {
                    Some(linked) => linked.socket.send(frame).await.is_ok(),
                    None => false,
                };
                if !sent {
                    self.lost(link).await;
                    return Err(Error::new(Reason::NotReady));
                }
            }
        }
        Ok(())
    }

    /// Ends the session: closes every socket it holds.
    pub async fn stop(mut self) {
        for effect in self.session.stop() {
            if let Effect::Close { link, code } = effect {
                self.close(link, code).await;
            }
        }
    }

    /// `effect` carried out, and the event or the stop it is for the caller.
    async fn carry(&mut self, effect: Effect) -> Option<Result<Event, Error>> {
        match effect {
            Effect::Open(request) => {
                let answer = self.http.send(request).await;
                let now = self.clock.now();
                self.effects.extend(self.session.answered(now, &answer));
            }
            Effect::Connect { link, address } => {
                let most = self.session.settings.limits.most_bytes();
                let opened = self
                    .sockets
                    .open(Handshake::new(address).at_most(most))
                    .await;
                let now = self.clock.now();
                match opened {
                    Ok(socket) => self.links.push(Linked::new(link, socket, now)),
                    Err(_) => self.effects.extend(self.session.closed(now, link)),
                }
            }
            Effect::Send { link, frame } => {
                let sent = match self.linked(link) {
                    Some(linked) => linked.socket.send(frame).await.is_ok(),
                    None => true,
                };
                if !sent {
                    self.lost(link).await;
                }
            }
            Effect::Close { link, code } => self.close(link, code).await,
            Effect::Hello { connections } => return Some(Ok(Event::Hello { connections })),
            Effect::Envelope(envelope) => return Some(Ok(Event::Envelope(envelope))),
            Effect::Stop(error) => {
                self.links.clear();
                return Some(Err(error));
            }
        }
        None
    }

    /// The session ticked where its deadline came, a silent socket pinged
    /// or given up, or what a socket received handed over; and the event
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
        let mut silent = None;
        for linked in &mut self.links {
            if !linked.alive(now, self.silence).await {
                silent = Some(linked.key);
                break;
            }
        }
        if let Some(link) = silent {
            self.lost(link).await;
            return Ok(None);
        }
        let until = until(self.session.deadline(), now, &self.links, self.silence);
        if until.is_none() && self.links.is_empty() {
            // Nothing will ever happen: the session holds no connection and
            // waits for none.
            return Err(Error::new(Reason::NotReady));
        }
        let heard = first(&mut self.links, until, &self.clock, &self.timer).await;
        let now = self.clock.now();
        let Heard::Received(link, received) = heard else {
            return Ok(None);
        };
        match received {
            Ok(Received::Text(text)) => {
                self.heard(link, now);
                match self.session.received(now, link, &text) {
                    Ok(effects) => self.effects.extend(effects),
                    Err(unread) => return Ok(Some(Event::Unreadable(unread))),
                }
            }
            Ok(Received::Binary(_)) => {
                self.heard(link, now);
                return Ok(Some(Event::Unreadable(Error::new(Reason::Unreadable))));
            }
            Ok(Received::Closed(_)) | Err(_) => {
                self.links.retain(|linked| linked.key != link);
                self.effects.extend(self.session.closed(now, link));
            }
            Ok(_) => self.heard(link, now),
        }
        Ok(None)
    }

    fn linked(&mut self, link: Link) -> Option<&mut Linked<Link>> {
        self.links.iter_mut().find(|linked| linked.key == link)
    }

    fn heard(&mut self, link: Link, now: Timestamp) {
        if let Some(linked) = self.linked(link) {
            linked.heard(now);
        }
    }

    /// The socket of `link` closed with `code`, where it is held.
    async fn close(&mut self, link: Link, code: u16) {
        let held = self.links.iter().position(|linked| linked.key == link);
        if let Some(at) = held {
            let mut linked = self.links.remove(at);
            linked.socket.close(code).await;
        }
    }

    /// The socket of `link` taken as lost: closed, and the session told.
    async fn lost(&mut self, link: Link) {
        self.close(link, CLOSE).await;
        let now = self.clock.now();
        self.effects.extend(self.session.closed(now, link));
    }
}

impl<R, W, H, C, T> fmt::Debug for Driven<R, W, H, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let links: Vec<Link> = self.links.iter().map(|linked| linked.key).collect();
        f.debug_struct("Driven")
            .field("session", &self.session)
            .field("silence", &self.silence)
            .field("links", &links)
            .field("stopped", &self.stopped)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
