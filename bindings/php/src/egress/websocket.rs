//! `Lunarlight\Egress\WebSocket` and `BuildError`: a WebSocket opened
//! through the egress policy, blocking each call until it is done, as a
//! PHP script waits where it calls (ADR-0013).
//!
//! It is the adapter's `Blocking` socket, opened through
//! `lunarlight_egress_tokio::client`, the adapter a Rust program takes, so a
//! URL is judged, a name looked up once, a private address refused, a proxy
//! reached and TLS checked by that code. Each socket owns a runtime on the
//! thread PHP runs on, and neither a socket that did not open nor one PHP
//! frees waits for a lookup the system is slow to answer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use lunarlight_egress_tokio::Blocking;

use super::Policy;
use crate::entries::runtime_exception;
use crate::http::{HttpError, held};
use crate::number::{count, whole};
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::refusal::{Refusal, kinds, refusal};
use crate::socket::{Handshake, Received};
use crate::thrown::{made_by_factories, thrown_by_factories};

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
/// `connect`, once over the lookup of its name and all that follows, and
/// a send, a ping and a close to its `idle`; a receive waits for as long
/// as its caller says. A ping from the other side is answered by the
/// socket itself and received as `heard`. A message received is behind
/// `data()`, and a dump shows the URL withheld. A socket is used in the
/// process that opened it.
#[php_class]
#[php(name = "Lunarlight\\Egress\\WebSocket")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct WebSocket(Option<Blocking>);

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
        let sockets =
            lunarlight_egress_tokio::client(policy.clone()).map_err(BuildError::thrown)?;
        let socket = Blocking::open(&sockets, handshake, &policy).map_err(failed)?;
        Ok(Self(Some(socket)))
    }

    /// Sends `text`, a text, a `Secret` or a `SecretText`, as a text
    /// message, each secret in it as its value. One that took longer than the
    /// policy's `idle` may still arrive, so the same message sent again may come
    /// twice.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `text` is none of those, and an `HttpError`
    /// where the socket is closed, broke off, or took longer than the
    /// policy's `idle`.
    #[php(sensitive(text))]
    pub fn send(&mut self, text: &Zval) -> Result<(), PhpException> {
        let text = crate::secret::SecretText::of(text)?.0;
        self.opened()?.send(text).map_err(failed)
    }

    /// Sends `bytes` as a binary message.
    ///
    /// # Errors
    ///
    /// As `send()`.
    #[php(sensitive(bytes))]
    pub fn send_binary(&mut self, bytes: BinarySlice<u8>) -> Result<(), PhpException> {
        let bytes: &[u8] = bytes.into();
        let socket = self.opened()?;
        socket.send_binary(bytes.to_vec()).map_err(failed)
    }

    /// Sends a ping, and answers whether it could. The pong that answers
    /// it is received as `heard`.
    ///
    /// # Errors
    ///
    /// As `send()`.
    pub fn ping(&mut self) -> Result<bool, PhpException> {
        self.opened()?.ping().map_err(failed)
    }

    /// What arrived next, waiting at most `milliseconds`, or the policy's
    /// `idle` where it is left out; `null` where nothing arrived in that
    /// time. It waits in slices of [`SLICE`], and answers `null` as soon as
    /// PHP is asked to interrupt the script between two of them, so its
    /// time limit and a signal's handler take hold within a slice. A
    /// receive given up on loses nothing, and the socket stays open.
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
        let socket = self.opened()?;
        let mut left = wait.unwrap_or(socket.idle());
        loop {
            let slice = left.min(SLICE);
            if let Some(received) = socket.receive(slice).map_err(failed)? {
                return Ok(Some(Received::of(received)));
            }
            left = left.saturating_sub(slice);
            if left.is_zero() || interrupted() {
                return Ok(None);
            }
        }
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
        self.opened()?.close(code);
        Ok(())
    }

    /// What a dump shows: its URL withheld, and how long a send may wait in
    /// milliseconds.
    ///
    /// # Errors
    ///
    /// As `close()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let socket = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("url", socket.url().without_credentials())?;
        shown.insert("idle", whole(socket.idle().as_millis()))?;
        Ok(shown)
    }
}

/// Why the socket failed, thrown as the `HttpError` every failed connection is
/// in PHP.
fn failed(error: lunarlight_socket::SocketError) -> PhpException {
    HttpError::thrown(error.into())
}

/// How long a receive waits at a time before it looks whether PHP is asked
/// to interrupt the script: a native call reaches none of the points where
/// PHP looks, so a time limit or a signal waits for it.
const SLICE: Duration = Duration::from_millis(100);

/// Whether PHP is asked to interrupt the script, as its time limit and a
/// signal's handler ask it, which it does at the next instruction it runs.
fn interrupted() -> bool {
    let globals = ExecutorGlobals::get();
    let flag = (&raw const globals.vm_interrupt.value).cast_mut();
    // SAFETY: `flag` points at the executor's `vm_interrupt`, a
    // `zend_atomic_bool` laid out as a `bool` and only ever written
    // atomically, by PHP's timer and signal handlers among others; it lives
    // as long as the process, and the read guard keeps it in place for this
    // one load, which writes nothing.
    let flag = unsafe { AtomicBool::from_ptr(flag) };
    flag.load(Ordering::Relaxed)
}

impl WebSocket {
    /// The open socket.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    fn opened(&mut self) -> Result<&mut Blocking, PhpException> {
        self.0.as_mut().ok_or_else(crate::thrown::unmade_object)
    }
}
