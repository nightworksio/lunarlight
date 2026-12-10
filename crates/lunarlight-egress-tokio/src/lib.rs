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
//! for an application that looks names up its own way: [`Native`], which
//! connects, and [`SystemResolver`].
//!
//! What a connection made here keeps:
//!
//! - **The addresses the policy checked.** A dial held to addresses
//!   connects to one of them, in turn, and looks no name up; one that is
//!   not held is refused where the policy checks names. TLS checks the
//!   certificate for the dial's host, and sends that name.
//! - **The policy's TLS**: its roots or its pins, and the identity it
//!   shows, as `lunarlight-native` makes them for every native adapter.
//! - **Nothing read ahead.** A stream holds no byte it has not handed out,
//!   and `start_tls` refuses where the other side sent more than was read
//!   before TLS began, which a server or one in between may do to have it
//!   read as if it came over TLS.
//! - **A secret only once secured.** A stream or a socket writes no secret
//!   before it is secured, unless its dial or handshake allows cleartext,
//!   and a secret leaves only through the write, from a buffer wiped after.
//! - **A WebSocket within its bounds.** Its frames are read and written by
//!   `lunarlight_socket`'s `frame`, as every adapter over bytes has them: a
//!   message longer than the handshake allows closes the socket with
//!   `1009` before it is held whole, text that is not UTF-8 with `1007` and
//!   a frame a server may not send with `1002`, each said in the error the
//!   receive fails with; a ping is answered with its payload and received
//!   as a sign of life; a close is echoed. Each frame sent is masked with a
//!   key drawn for it, from this machine's source of random bytes or the
//!   one it is [told to draw from](Native::drawing). The handshake checks
//!   the server's answer to its key, takes a sub-protocol only where one
//!   offered is chosen and no extension, and refuses a redirect with its
//!   status. A send or a receive given up on halfway leaves the rest of its
//!   frame to the next, so no frame is cut into, and every buffer that held
//!   a secret or a message is wiped.
//! - **The policy's proxy.** A policy that names one reaches every host
//!   through it, as a tunnel HTTP's `CONNECT` asks for, to the checked
//!   address where there is one. Where the policy checks names, there
//!   always is: the proxy is asked for an address and looks no name up, so
//!   it reaches what the policy checked and nothing else, and such a
//!   policy may keep connections out of internal addresses. Where it
//!   allows them, a dial held to no address asks the proxy for its name.
//!   A proxy is reached in the clear or over TLS, its certificate checked
//!   as any host's is, and the host's own TLS runs inside the tunnel. Who
//!   asks, a user and a password in the proxy's URL, is a secret: it is
//!   told a proxy only over TLS, once that is up, and one reached in the
//!   clear whose URL carries a user is refused, as no policy allows a
//!   secret in the clear.
//! - **One wait.** The dial, the proxy, TLS and a WebSocket's handshake
//!   are within the policy's `connect`, together. A read waits as long as
//!   its caller does: every read is cancel-safe, and a protocol races it
//!   against its own clock.

#![forbid(unsafe_code)]

mod error;
mod head;
mod link;
mod native;
#[cfg(feature = "problem")]
mod problem;
mod proxy;
mod socket;
mod stream;
mod wire;

use lunarlight_egress::{Egress, Policy};

pub use error::BuildError;
pub use lunarlight_native::SystemResolver;
pub use native::Native;

/// Connections that are made where `policy` allows and nowhere else,
/// looking names up as this machine does.
///
/// # Errors
///
/// When the policy contradicts itself, or its roots, its identity or its
/// proxy cannot be read, as [`BuildError`] says.
pub fn client(policy: Policy) -> Result<Egress<Native, SystemResolver>, BuildError> {
    let native = Native::new(&policy)?;
    let resolver = SystemResolver::within(policy.connect);
    Ok(Egress::new(native, resolver, policy))
}
