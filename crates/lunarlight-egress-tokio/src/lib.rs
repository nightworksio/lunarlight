//! Layer 3, edges, runtime adapter: connections held to the egress
//! policy, made with tokio and rustls, for native hosts.
//!
//! A mail server is spoken to over a stream that turns to TLS halfway, and
//! a chat service's gateway over a WebSocket kept open for days. Both are
//! connections `lunarlight-egress` holds to its policy as it holds a
//! request: this crate makes them, to the addresses the policy checked and
//! to nothing else, so it is where a runtime is allowed.
//!
//! [`client`] is all most applications take: one value that is a
//! `lunarlight_socket` `Dialer` and `WebSockets`, every connection it
//! makes held to a [`Policy`]. The halves it is made of are here as well,
//! for an application that looks names up its own way: [`TokioDialer`], which
//! connects, and [`SystemResolver`]. [`Blocking`] is a WebSocket for a
//! caller with no runtime of its own, each call blocking until it is done.
//!
//! [`TunnelProxy`] is the other side: a proxy whose clients ask for tunnels
//! with HTTP's `CONNECT`. Its `Tunnels` say whom it lets in: whoever sends
//! one of its logins, or anyone, and then bind it where its clients alone
//! reach it.
//!
//! Each tunnel is judged by a policy, dialled
//! to the addresses that were judged and copied both ways, every step
//! within a bound. It never leads back to this machine unless the policy
//! names the host, and what it tells its application of each connection
//! holds no secret. One client that keeps connecting can take every place
//! it has, unless [`TunnelBounds::per_client`] is set.
//!
//! What a connection made here keeps:
//!
//! - **The addresses the policy checked.** A dial held to addresses
//!   connects to one of them and looks no name up; one that is not held is
//!   refused where the policy checks names. The addresses are raced as RFC
//!   8305 races them: the families take turns, each attempt leads the next
//!   by 250 ms or until it fails, and the first to connect is taken, so an
//!   address that never answers costs a head start and not the whole wait.
//!   TLS checks the certificate for the dial's host, and sends that name.
//! - **The policy's TLS**: its roots or its pins, and the identity it
//!   shows, as `lunarlight-native` makes them for every native adapter.
//! - **Nothing read ahead.** A stream holds no byte it has not handed out,
//!   and `start_tls` refuses where the other side sent more than was read
//!   before TLS began, which a server or one in between may do to have it
//!   read as if it came over TLS.
//! - **A secret only once secured.** A stream or a socket writes no secret
//!   before it is secured, unless its dial or handshake allows cleartext,
//!   and a secret leaves only through the write, from a buffer wiped after.
//! - **A WebSocket within its bounds.** Its URL is read as
//!   `lunarlight_socket`'s `Handshake::place` reads it for every adapter,
//!   and its frames are read and written by `lunarlight_socket`'s `frame`,
//!   as every adapter over bytes has them: a message longer than the
//!   handshake allows closes the socket with `1009` before it is held
//!   whole, and is received as that close; text that is not UTF-8 closes
//!   it with `1007` and a frame a server may not send with `1002`, each
//!   said in the error the receive fails with; a ping is answered with its
//!   payload and received
//!   as a sign of life; a close is echoed. Each frame sent is masked with a
//!   key drawn for it, from this machine's source of random bytes or the
//!   one it is [told to draw from](TokioDialer::drawing). The handshake checks
//!   the server's answer to its key, takes a sub-protocol only where one
//!   offered is chosen and no extension, and refuses a redirect with its
//!   status. A send or a receive given up on halfway leaves the rest of its
//!   frame to the next, so no frame is cut into, and every buffer that held
//!   a secret or a message is wiped.
//! - **The policy's proxy.** A policy that names one reaches every host
//!   through it, but those `NO_PROXY` names, as a tunnel HTTP's `CONNECT`
//!   asks for, to the checked address where there is one. Which proxy, a
//!   `ws:` WebSocket's from `HTTP_PROXY` and every other connection's from
//!   `HTTPS_PROXY`, is `lunarlight-native`'s reading, as every native
//!   adapter's. Where the policy checks names, there always is an address:
//!   the proxy is asked for one and looks no name up, so it reaches what
//!   the policy checked and nothing else, and such a policy may keep
//!   connections out of internal addresses. Where it allows them, a dial
//!   held to no address asks the proxy for its name. A proxy is reached in
//!   the clear or over TLS of its own, its certificate checked against the
//!   policy's roots and never its pins, which are the host's, and shown no
//!   identity, which is for the host; the host's own TLS runs inside the
//!   tunnel. Who asks, a user and a password in the proxy's URL, is a
//!   secret: it is told a proxy over TLS, once that is up, and one reached
//!   in the clear whose URL carries a user is refused, as no policy sends
//!   a secret in the clear unasked, unless the policy sends proxy
//!   credentials in the clear: then it is told who asks in the clear.
//! - **One wait.** The dial, the proxy, TLS and a WebSocket's handshake
//!   are within the policy's `connect`, together, and `client`'s holds
//!   the lookup of the name within it as well, on [`SystemResolver`]'s
//!   timer. A read waits as long as its caller does: every read is
//!   cancel-safe, and a protocol races it against its own clock.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod blocking;
mod native;
mod race;
mod socket;
mod stream;
mod tunnels;
mod wire;

use lunarlight_egress::{Egress, Policy};

pub use blocking::Blocking;
pub use native::TokioDialer;
pub use tunnels::{TunnelBounds, TunnelEnd, TunnelHow, TunnelNote, TunnelProxy};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_native::clients::PerClient;
pub use lunarlight_native::{BuildError, SystemResolver};

/// Connections that are made where `policy` allows and nowhere else,
/// looking names up as this machine does.
///
/// # Errors
///
/// When the policy contradicts itself, or its roots, its identity or its
/// proxy cannot be read, as [`BuildError`] says.
pub fn client(policy: Policy) -> Result<Egress<TokioDialer, SystemResolver>, BuildError> {
    let native = TokioDialer::new(&policy)?;
    let resolver = SystemResolver::within(policy.connect.get());
    Ok(Egress::new(native, resolver, policy))
}
