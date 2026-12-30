//! What the drivers of both platforms share: the loop that carries out a
//! session's effects and hands it what its sockets receive, the sockets
//! they hold, how each is judged by its silence, and the wait for whichever
//! speaks first.

use std::collections::VecDeque;
use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer, later, wait_until};
use lunarlight_http::HttpError;
use lunarlight_port::Boxed;
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket as _, WebSockets};

use crate::error::{Error, Reason};
use crate::lost::Lost;

/// How long a driver hears nothing on a socket before it pings it, and then
/// how long again before it takes the connection as lost, unless it is told
/// otherwise.
///
/// A connection can die without a word, as a link does whose other end
/// lost power, and then nothing arrives and nothing fails: a session waits
/// on a socket that is gone until its own next deadline, which for a Slack
/// connection Slack greeted can be hours away. A ping asks for an answer
/// now. Thirty seconds is long against a platform's own chatter, so a
/// healthy connection is rarely pinged, and short against what is missed
/// meanwhile.
///
/// A silence of zero judges no socket by its silence, as on a host whose
/// sockets cannot ping: a socket silent for no time at all is every socket
/// between two frames, and pinging each at once and giving it up at the
/// next turn would lose every connection as soon as it is made.
pub const SILENCE: Duration = Duration::from_secs(30);

/// Whether a driven session is served on, as a handler answers each event
/// it is handed: the `serve` of each platform's driver asks after every
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Serve on: wait for the next event.
    On,
    /// Stop serving, and leave the session as it stands, for its caller to
    /// suspend, stop or serve again.
    Stop,
}

/// What a platform's session names its sockets and its effects by, and the
/// form the one loop reads each effect in.
pub(crate) trait Platform {
    /// What names one of the sockets the session holds.
    type Key: Copy + PartialEq;
    /// An effect the session asks for.
    type Effect: Clone;
    /// What the driver hands its caller.
    type Event;
    /// What the session asks for elsewhere than over a socket, which the
    /// platform's driver asks itself.
    type Ask;

    /// The code a socket taken as lost is closed with.
    const LOST: u16;

    /// `effect`, as the loop carries it out.
    fn step(effect: Self::Effect) -> Step<Self::Key, Self::Event, Self::Ask>;

    /// The event a frame that was not read is handed over as.
    fn unreadable(error: Error) -> Self::Event;
}

/// What a driver tells a platform's session, and asks of it.
pub(crate) trait Carried: Platform {
    /// The effects of starting.
    fn start(&mut self, now: Timestamp) -> Vec<Self::Effect>;

    /// When it next needs to be ticked.
    fn deadline(&self) -> Option<Timestamp>;

    /// The effects of the time being `now`.
    fn tick(&mut self, now: Timestamp) -> Vec<Self::Effect>;

    /// The effects of the text frame `frame` received over `key`.
    ///
    /// # Errors
    ///
    /// Where the frame is not read, as the session refuses it.
    fn received(
        &mut self,
        now: Timestamp,
        key: Self::Key,
        frame: &str,
    ) -> Result<Vec<Self::Effect>, Error>;

    /// The effects of the socket of `key` ending, as `lost` says: with its
    /// close code where it closed with one, which is all the session is
    /// told, and the session's word for why it waits taken over by what
    /// the driver saw, which the session cannot.
    fn closed(&mut self, now: Timestamp, key: Self::Key, lost: Lost) -> Vec<Self::Effect>;

    /// The closes of ending the session, on the platform's side too.
    fn stop(&mut self) -> Vec<Self::Effect>;

    /// The longest message a socket it opens reads.
    fn most_bytes(&self) -> usize;
}

/// An effect, as the one loop carries it out.
pub(crate) enum Step<K, V, A> {
    /// Open a socket at this address, as this key.
    Connect(K, SecretText),
    /// Send this text frame over the socket of this key.
    Send(K, SecretText),
    /// Close the socket of this key with this code.
    Close(K, u16),
    /// Hand this event to the caller.
    Event(V),
    /// Stop, for good.
    Stop(Error),
    /// Ask this elsewhere than over a socket.
    Ask(A),
}

/// What a turn of the loop came to.
pub(crate) enum Turn<V, A> {
    /// The next event, or the stop.
    Event(Result<V, Error>),
    /// An ask, which the platform's driver carries out and hands the
    /// answer of to [`Driver::asked`].
    Ask(A),
}

/// A session carried over the sockets a [`WebSockets`] opens, every wait by
/// the caller's [`Clock`] and [`Timer`]: the loop each platform's driver is
/// a layer over.
pub(crate) struct Driver<S: Platform, W, C, T> {
    pub(crate) session: S,
    sockets: W,
    pub(crate) clock: C,
    timer: T,
    silence: Duration,
    links: Vec<Linked<S::Key>>,
    effects: VecDeque<S::Effect>,
    started: bool,
    stopped: Option<Error>,
}

impl<S: Platform, W, C, T> Driver<S, W, C, T> {
    /// `session`, carried over sockets `sockets` opens, waiting by `clock`
    /// and `timer`, and pinging a socket silent for [`SILENCE`]. It starts
    /// on the first [`next`](Self::next).
    pub(crate) const fn new(session: S, sockets: W, clock: C, timer: T) -> Self {
        Self {
            session,
            sockets,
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
    /// giving it up after as long again; or, where `silence` is zero,
    /// pinging none.
    pub(crate) fn silence(self, silence: Duration) -> Self {
        Self { silence, ..self }
    }
}

impl<S, W, C, T> Driver<S, W, C, T>
where
    S: Carried,
    W: WebSockets,
    C: Clock,
    T: Timer,
{
    /// The next event, the stop, or what is to be asked before the session
    /// goes on.
    ///
    /// An ask stays first among the effects until its answer is handed to
    /// [`asked`](Self::asked), so a call given up on while it is asked asks
    /// it again.
    pub(crate) async fn next(&mut self) -> Turn<S::Event, S::Ask> {
        if let Some(stopped) = &self.stopped {
            return Turn::Event(Err(stopped.clone()));
        }
        if !self.started {
            self.started = true;
            let now = self.clock.now();
            self.effects.extend(self.session.start(now));
        }
        loop {
            if let Some(effect) = self.effects.front().cloned() {
                match self.carry(S::step(effect)).await {
                    None => {
                        self.effects.pop_front();
                    }
                    Some(Turn::Ask(asked)) => return Turn::Ask(asked),
                    Some(Turn::Event(answer)) => {
                        self.effects.pop_front();
                        if let Err(stopped) = &answer {
                            self.stopped = Some(stopped.clone());
                        }
                        return Turn::Event(answer);
                    }
                }
                continue;
            }
            match self.waited().await {
                Ok(Some(event)) => return Turn::Event(Ok(event)),
                Ok(None) => {}
                Err(stopped) => return Turn::Event(Err(stopped)),
            }
        }
    }

    /// The ask first among the effects answered: what it came to, as the
    /// session reads it in `then` at the time now, takes its place.
    pub(crate) fn asked(&mut self, then: impl FnOnce(&mut S, Timestamp) -> Vec<S::Effect>) {
        let now = self.clock.now();
        self.effects.pop_front();
        let effects = then(&mut self.session, now);
        self.effects.extend(effects);
    }

    /// `effects` carried out, outside the loop, as what the caller asked of
    /// the session comes to: frames to send and sockets to close, which
    /// hand the caller no event and ask nothing.
    ///
    /// # Errors
    ///
    /// [`Reason::NotReady`] where a socket broke off as they were carried
    /// out, which the session is told.
    pub(crate) async fn carried(&mut self, effects: Vec<S::Effect>) -> Result<(), Error> {
        let held = self.links.len();
        self.carry_all(effects).await;
        if self.links.len() < held {
            return Err(Error::new(Reason::NotReady));
        }
        Ok(())
    }

    /// `effects` carried out, outside the loop: the closes a session that
    /// ends asks for.
    pub(crate) async fn carry_all(&mut self, effects: Vec<S::Effect>) {
        for effect in effects {
            self.carry(S::step(effect)).await;
        }
    }

    /// The session ended, and every socket it holds closed as it asks.
    pub(crate) async fn stop(mut self) {
        let effects = self.session.stop();
        self.carry_all(effects).await;
    }

    /// `step` carried out, and the event or the stop it is for the caller;
    /// or the ask, which the platform's driver carries out.
    async fn carry(
        &mut self,
        step: Step<S::Key, S::Event, S::Ask>,
    ) -> Option<Turn<S::Event, S::Ask>> {
        match step {
            Step::Connect(key, address) => {
                let most = self.session.most_bytes();
                let opened = self
                    .sockets
                    .open(Handshake::new(address).at_most(most))
                    .await;
                let now = self.clock.now();
                match opened {
                    Ok(socket) => self.links.push(Linked::new(key, socket, now)),
                    Err(error) => {
                        let effects = self.session.closed(now, key, Lost::Unopened(error));
                        self.effects.extend(effects);
                    }
                }
            }
            Step::Send(key, frame) => {
                if let Some(linked) = self.linked(key)
                    && let Err(error) = linked.socket.send(frame).await
                {
                    self.lost(key, Lost::BrokeOff(error)).await;
                }
            }
            Step::Close(key, code) => self.close(key, code).await,
            Step::Event(event) => return Some(Turn::Event(Ok(event))),
            Step::Stop(error) => {
                self.links.clear();
                return Some(Turn::Event(Err(error)));
            }
            Step::Ask(asked) => return Some(Turn::Ask(asked)),
        }
        None
    }

    /// The session ticked where its deadline came, a silent socket pinged
    /// or given up, or what a socket received handed over; and the event
    /// that is for the caller, where there is one.
    async fn waited(&mut self) -> Result<Option<S::Event>, Error> {
        let now = self.clock.now();
        if self
            .session
            .deadline()
            .is_some_and(|deadline| deadline <= now)
        {
            // A deadline come always has something to do: to connect, to
            // beat, to ask for a connection, or to give up one not greeted
            // or not answered.
            self.effects.extend(self.session.tick(now));
            return Ok(None);
        }
        let mut silent = None;
        for linked in &mut self.links {
            if !linked.alive(now, self.silence).await {
                silent = Some(linked.key);
                break;
            }
        }
        if let Some(key) = silent {
            self.lost(key, Lost::Silent).await;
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
        let Heard::Received(key, received) = heard else {
            return Ok(None);
        };
        match received {
            Ok(Received::Text(text)) => {
                self.heard(key, now);
                match self.session.received(now, key, &text) {
                    Ok(effects) => self.effects.extend(effects),
                    Err(unread) => return Ok(Some(S::unreadable(unread))),
                }
            }
            Ok(Received::Binary(_)) => {
                self.heard(key, now);
                return Ok(Some(S::unreadable(Error::new(Reason::Unreadable))));
            }
            Ok(Received::Closed(code)) => {
                self.links.retain(|linked| linked.key != key);
                self.effects
                    .extend(self.session.closed(now, key, Lost::Closed(code)));
            }
            Err(error) => {
                self.links.retain(|linked| linked.key != key);
                self.effects
                    .extend(self.session.closed(now, key, Lost::BrokeOff(error)));
            }
            Ok(_) => self.heard(key, now),
        }
        Ok(None)
    }

    fn linked(&mut self, key: S::Key) -> Option<&mut Linked<S::Key>> {
        self.links.iter_mut().find(|linked| linked.key == key)
    }

    fn heard(&mut self, key: S::Key, now: Timestamp) {
        if let Some(linked) = self.linked(key) {
            linked.heard(now);
        }
    }

    /// The socket of `key` closed with `code`, where it is held.
    async fn close(&mut self, key: S::Key, code: u16) {
        let closed: Vec<_> = self
            .links
            .extract_if(.., |linked| linked.key == key)
            .collect();
        for mut linked in closed {
            linked.socket.close(code).await;
        }
    }

    /// The socket of `key` taken as lost, as `lost` says: closed with the
    /// platform's code for that, and the session told.
    async fn lost(&mut self, key: S::Key, lost: Lost) {
        self.close(key, S::LOST).await;
        let now = self.clock.now();
        self.effects.extend(self.session.closed(now, key, lost));
    }
}

impl<S: Platform + fmt::Debug, W, C, T> fmt::Debug for Driver<S, W, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Driven")
            .field("session", &self.session)
            .field("silence", &self.silence)
            .field("connections", &self.links.len())
            .field("stopped", &self.stopped)
            .finish_non_exhaustive()
    }
}

/// One socket a driver holds, by the key its session names it with.
pub(crate) struct Linked<K> {
    key: K,
    socket: Box<dyn DynWebSocket>,
    /// When anything was last heard on it, or it was last pinged.
    heard: Timestamp,
    /// Whether it was pinged since it was last heard.
    pinged: bool,
    /// Whether it can be pinged: a host whose sockets cannot ping leaves
    /// silence to the session's own deadlines.
    pings: bool,
}

impl<K: Copy + PartialEq> Linked<K> {
    /// `socket`, opened as `key` at `now`.
    fn new(key: K, socket: Box<dyn DynWebSocket>, now: Timestamp) -> Self {
        Self {
            key,
            socket,
            heard: now,
            pinged: false,
            pings: true,
        }
    }

    /// Something was heard at `now`.
    const fn heard(&mut self, now: Timestamp) {
        self.heard = now;
        self.pinged = false;
    }

    /// When its silence is next judged, where it can be: never where it
    /// cannot be pinged, or where no silence is judged.
    fn judged(&self, silence: Duration) -> Option<Timestamp> {
        (self.pings && !silence.is_zero()).then(|| later(self.heard, silence))
    }

    /// Whether it is still taken as alive at `now`: pinged where it was
    /// silent for `silence`, and lost where it was silent as long again
    /// after a ping, or the ping failed.
    async fn alive(&mut self, now: Timestamp, silence: Duration) -> bool {
        if self.judged(silence).is_none_or(|judged| judged > now) {
            return true;
        }
        if self.pinged {
            return false;
        }
        match self.socket.ping().await {
            Ok(true) => {
                self.pinged = true;
                self.heard = now;
                true
            }
            Ok(false) => {
                self.pings = false;
                true
            }
            Err(_) => false,
        }
    }
}

/// When a driver next has something to do of its own: the session's
/// deadline, where it is still to come, or a socket's silence.
fn until<K: Copy + PartialEq>(
    deadline: Option<Timestamp>,
    now: Timestamp,
    links: &[Linked<K>],
    silence: Duration,
) -> Option<Timestamp> {
    links
        .iter()
        .filter_map(|link| link.judged(silence))
        .chain(deadline.filter(|deadline| *deadline > now))
        .min()
}

/// What came first.
enum Heard<K> {
    /// The socket of this key received this.
    Received(K, Result<Received, HttpError>),
    /// The time waited for came.
    Time,
}

/// Whichever comes first: what one of `links` receives, or `until`, by
/// `clock` and `timer`. A socket is asked first, so what it received at the
/// very time is kept, and every receive left waiting is given up on, which
/// loses nothing.
async fn first<K, C, T>(
    links: &mut [Linked<K>],
    until: Option<Timestamp>,
    clock: &C,
    timer: &T,
) -> Heard<K>
where
    K: Copy + PartialEq,
    C: Clock,
    T: Timer,
{
    let mut receiving: Vec<(K, Boxed<'_, Result<Received, HttpError>>)> = links
        .iter_mut()
        .map(|link| (link.key, link.socket.receive_boxed()))
        .collect();
    let mut time = pin!(wait_until(until, clock, timer));
    poll_fn(|context| {
        for (key, receive) in &mut receiving {
            if let Poll::Ready(received) = receive.as_mut().poll(context) {
                return Poll::Ready(Heard::Received(*key, received));
            }
        }
        time.as_mut().poll(context).map(|()| Heard::Time)
    })
    .await
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
