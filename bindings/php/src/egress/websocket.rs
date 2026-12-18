//! `Lunarlight\Egress\WebSocket` and `BuildError`: a WebSocket opened
//! through the egress policy, blocking each call until it is done, as a
//! PHP script waits where it calls (ADR-0013).
//!
//! It opens through `lunarlight_egress_tokio::client`, the adapter a Rust
//! program takes, so a URL is judged, a name looked up once, a private
//! address refused, a proxy reached and TLS checked by that code. Each
//! socket owns a tokio runtime of one thread, the thread PHP runs on, which
//! its connection is registered with: every call drives one future to its
//! end and returns, and between calls nothing runs.

use std::time::Duration;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, WebSocket as _, WebSockets as _};
use tokio::runtime::Runtime;
use tokio::time::error::Elapsed;
use tokio::time::timeout;

use super::Policy;
use crate::entries::runtime_exception;
use crate::failure;
use crate::http::refusal::{Refusal, kinds, refusal};
use crate::http::{HttpError, held, withheld_url};
use crate::number::{count, whole};
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::socket::{Handshake, Received};
use crate::thrown::made_by_factories;

kinds!(
    /// Why no socket can be opened under a policy.
    BuildKind = "Lunarlight\\Egress\\BuildKind", default Unchecked, [
        /// The policy leaves names unchecked, which is for a host that
        /// cannot check them. This one can.
        Unchecked = "Unchecked": "unchecked",
        /// The policy names a proxy and keeps connections out of internal
        /// addresses where the proxy would be asked for a name.
        Proxied = "Proxied": "proxied",
        /// The proxy cannot be read, is not one a socket speaks to, or would
        /// be told who asks in the clear where the policy sends no
        /// credential so.
        Proxy = "Proxy": "proxy",
        /// The certificate authorities the policy adds cannot be read.
        Roots = "Roots": "roots",
        /// The certificate the policy shows, or its key, cannot be read.
        Identity = "Identity": "identity",
        /// The client cannot be set up as the policy asks.
        Unmade = "Unmade": "unmade",
    ]
);

refusal!(
    /// A policy no socket can be opened under: why, in the same words for
    /// every native client, and nothing of a proxy's URL or a key.
    BuildError = "Lunarlight\\Egress\\BuildError" extends runtime_exception "\\RuntimeException",
    of lunarlight_egress_tokio::BuildError, reason BuildKind
);

/// A WebSocket opened through the egress policy: text and binary messages
/// both ways, pings, and a close with a code.
///
/// Every call blocks until it is done. Opening is held to the policy's
/// `connect`, and a send, a ping and a close to its `idle`; a receive waits
/// for as long as its caller says. A ping from the other side is answered
/// by the socket itself and received as `heard`. A message received is
/// behind `data()`, and a dump shows the URL withheld. A socket is used in
/// the process that opened it.
#[php_class]
#[php(name = "Lunarlight\\Egress\\WebSocket")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct WebSocket(Option<Open>);

/// What an open socket holds: its runtime, the connection registered with
/// it, how long a send may wait, and its URL, which an error names withheld.
struct Open {
    runtime: Runtime,
    socket: Box<dyn DynWebSocket>,
    idle: Duration,
    url: SecretText,
}

#[php_impl]
impl WebSocket {
    /// A socket opened as `handshake` says, held to `policy`, or to the
    /// standard policy where none is given: the internet alone, directly,
    /// an internal address refused.
    ///
    /// # Errors
    ///
    /// A `BuildError` where no socket can be opened under the policy, and
    /// an `HttpError` where the policy refuses where the URL leads, or the
    /// socket could not be opened in time or was not accepted.
    pub fn open(handshake: &Handshake, policy: Option<&Policy>) -> Result<Self, PhpException> {
        let handshake = handshake.held()?.clone();
        let policy = match policy {
            Some(policy) => policy.held()?.clone(),
            None => lunarlight_egress::Policy::STANDARD,
        };
        let idle = policy.idle.get();
        let url = handshake.url.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .or(Err(failure::failed(
                "a WebSocket's runtime",
                "it could not be started",
            )))?;
        let socket = runtime.block_on(async {
            let client = lunarlight_egress_tokio::client(policy).map_err(BuildError::thrown)?;
            client.open(handshake).await.map_err(HttpError::thrown)
        })?;
        Ok(Self(Some(Open {
            runtime,
            socket,
            idle,
            url,
        })))
    }

    /// Sends `text`, a text, a `Secret` or a `SecretText`, as a text
    /// message, each secret in it as its value.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `text` is none of those, and an `HttpError`
    /// where the socket is closed, broke off, or took longer than the
    /// policy's `idle`.
    #[php(sensitive(text))]
    pub fn send(&mut self, text: &Zval) -> Result<(), PhpException> {
        let text = crate::secret::SecretText::of(text)?.0;
        let open = self.opened()?;
        let sent = within(&open.runtime, open.idle, open.socket.send(text));
        waited(sent, &open.url)
    }

    /// Sends `bytes` as a binary message.
    ///
    /// # Errors
    ///
    /// As `send()`.
    #[php(sensitive(bytes))]
    pub fn send_binary(&mut self, bytes: BinarySlice<u8>) -> Result<(), PhpException> {
        let bytes: &[u8] = bytes.into();
        let open = self.opened()?;
        let sent = within(
            &open.runtime,
            open.idle,
            open.socket.send_binary(bytes.to_vec()),
        );
        waited(sent, &open.url)
    }

    /// Sends a ping, and answers whether it could. The pong that answers
    /// it is received as `heard`.
    ///
    /// # Errors
    ///
    /// As `send()`.
    pub fn ping(&mut self) -> Result<bool, PhpException> {
        let open = self.opened()?;
        let pinged = within(&open.runtime, open.idle, open.socket.ping());
        waited(pinged, &open.url)
    }

    /// What arrived next, waiting at most `milliseconds`, or the policy's
    /// `idle` where it is left out; `null` where nothing arrived in that
    /// time. A receive given up on loses nothing, and the socket stays
    /// open.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `milliseconds` is below 0, and an `HttpError`
    /// where the socket broke off without a close.
    pub fn receive(&mut self, milliseconds: Option<i64>) -> Result<Option<Received>, PhpException> {
        let wait = milliseconds
            .map(|milliseconds| count(milliseconds, "a wait in milliseconds"))
            .transpose()?
            .map(Duration::from_millis);
        let open = self.opened()?;
        let wait = wait.unwrap_or(open.idle);
        let received = within(&open.runtime, wait, open.socket.receive());
        received.map_or(Ok(None), |received| {
            received
                .map(|received| Some(Received::of(received)))
                .map_err(HttpError::thrown)
        })
    }

    /// Closes it with `code`, `1000` where all is done, or one the protocol
    /// gives a meaning of its own; a code a close may not carry is sent as
    /// none. Nothing is said of how that went, and nothing waits past the
    /// policy's `idle`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(defaults(code = 1000))]
    pub fn close(&mut self, code: i64) -> Result<(), PhpException> {
        let code = u16::try_from(code).unwrap_or_default();
        let open = self.opened()?;
        let closed = within(&open.runtime, open.idle, open.socket.close(code));
        closed.unwrap_or_default();
        Ok(())
    }

    /// What a dump shows: its URL withheld, and how long a send may wait in
    /// milliseconds.
    ///
    /// # Errors
    ///
    /// As `close()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let open = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("url", withheld_url(&open.url))?;
        shown.insert("idle", whole(open.idle.as_millis()))?;
        Ok(shown)
    }
}

impl WebSocket {
    /// The open socket.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    fn opened(&mut self) -> Result<&mut Open, PhpException> {
        self.0.as_mut().ok_or_else(crate::thrown::unmade_object)
    }
}

/// What `future` came to within `wait`, driven to its end on `runtime`. A
/// timer is registered with the runtime it is made in, so the timeout is made
/// inside it, where the one PHP calls from has no runtime.
fn within<F: Future>(runtime: &Runtime, wait: Duration, future: F) -> Result<F::Output, Elapsed> {
    runtime.block_on(async { timeout(wait, future).await })
}

/// What a send, a ping or a close came to within the policy's `idle`: its
/// answer, or the time it passed.
///
/// # Errors
///
/// An `HttpError` where it failed, or did not end in time.
fn waited<T>(
    done: Result<Result<T, lunarlight_http::HttpError>, Elapsed>,
    url: &SecretText,
) -> Result<T, PhpException> {
    let passed = || {
        let passed = lunarlight_egress::Policy::IDLE_PASSED;
        lunarlight_http::HttpError::new(UnansweredKind::TimedOut, url, passed)
    };
    done.unwrap_or_else(|_| Err(passed()))
        .map_err(HttpError::thrown)
}
