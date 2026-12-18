//! A WebSocket for a caller with no runtime of its own, as an extension
//! of a scripting language is: each call blocks the thread it is made on
//! until it is done.
//!
//! The socket owns a runtime of one thread, the caller's, which its
//! connection is registered with: a call drives one future to its end and
//! returns, and between calls nothing runs. A name is looked up on the
//! runtime's pool of blocking threads, and a lookup the system is slow to
//! answer goes on there after the socket gave up on it. The runtime is shut
//! down without waiting for it, so neither a socket that did not open nor
//! one let go of holds its caller up past the policy's time.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use lunarlight_egress::Policy;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::{REDACTED, SecretText};
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket as _, WebSockets};
use tokio::runtime::Runtime;

/// A WebSocket each of whose calls blocks until it is done: text and
/// binary messages both ways, pings, and a close with a code.
///
/// Opening is held to the policy's `connect`, once over all of it: the
/// lookup of its name, the dial, a proxy, TLS and the handshake. A send, a
/// ping and a close are held to its `idle`, and a receive waits as long as
/// its caller says. It shows its URL withheld whole: a token may be in
/// its query as plain text as well as in a secret.
pub struct Blocking {
    // Let go of before the runtime it is registered with.
    socket: Box<dyn DynWebSocket>,
    runtime: Background,
    idle: Duration,
    url: SecretText,
}

impl Blocking {
    /// The socket `handshake` asks for, opened by `sockets` within
    /// `policy`'s `connect` and then held to its `idle`.
    ///
    /// # Errors
    ///
    /// What `sockets` refused it with, or `TimedOut` where it did not
    /// open in time.
    pub fn open<W: WebSockets>(
        sockets: &W,
        handshake: Handshake,
        policy: &Policy,
    ) -> Result<Self, HttpError> {
        let url = handshake.url.clone();
        let unstarted = HttpError::new(
            UnansweredKind::Unconnected,
            &url,
            "no runtime could be started for it",
        );
        let runtime = Background::started().or(Err(unstarted))?;
        // Made inside the runtime, where a timer an adapter starts at once is
        // registered.
        let opened = runtime.within(policy.connect.get(), async {
            sockets.open(handshake).await
        });
        let socket = opened.unwrap_or_else(|| {
            Err(HttpError::new(
                UnansweredKind::TimedOut,
                &url,
                "it did not open in time",
            ))
        })?;
        Ok(Self {
            socket,
            runtime,
            idle: policy.idle.get(),
            url,
        })
    }

    /// Sends `text` as a text message, each secret in it as its value.
    ///
    /// # Errors
    ///
    /// Where the socket is closed, broke off, or took longer than `idle`.
    pub fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        let sent = self.runtime.within(self.idle, self.socket.send(text));
        self.waited(sent)
    }

    /// Sends `bytes` as a binary message.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send).
    pub fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        let sent = self
            .runtime
            .within(self.idle, self.socket.send_binary(bytes));
        self.waited(sent)
    }

    /// Sends a ping, and answers whether it could.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send).
    pub fn ping(&mut self) -> Result<bool, HttpError> {
        let pinged = self.runtime.within(self.idle, self.socket.ping());
        self.waited(pinged)
    }

    /// What arrived next, waiting at most `wait`, or nothing where nothing
    /// arrived in that time. A receive given up on loses nothing.
    ///
    /// # Errors
    ///
    /// Where the socket broke off without a close.
    pub fn receive(&mut self, wait: Duration) -> Result<Option<Received>, HttpError> {
        self.runtime.within(wait, self.socket.receive()).transpose()
    }

    /// Closes it with `code`, waiting no longer than `idle`, and says
    /// nothing of how that went.
    pub fn close(&mut self, code: u16) {
        self.runtime.within(self.idle, self.socket.close(code));
    }

    /// How long a send, a ping or a close may wait.
    #[must_use]
    pub const fn idle(&self) -> Duration {
        self.idle
    }

    /// The URL it was opened to, which may carry a credential.
    #[must_use]
    pub const fn url(&self) -> &SecretText {
        &self.url
    }

    /// What a call held to `idle` came to: its answer, or that the time
    /// passed.
    fn waited<T>(&self, done: Option<Result<T, HttpError>>) -> Result<T, HttpError> {
        done.unwrap_or_else(|| {
            Err(HttpError::new(
                UnansweredKind::TimedOut,
                &self.url,
                Policy::IDLE_PASSED,
            ))
        })
    }
}

impl fmt::Debug for Blocking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Blocking")
            .field("url", &format_args!("{REDACTED}"))
            .field("idle", &self.idle)
            .finish_non_exhaustive()
    }
}

/// A runtime of one thread, shut down without waiting for the blocking
/// tasks it started when it is let go of.
struct Background(Option<Runtime>);

impl Background {
    /// A runtime on the caller's thread, with its clock and its I/O.
    fn started() -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()?;
        Ok(Self(Some(runtime)))
    }

    /// What `future` came to within `wait`, driven to its end, or nothing
    /// where the time passed first. A timer is registered with the runtime
    /// it is made in, so the timeout is made inside this one.
    fn within<F: Future>(&self, wait: Duration, future: F) -> Option<F::Output> {
        self.0.as_ref().and_then(|runtime| {
            runtime.block_on(async { tokio::time::timeout(wait, future).await.ok() })
        })
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}
