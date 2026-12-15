//! A WebSocket a request was upgraded to, served over the connection
//! `hyper` hands back once the `101` is sent.
//!
//! It is read as its work asks for a message, and at no other time: a
//! client that sends faster than the work reads is held back by the
//! connection itself, as its window fills, and nothing is held here for it
//! past the one message being read. A ping is answered as it is read, a
//! client silent for [`PING`] is pinged, and one silent as long again is
//! taken for gone. The process's stop closes the socket with
//! [`close::GOING_AWAY`], which the work hears as its next receive.

use std::fmt;
use std::future::pending;

use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_moth::{Accepted, CLOSING, Level, PING, close};
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::frame::{Arrived, Fault, Frames, Opcode, closing, unmasked};
use lunarlight_socket::{Received, WebSocket};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::sync::{oneshot, watch};

use crate::notes::Notes;
use crate::task::stopped;

/// Runs `accepted` over the connection `upgrade` hands back once the `101`
/// is sent, until its work is done; then closes the socket as RFC 6455
/// has a server close one, waiting [`CLOSING`] at most for the client's
/// close. `told` says when the process stops, and `place` is the path the
/// socket was opened at, which its errors name.
pub(crate) async fn served(
    upgrade: OnUpgrade,
    accepted: Accepted,
    told: watch::Receiver<bool>,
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
    run(TokioIo::new(upgraded), accepted, told, place).await;
}

/// Runs `accepted` over `io`, the connection of a socket whose `101` was
/// sent, until its work is done and the socket is closed.
async fn run<S>(io: S, accepted: Accepted, told: watch::Receiver<bool>, place: SecretText)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let socket = ServedSocket {
        io,
        frames: Frames::from_client(accepted.most()),
        torn: false,
        told,
        place,
        sent_close: false,
        heard_close: false,
        over: None,
    };
    let (back, returned) = oneshot::channel();
    let lent = Lent {
        socket: Some(socket),
        back: Some(back),
    };
    accepted.run(Box::new(lent)).await;
    // The work may hand its socket on and end before it: the socket is
    // closed once whatever holds it last lets it go.
    if let Ok(socket) = returned.await {
        socket.finished().await;
    }
}

/// The connection a socket is served over, and where it is in its close.
struct ServedSocket<S> {
    io: S,
    frames: Frames,
    /// Whether a frame was cut off as it was sent, its send given up on:
    /// the client would read what follows as the rest of it, so nothing
    /// more is sent.
    torn: bool,
    /// Whether the process stops.
    told: watch::Receiver<bool>,
    place: SecretText,
    sent_close: bool,
    /// Whether the client closed, or its connection ended.
    heard_close: bool,
    /// What each receive answers once the socket is closed.
    over: Option<Over>,
}

/// The code each receive answers with once a socket is closed: the one it
/// closed with, or none where it closed with none or its connection broke.
#[derive(Clone, Copy)]
struct Over(Option<u16>);

/// What a socket read next: a frame, or why it read none.
enum Next {
    Arrived(Arrived),
    Fault(Fault),
    /// The process stops.
    Stopped,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> ServedSocket<S> {
    /// `why`, as the error of a socket that broke off.
    fn broken(&self, why: impl fmt::Display) -> HttpError {
        HttpError::new(UnansweredKind::Broken, &self.place, why)
    }

    /// Whether the socket is open for the work to send on: closed with
    /// [`close::GOING_AWAY`] once the process stops.
    async fn open(&mut self) -> Result<(), HttpError> {
        if *self.told.borrow() {
            self.going(Some(close::GOING_AWAY)).await;
        }
        if self.sent_close || self.heard_close {
            Err(self.broken("the socket is closed"))
        } else {
            Ok(())
        }
    }

    /// Sends `payload` as a frame of `opcode`.
    async fn sent(&mut self, opcode: Opcode, payload: &[u8]) -> Result<(), HttpError> {
        if self.torn {
            return Err(self.broken("a frame was cut off as it was sent"));
        }
        let framed = unmasked(opcode, payload)
            .ok_or_else(|| self.broken("a control frame is longer than 125 bytes"))?;
        self.torn = true;
        let io = &mut self.io;
        let written = async {
            io.write_all(&framed).await?;
            io.flush().await
        };
        written.await.map_err(|error| self.broken(error))?;
        self.torn = false;
        Ok(())
    }

    /// Closes the socket with `code`, where it has not closed it already,
    /// and answers each receive from then on with it.
    async fn going(&mut self, code: Option<u16>) {
        self.over.get_or_insert(Over(code));
        if !self.sent_close {
            self.sent_close = true;
            // Nothing is left to do where the close cannot be sent.
            let _ = self
                .sent(Opcode::Close, &code.map(closing).unwrap_or_default())
                .await;
        }
    }

    /// The next frame the client sent, read once there is one: a client
    /// silent for [`PING`] is pinged, and one silent as long again is
    /// taken for gone. Where `watching`, the process's stop ends the wait.
    async fn next(&mut self, watching: bool) -> Result<Next, HttpError> {
        let mut pinged = false;
        loop {
            match self.frames.arrived() {
                Some(Ok(arrived)) => return Ok(Next::Arrived(arrived)),
                Some(Err(fault)) => return Ok(Next::Fault(fault)),
                None => {}
            }
            let Self {
                io, frames, told, ..
            } = self;
            let reading = io.read(frames.space());
            let stop = async {
                if watching {
                    stopped(told.clone()).await;
                } else {
                    pending::<()>().await;
                }
            };
            let waited = first(stop, first(reading, tokio::time::sleep(PING)));
            match waited.await {
                Raced::One(()) => return Ok(Next::Stopped),
                Raced::Other(Raced::One(Ok(0))) => {
                    self.heard_close = true;
                    return Err(self.broken("the client ended its connection without a close"));
                }
                Raced::Other(Raced::One(Ok(read))) => {
                    self.frames.filled(read);
                    pinged = false;
                }
                Raced::Other(Raced::One(Err(error))) => {
                    self.heard_close = true;
                    return Err(self.broken(error));
                }
                Raced::Other(Raced::Other(())) if pinged => {
                    self.heard_close = true;
                    return Err(self.broken("the client answered no ping"));
                }
                Raced::Other(Raced::Other(())) => {
                    self.sent(Opcode::Ping, &[]).await?;
                    pinged = true;
                }
            }
        }
    }

    /// What the work receives next.
    async fn received(&mut self) -> Result<Received, HttpError> {
        if let Some(Over(code)) = self.over {
            return Ok(Received::Closed(code));
        }
        let next = self.next(true).await;
        match next {
            Ok(Next::Arrived(Arrived::Text(text))) => Ok(Received::Text(text)),
            Ok(Next::Arrived(Arrived::Binary(bytes))) => Ok(Received::Binary(bytes)),
            Ok(Next::Arrived(Arrived::Ping(payload))) => {
                self.sent(Opcode::Pong, &payload).await?;
                Ok(Received::Heard)
            }
            Ok(Next::Arrived(Arrived::Close(code))) => {
                self.heard_close = true;
                self.going(code).await;
                Ok(Received::Closed(code))
            }
            Ok(Next::Arrived(_)) => Ok(Received::Heard),
            Ok(Next::Fault(Fault::TooLong)) => {
                let code = Fault::TooLong.code();
                self.going(Some(code)).await;
                Ok(Received::Closed(Some(code)))
            }
            Ok(Next::Fault(fault)) => {
                self.going(Some(fault.code())).await;
                Err(self.broken(fault))
            }
            Ok(Next::Stopped) => {
                self.going(Some(close::GOING_AWAY)).await;
                Ok(Received::Closed(Some(close::GOING_AWAY)))
            }
            Err(error) => {
                self.over = Some(Over(None));
                Err(error)
            }
        }
    }

    /// Ends the socket once its work let it go: closes it with
    /// [`close::DONE`] where the work did not, and waits [`CLOSING`] at
    /// most for the client to close it in turn, before the connection is
    /// let go of.
    async fn finished(mut self) {
        self.going(Some(close::DONE)).await;
        if self.torn {
            return;
        }
        let heard = async {
            while !self.heard_close {
                match self.next(false).await {
                    Ok(Next::Arrived(Arrived::Close(_)) | Next::Fault(_)) | Err(_) => return,
                    Ok(Next::Arrived(_) | Next::Stopped) => {}
                }
            }
        };
        let _ = tokio::time::timeout(CLOSING, heard).await;
        let _ = self.io.shutdown().await;
    }
}

/// The socket as its work holds it, handed back to [`served`] once the
/// work lets it go, to be closed.
struct Lent<S> {
    socket: Option<ServedSocket<S>>,
    back: Option<oneshot::Sender<ServedSocket<S>>>,
}

impl<S> Lent<S> {
    /// The socket; it is held until the work drops it.
    fn socket(&mut self) -> Result<&mut ServedSocket<S>, HttpError> {
        self.socket.as_mut().ok_or_else(|| {
            HttpError::new(
                UnansweredKind::Broken,
                &SecretText::plain("a WebSocket"),
                "the socket was let go of",
            )
        })
    }
}

impl<S> Drop for Lent<S> {
    fn drop(&mut self) {
        if let (Some(socket), Some(back)) = (self.socket.take(), self.back.take()) {
            // Gone where the work outlived the connection's task, which
            // let go of the connection then.
            let _ = back.send(socket);
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> WebSocket for Lent<S> {
    async fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        let socket = self.socket()?;
        socket.open().await?;
        let exposed = text.expose();
        socket.sent(Opcode::Text, exposed.as_bytes()).await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        let socket = self.socket()?;
        socket.open().await?;
        socket.sent(Opcode::Binary, &bytes).await
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        self.socket()?.received().await
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        let socket = self.socket()?;
        socket.open().await?;
        socket.sent(Opcode::Ping, &[]).await?;
        Ok(true)
    }

    async fn close(&mut self, code: u16) {
        if let Ok(socket) = self.socket() {
            socket.going(Some(code)).await;
        }
    }
}

#[cfg(test)]
mod tests;
