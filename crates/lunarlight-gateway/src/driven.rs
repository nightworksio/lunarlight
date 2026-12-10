//! What the drivers of both platforms share: the sockets they hold, how
//! each is judged by its silence, and the wait for whichever speaks first.

use std::future::{Future, pending, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::HttpError;
use lunarlight_socket::{Boxed, DynWebSocket, Received, WebSocket as _};

use crate::later;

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
pub const SILENCE: Duration = Duration::from_secs(30);

/// One socket a driver holds, by the key its session names it with.
pub(crate) struct Linked<K> {
    pub(crate) key: K,
    pub(crate) socket: Box<dyn DynWebSocket>,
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
    pub(crate) fn new(key: K, socket: Box<dyn DynWebSocket>, now: Timestamp) -> Self {
        Self {
            key,
            socket,
            heard: now,
            pinged: false,
            pings: true,
        }
    }

    /// Something was heard at `now`.
    pub(crate) const fn heard(&mut self, now: Timestamp) {
        self.heard = now;
        self.pinged = false;
    }

    /// When its silence is next judged, where it can be.
    fn judged(&self, silence: Duration) -> Option<Timestamp> {
        self.pings.then(|| later(self.heard, silence))
    }

    /// Whether it is still taken as alive at `now`: pinged where it was
    /// silent for `silence`, and lost where it was silent as long again
    /// after a ping, or the ping failed.
    pub(crate) async fn alive(&mut self, now: Timestamp, silence: Duration) -> bool {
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
pub(crate) fn until<K: Copy + PartialEq>(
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
pub(crate) enum Heard<K> {
    /// The socket of this key received this.
    Received(K, Result<Received, HttpError>),
    /// The time waited for came.
    Time,
}

/// Whichever comes first: what one of `links` receives, or `until`, by
/// `clock` and `timer`. A socket is asked first, so what it received at the
/// very time is kept, and every receive left waiting is given up on, which
/// loses nothing.
pub(crate) async fn first<K, C, T>(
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
    let mut time = pin!(waited(until, clock, timer));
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

/// Done once `until` comes, and never where there is none.
async fn waited<C: Clock, T: Timer>(until: Option<Timestamp>, clock: &C, timer: &T) {
    let Some(until) = until else {
        return pending().await;
    };
    let left = until.duration_since(clock.now());
    timer
        .sleep(Duration::try_from(left).unwrap_or(Duration::ZERO))
        .await;
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
