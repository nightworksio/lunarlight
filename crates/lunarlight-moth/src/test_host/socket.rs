//! A WebSocket in the test's own process: the work of a route at one end, and
//! the test, as its client, at the other.

use std::fmt;
use std::future::{Future, poll_fn, ready};
use std::task::{Context, Poll};

use lunarlight_http::UnansweredKind;
use lunarlight_port::Boxed;
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Received, SocketError, WebSocket, frame::FrameError};

use crate::pipe::{Reader, Writer, pipe};
use crate::upgrade::{Accepted, close};

/// The client's end of a WebSocket a route of
/// [`App::socket`](crate::App::socket) opened, for a test: a [`WebSocket`] of
/// `lunarlight-socket`'s, whose other end the route's work holds, with no
/// connection between them but memory.
///
/// The work runs as the test uses its end, so a test needs no executor: what
/// is sent has reached the work, as far as it goes before it waits, once the
/// send is done. As on a real host, a message longer than the route takes
/// closes the socket with `1009`, and work that ends without a close has it
/// closed with [`close::DONE`].
///
/// ```
/// use lunarlight_moth::{App, TestHost, Upgrade, Upgraded};
/// use lunarlight_secret::SecretText;
/// use lunarlight_socket::{Received, WebSocket};
/// use lunarlight_testkit::answered;
///
/// async fn echo(upgrade: Upgrade) -> Upgraded {
///     upgrade.on(|mut socket| async move {
///         while let Ok(Received::Text(text)) = socket.receive().await {
///             if socket.send(SecretText::plain(text)).await.is_err() {
///                 return;
///             }
///         }
///     })
/// }
///
/// // It says nothing of whoever opens it, so a page of any site may.
/// let app = App::new(()).any_origin().socket("/echo", echo)?;
/// let host = answered(TestHost::start(app))??;
/// let mut socket = host.get("/echo").upgrading().answer()?.socket()?;
/// answered(socket.send(SecretText::plain("hi")))??;
/// assert_eq!(answered(socket.receive())??, Received::Text("hi".to_owned()));
/// answered(socket.finished())?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct TestSocket {
    end: End,
    /// The route's work, until it is done.
    work: Option<Boxed<'static, ()>>,
}

/// Whether its work is done: nothing of what was said.
impl fmt::Debug for TestSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestSocket")
            .field("done", &self.work.is_none())
            .finish_non_exhaustive()
    }
}

impl TestSocket {
    /// The client's end of `accepted`, whose work is handed the other.
    pub(super) fn of(accepted: Accepted) -> Self {
        let (to_work, from_client) = pipe(usize::MAX);
        let (to_client, from_work) = pipe(usize::MAX);
        let lent = Lent(End {
            sends: to_client,
            receives: from_client,
            most: accepted.most(),
            over: None,
        });
        let lent: Box<dyn DynWebSocket> = Box::new(lent);
        Self {
            end: End {
                sends: to_work,
                receives: from_work,
                most: usize::MAX,
                over: None,
            },
            work: Some(accepted.run(lent)),
        }
    }

    /// Runs the work as far as it goes before it waits.
    fn run(&mut self, context: &mut Context<'_>) {
        if let Some(work) = &mut self.work
            && work.as_mut().poll(context).is_ready()
        {
            self.work = None;
        }
    }

    /// The same, for a caller that is itself waited for.
    fn ran(&mut self) -> impl Future<Output = ()> + Send + '_ {
        poll_fn(move |context| {
            self.run(context);
            Poll::Ready(())
        })
    }

    /// Closes the socket with [`close::DONE`], where it is open still, and
    /// answers once the route's work is done: for a test of what the work does
    /// as its client goes.
    pub fn finished(mut self) -> impl Future<Output = ()> + Send {
        self.end.closed(close::DONE);
        poll_fn(move |context| {
            self.run(context);
            if self.work.is_some() {
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
    }
}

impl WebSocket for TestSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), SocketError> {
        let sent = self.end.put(Received::Text(text.expose().to_string()));
        self.ran().await;
        sent
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), SocketError> {
        let sent = self.end.put(Received::Binary(bytes));
        self.ran().await;
        sent
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, SocketError>> + Send {
        poll_fn(move |context| {
            self.run(context);
            self.end.poll_received(context)
        })
    }

    async fn ping(&mut self) -> Result<bool, SocketError> {
        let sent = self.end.put(Received::Heard);
        self.ran().await;
        sent.map(|()| true)
    }

    async fn close(&mut self, code: u16) {
        self.end.closed(code);
        self.ran().await;
    }
}

/// The code a socket was closed with, by either end: none where it carried
/// none or broke off.
#[derive(Clone, Copy)]
struct Over(Option<u16>);

/// One end of a socket: what it sends, and what the other sent.
struct End {
    sends: Writer<Received>,
    receives: Reader<Received>,
    /// The most bytes of a message it takes.
    most: usize,
    /// How it was closed, once it was.
    over: Option<Over>,
}

impl End {
    /// Hands `message` to the other end.
    fn put(&self, message: Received) -> Result<(), SocketError> {
        if self.over.is_some() {
            return Err(broken("the socket is closed"));
        }
        let put = self.sends.put(message, None);
        put.map_err(|_| broken("the other end is gone"))
    }

    /// Closes it with `code`, where nothing closed it before.
    fn closed(&mut self, code: u16) {
        if self.over.is_none() {
            // Nothing is left to do where nobody is there to be told.
            self.put(Received::Closed(Some(code))).ok();
            self.over = Some(Over(Some(code)));
        }
    }

    /// What the other end sent next.
    fn poll_received(&mut self, context: &Context<'_>) -> Poll<Result<Received, SocketError>> {
        if let Some(Over(code)) = self.over {
            return Poll::Ready(Ok(Received::Closed(code)));
        }
        let Poll::Ready(received) = self.receives.poll_next(context) else {
            return Poll::Pending;
        };
        let length = match &received {
            Some(Received::Text(text)) => text.len(),
            Some(Received::Binary(bytes)) => bytes.len(),
            _ => 0,
        };
        if length > self.most {
            let code = FrameError::TooLong.code();
            self.closed(code);
            return Poll::Ready(Ok(Received::Closed(Some(code))));
        }
        if let Some(Received::Closed(code)) = &received {
            self.over = Some(Over(*code));
        }
        Poll::Ready(received.ok_or_else(|| {
            self.over = Some(Over(None));
            broken("the other end went without a close")
        }))
    }
}

/// The error of a socket that broke off, for `why`.
fn broken(why: &str) -> SocketError {
    SocketError::new(
        UnansweredKind::Broken,
        &SecretText::plain("a test's socket"),
        why,
    )
}

/// The end the route's work holds, which is closed as the work lets it go.
struct Lent(End);

impl Drop for Lent {
    fn drop(&mut self) {
        self.0.closed(close::DONE);
    }
}

impl WebSocket for Lent {
    fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send {
        ready(self.0.put(Received::Text(text.expose().to_string())))
    }

    fn send_binary(
        &mut self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), SocketError>> + Send {
        ready(self.0.put(Received::Binary(bytes)))
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, SocketError>> + Send {
        poll_fn(move |context| self.0.poll_received(context))
    }

    fn ping(&mut self) -> impl Future<Output = Result<bool, SocketError>> + Send {
        ready(self.0.put(Received::Heard).map(|()| true))
    }

    async fn close(&mut self, code: u16) {
        self.0.closed(code);
    }
}

#[cfg(test)]
mod tests;
