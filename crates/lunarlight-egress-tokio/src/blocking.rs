//! A WebSocket for a caller with no runtime of its own, as an extension
//! of a scripting language is: each call blocks the thread it is made on
//! until it is done.
//!
//! The socket owns a runtime of one thread, which its connection is
//! registered with: a call drives one future to its end and returns, and
//! between calls nothing runs. The thread is the caller's, or one of the
//! call's own where the caller's has another runtime's handle entered, as
//! inside `spawn_blocking`. A name is looked up on the runtime's pool of blocking
//! threads, and a lookup the system is slow to answer goes on there after
//! the socket gave up on it. The runtime is shut down without waiting for
//! it, so neither a socket that did not open nor one let go of holds its
//! caller up past the policy's time.

use std::fmt;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Wake, Waker};
use std::time::Duration;

use lunarlight_egress::Policy;
use lunarlight_http::UnansweredKind;
use lunarlight_secret::{REDACTED, SecretText};
use lunarlight_socket::{
    DynWebSocket, Handshake, Received, SocketError, WebSocket as _, WebSockets,
};
use tokio::runtime::{Handle, Runtime};

/// A WebSocket each of whose calls blocks until it is done: text and
/// binary messages both ways, pings, and a close with a code.
///
/// Opening is held to the policy's `connect` by the sockets it is opened
/// by, as `client`'s are, once over the lookup of its name and all that
/// follows. A send, a ping and a close are held to its `idle`, and a
/// receive waits as long as its caller says. A call made on a thread that
/// drives an async runtime's tasks is refused, since it would block them
/// all; one made inside `spawn_blocking` or under `Handle::enter` blocks
/// only its caller. It shows its URL withheld whole: a token may be in its
/// query as plain text as well as in a secret.
pub struct Blocking {
    // Let go of before the runtime it is registered with.
    socket: Box<dyn DynWebSocket>,
    runtime: Background,
    idle: Duration,
    url: SecretText,
}

impl Blocking {
    /// The socket `handshake` asks for, opened by `sockets`, which hold its
    /// opening to their policy's `connect`, and then held to `policy`'s
    /// `idle`.
    ///
    /// # Errors
    ///
    /// What `sockets` refused it with, `TimedOut` where its handshake was not
    /// answered in time among them, or `Unconnected` where it is opened on a thread an
    /// async runtime runs, or no runtime could be started for it.
    pub fn open<W: WebSockets>(
        sockets: &W,
        handshake: Handshake,
        policy: &Policy,
    ) -> Result<Self, SocketError> {
        let url = handshake.url.clone();
        let runtime = Background::started();
        // Made inside the runtime, where a timer an adapter starts at once is
        // registered.
        let opened = runtime.run(async { sockets.open(handshake).await });
        let socket = opened.map_err(|why| unrun(&url, why))??;
        Ok(Self {
            socket,
            runtime,
            idle: policy.idle.get(),
            url,
        })
    }

    /// Sends `text` as a text message, each secret in it as its value.
    ///
    /// One that took longer than `idle` may still arrive, as what was written
    /// of it is finished first: the same message sent again may come twice.
    ///
    /// # Errors
    ///
    /// Where the socket is closed, broke off, or took longer than `idle`,
    /// and `Unconnected` where it is called on a thread an async runtime
    /// runs.
    pub fn send(&mut self, text: SecretText) -> Result<(), SocketError> {
        let sent = self.runtime.within(self.idle, self.socket.send(text));
        self.waited(sent)
    }

    /// Sends `bytes` as a binary message.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send).
    pub fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), SocketError> {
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
    pub fn ping(&mut self) -> Result<bool, SocketError> {
        let pinged = self.runtime.within(self.idle, self.socket.ping());
        self.waited(pinged)
    }

    /// What arrived next, waiting at most `wait`, or nothing where nothing
    /// arrived in that time. A receive given up on loses nothing.
    ///
    /// # Errors
    ///
    /// Where the socket broke off without a close, and as
    /// [`send`](Self::send) where it is called on a thread an async
    /// runtime runs.
    pub fn receive(&mut self, wait: Duration) -> Result<Option<Received>, SocketError> {
        let received = self.runtime.within(wait, self.socket.receive());
        received.map_err(|why| unrun(&self.url, why))?.transpose()
    }

    /// Closes it with `code`, waiting no longer than `idle`, and says
    /// nothing of how that went: on a thread an async runtime runs, it is
    /// not closed.
    pub fn close(&mut self, code: u16) {
        let closed = self.runtime.within(self.idle, self.socket.close(code));
        closed.unwrap_or_default();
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

    /// What a call held to `idle` came to: its answer, that the time
    /// passed, or why it could not be made.
    fn waited<T>(&self, done: Ran<Option<Result<T, SocketError>>>) -> Result<T, SocketError> {
        done.map_err(|why| unrun(&self.url, why))?
            .unwrap_or_else(|| {
                Err(SocketError::new(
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

/// What a call came to, or why it could not be made.
type Ran<T> = Result<T, &'static str>;

/// That a call on the socket to `url` could not be made, for `why`.
fn unrun(url: &SecretText, why: &str) -> SocketError {
    SocketError::new(UnansweredKind::Unconnected, url, why)
}

/// A runtime of one thread, or none where it could not be started, shut
/// down without waiting for the blocking tasks it started when it is let
/// go of.
struct Background(Option<Runtime>);

impl Background {
    /// A runtime on the caller's thread, with its clock and its I/O.
    fn started() -> Self {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build();
        Self(runtime.ok())
    }

    /// What `future` came to, driven to its end, or why it cannot be.
    ///
    /// Where no runtime's handle is entered, it is driven on the caller's
    /// thread. Where one is, it is driven on a thread of its own while the
    /// caller's waits: the caller may block, and nothing of the other
    /// runtime is needed. Tokio refuses a `block_on` with a panic only on a
    /// thread inside a runtime, which the thread a multi-threaded runtime's
    /// `block_on` runs on is; inside `spawn_blocking` or `block_in_place`,
    /// or under `Handle::enter`, it would run. But the one check there is,
    /// [`drives_tasks`], cannot tell that `block_on`'s thread from these, so
    /// all of them take a thread of their own. Only on a thread that drives
    /// a runtime's tasks is it refused, since blocking there stops every
    /// task of that runtime, the one at the other end of the socket among
    /// them, perhaps.
    fn run<F>(&self, future: F) -> Ran<F::Output>
    where
        F: Future + Send,
        F::Output: Send,
    {
        let runtime = self
            .0
            .as_ref()
            .ok_or("no runtime could be started for it")?;
        if Handle::try_current().is_err() {
            return Ok(runtime.block_on(future));
        }
        if drives_tasks() {
            return Err("it was called on a thread an async runtime runs, which it would block");
        }
        let driven = std::thread::scope(|scope| scope.spawn(|| runtime.block_on(future)).join());
        // A panic of the work is the caller's, as where it ran on the
        // caller's thread.
        driven.map_or_else(|panicked| std::panic::resume_unwind(panicked), Ok)
    }

    /// What `future` came to within `wait`, or nothing where the time
    /// passed first. A timer is registered with the runtime it is made in,
    /// so the timeout is made inside this one.
    fn within<F>(&self, wait: Duration, future: F) -> Ran<Option<F::Output>>
    where
        F: Future + Send,
        F::Output: Send,
    {
        self.run(async { tokio::time::timeout(wait, future).await.ok() })
    }
}

/// Whether this thread drives an async runtime's tasks: a worker of a
/// multi-threaded runtime, or the thread a current-thread runtime's
/// `block_on` runs on.
///
/// Tokio says it of no thread outright. A yield is handed to the runtime
/// whose tasks the thread drives, which wakes it once it has polled the
/// others, and it is woken at once on any other thread, inside a
/// `block_in_place` among them. So one yield, polled once, tells the two
/// apart, and is let go of before anything else is polled.
fn drives_tasks() -> bool {
    let woken = Arc::new(Woken(AtomicBool::new(false)));
    let waker = Waker::from(Arc::clone(&woken));
    let mut yielded = pin!(tokio::task::yield_now());
    let pending = yielded
        .as_mut()
        .poll(&mut Context::from_waker(&waker))
        .is_pending();
    pending && !woken.0.load(Ordering::SeqCst)
}

/// Whether the yield of [`drives_tasks`] was woken.
struct Woken(AtomicBool);

/// A wake by reference, which a yield asks for, is one by a clone, as
/// [`Wake`] writes it.
impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}
