//! A WebSocket a request was upgraded to, served over the connection
//! `hyper` hands back once the `101` is sent: the loop around
//! `lunarlight_socket`'s [`Session`], which holds the protocol.
//!
//! It is read as its work asks for a message, and at no other time: a
//! client that sends faster than the work reads is held back by the
//! connection itself, as its window fills, and nothing is held here for it
//! past the one message being read. A ping is answered as it is read, a
//! client silent for [`PING`] is pinged, and one silent as long again is
//! taken for gone. The process's stop closes the socket with
//! [`close::GOING_AWAY`], which the work hears as its next receive.

use std::convert::Infallible;
use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
use lunarlight_log::Level;
use lunarlight_moth::{Accepted, CLOSING, PING, close};
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Received, Session, SocketError, Step, WebSocket};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::sync::{Mutex, oneshot, watch};
use tokio::time::Instant;

use crate::notes::Notes;
use crate::task::stopped;

/// Why a socket breaks off whose client read a message too slowly.
const SLOW: &str = "it took too long to read what it was sent";

/// Why one breaks off whose client was still reading once the process stopped.
const STOPPED: &str = "the process stopped before it read what it was sent";

/// Runs `accepted` over the connection `upgrade` hands back once the `101`
/// is sent, until its work is done; then closes the socket as RFC 6455
/// has a server close one, waiting [`CLOSING`] at most for the client's
/// close. `told` says when the process stops, `message` how long each message
/// may take to be written, and `place` is the path the
/// socket was opened at, which its errors name.
pub(crate) async fn served(
    upgrade: OnUpgrade,
    accepted: Accepted,
    told: watch::Receiver<bool>,
    message: Duration,
    place: SecretText,
    notes: Notes,
) {
    let upgraded = match upgrade.await {
        Ok(upgraded) => upgraded,
        Err(error) => {
            notes.write(
                Level::Debug,
                &format!("a WebSocket was not handed its connection: {error}"),
            );
            return;
        }
    };
    run(TokioIo::new(upgraded), accepted, told, message, place).await;
}

/// Runs `accepted` over `io`, the connection of a socket whose `101` was
/// sent, until its work is done and the socket is closed.
async fn run<S>(
    io: S,
    accepted: Accepted,
    told: watch::Receiver<bool>,
    message: Duration,
    place: SecretText,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let socket = ServedSocket {
        io,
        session: Session::server(accepted.most(), place),
        told,
        message,
        began: None,
        stopped: None,
        heard: Instant::now(),
    };
    let socket = Arc::new(Mutex::new(socket));
    let (held, let_go) = oneshot::channel();
    let lent = Lent {
        socket: Arc::clone(&socket),
        _held: held,
    };
    accepted.run(Box::new(lent)).await;
    // The work may hand its socket on and end before it: the socket is
    // closed once whatever holds it last lets it go, which drops the
    // sender that is never sent on.
    let_go.await.ok();
    socket.lock().await.finished().await;
}

/// Done once `left` passed, and what the connection has for whoever waits beside
/// it was seen first: a time that passed while nobody waited is no reason to pass
/// over bytes that came meanwhile.
async fn passed(left: Duration) {
    tokio::time::sleep(left).await;
    tokio::task::yield_now().await;
}

/// The connection a socket is served over: the loop around a server's session.
///
/// Its work may give up on any call and make it again, so no time a client has
/// is counted by the call: when each began is kept here.
struct ServedSocket<S> {
    io: S,
    session: Session,
    /// Whether the process stops.
    told: watch::Receiver<bool>,
    /// How long what it writes may take, all of it.
    message: Duration,
    /// When it began to write what it has not written yet.
    began: Option<Instant>,
    /// When a write first saw the process stop.
    stopped: Option<Instant>,
    /// When its client was last heard, or pinged for its silence.
    heard: Instant,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> ServedSocket<S> {
    /// Closes the socket as the process stops, so the work sends nothing more
    /// on it.
    async fn stopping(&mut self) {
        if *self.told.borrow() {
            self.closing(close::GOING_AWAY).await;
        }
    }

    /// Writes what the session holds, in the time a message has from its first
    /// byte, however often the write is given up on and gone on with. Once a
    /// write saw the process stop, each has until [`CLOSING`] after that and no
    /// longer. What is not written by then is cut off, and the socket with it.
    async fn drain(&mut self) -> Result<(), SocketError> {
        let began = *self.began.get_or_insert_with(Instant::now);
        loop {
            let left = self.message.saturating_sub(began.elapsed());
            let left = self.stopped.map_or(left, |stopped| {
                left.min(CLOSING.saturating_sub(stopped.elapsed()))
            });
            let (told, heard) = (self.told.clone(), self.stopped.is_some());
            let stop = async {
                if heard {
                    pending::<()>().await;
                }
                stopped(told).await;
            };
            let waited = first(self.write(), first(stop, passed(left))).await;
            match waited {
                Raced::One(written) => {
                    self.began = None;
                    return written;
                }
                Raced::Other(Raced::One(())) => self.stopped = Some(Instant::now()),
                Raced::Other(Raced::Other(())) => {
                    self.began = None;
                    let slow = began.elapsed() >= self.message;
                    return Err(self.session.unwritable(if slow { SLOW } else { STOPPED }));
                }
            }
        }
    }

    /// Writes what the session holds, however long it takes.
    async fn write(&mut self) -> Result<(), SocketError> {
        while let Some(rest) = self.session.unwritten() {
            let written = self.io.write(rest).await;
            let count = written.map_err(|error| self.session.unwritable(error))?;
            self.session.written(count)?;
        }
        let flushed = self.io.flush().await;
        flushed.map_err(|error| self.session.unwritable(error))?;
        self.session.flushed();
        Ok(())
    }

    /// Closes the socket with `code`, where it has not closed already. Nothing
    /// is left to do where the close cannot be sent.
    async fn closing(&mut self, code: u16) {
        self.session.close(code);
        let _ = self.drain().await;
    }

    /// Reads what the client sent next, once there is anything.
    async fn read(&mut self) -> Result<(), SocketError> {
        let read = self.io.read(self.session.space()).await;
        match read.map_err(|error| self.session.failed(error))? {
            0 => Err(self.session.ended()),
            count => {
                self.session.filled(count);
                self.heard = Instant::now();
                Ok(())
            }
        }
    }

    /// What the work receives next. A client silent for [`PING`] is pinged,
    /// and one silent as long again is taken for gone; the process's stop
    /// closes the socket with [`close::GOING_AWAY`].
    async fn received(&mut self) -> Result<Received, SocketError> {
        loop {
            match self.session.step() {
                Step::Done(received) => return received,
                // What a write that failed means for the receive is the
                // session's to say, at the next step.
                Step::Write => {
                    let _ = self.drain().await;
                }
                Step::Read => {
                    let stop = stopped(self.told.clone());
                    let silence = passed(PING.saturating_sub(self.heard.elapsed()));
                    let heard = first(self.read(), silence);
                    let waited = first(stop, heard).await;
                    match waited {
                        Raced::One(()) => self.closing(close::GOING_AWAY).await,
                        Raced::Other(Raced::One(read)) => read?,
                        Raced::Other(Raced::Other(())) => {
                            self.session.silent()?;
                            self.heard = Instant::now();
                            self.drain().await?;
                        }
                    }
                }
            }
        }
    }

    /// Ends the socket once its work let it go: closes it with
    /// [`close::DONE`] where the work did not, and waits for the client to
    /// close it in turn, [`CLOSING`] at most for both, before the connection is
    /// let go of.
    async fn finished(&mut self) {
        let ending = async {
            self.closing(close::DONE).await;
            while !self.session.torn() && !self.session.settled() {
                // A ping that came meanwhile is answered before more is read.
                if self.drain().await.is_err() || self.read().await.is_err() {
                    return;
                }
            }
        };
        let _ = tokio::time::timeout(CLOSING, ending).await;
        // A client that took no more would hold what ends the connection as
        // well.
        if !self.session.torn() && self.session.unwritten().is_none() {
            let _ = self.io.shutdown().await;
        }
    }
}

/// The socket as its work holds it, shared with [`run`], which closes it
/// once the work lets it go.
struct Lent<S> {
    socket: Arc<Mutex<ServedSocket<S>>>,
    /// Dropped as the work lets the socket go, which tells [`run`] to close
    /// it: nothing is ever sent on it.
    _held: oneshot::Sender<Infallible>,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> WebSocket for Lent<S> {
    async fn send(&mut self, text: SecretText) -> Result<(), SocketError> {
        let mut socket = self.socket.lock().await;
        socket.stopping().await;
        socket.session.send(&text)?;
        socket.drain().await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), SocketError> {
        let mut socket = self.socket.lock().await;
        socket.stopping().await;
        socket.session.send_binary(bytes)?;
        socket.drain().await
    }

    async fn receive(&mut self) -> Result<Received, SocketError> {
        self.socket.lock().await.received().await
    }

    async fn ping(&mut self) -> Result<bool, SocketError> {
        let mut socket = self.socket.lock().await;
        socket.stopping().await;
        socket.session.ping()?;
        socket.drain().await.map(|()| true)
    }

    async fn close(&mut self, code: u16) {
        self.socket.lock().await.closing(code).await;
    }
}

#[cfg(test)]
pub(crate) mod tests;
