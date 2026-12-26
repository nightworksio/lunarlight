//! Layer 3, edges, runtime adapter: connections held to the egress
//! policy, made with a Cloudflare Worker's sockets and the WebSocket
//! its `fetch` opens.
//!
//! A mail server is spoken to over a stream that turns to TLS halfway, and
//! a chat service's gateway over a WebSocket kept open for days. In a
//! Worker the first is a socket of `cloudflare:sockets`' `connect()`, and
//! the second a `fetch` that asks for `Upgrade: websocket`.
//!
//! `client` makes both, a `lunarlight_socket` `Dialer` and `WebSockets` in
//! one value, every connection held to a
//! [`Policy`](lunarlight_egress::Policy) as far as a Worker lets it be. It
//! exists on `wasm32-unknown-unknown`, beside the JavaScript host: anywhere
//! else this crate is empty.
//!
//! `connect()` is handed over, not imported, so the module loads on any
//! host and a test or another host hands a function of the same shape. A
//! Worker's JavaScript takes it from `cloudflare:sockets`; Rust that runs
//! as the Worker imports it with `wasm-bindgen`, as a `static` of the
//! module `cloudflare:sockets`.
//!
//! # What cannot be kept here
//!
//! A Worker looks names up, trusts certificates and connects by its own
//! rules, as it does for `fetch`. So, as `lunarlight-egress-fetch` has it:
//!
//! - **A name that leads inward is not caught.** Only the host a dial or a
//!   handshake spells is judged, and a policy has to say that this is
//!   enough, with `Outward::NamesUnchecked`.
//! - A policy with a deadline over a request is refused, as no request is
//!   made here: a dial and a handshake are held to the policy's `connect`.
//! - A policy with pins, further roots, an identity or a proxy is refused,
//!   and so is a dial or a handshake held to addresses: the Worker would
//!   look its name up again.
//! - The platform refuses some places by itself: port 25, and addresses
//!   of its own network. Such a dial fails as the platform says.
//! - **A TLS that fails is told late.** The platform says TLS began as
//!   soon as `startTls()` is asked, and agrees it at the first read or
//!   write over it, so `start_tls` does not refuse a server that speaks no
//!   TLS. A handshake that fails fails the read or the write that waits on
//!   it, a secret's as well, and nothing goes out but over TLS.
//! - **A ping is not seen.** The platform answers a ping by itself and
//!   shows neither it nor a pong, so a socket never receives `Heard`, and
//!   its `ping` answers `false`: a protocol judges silence by what it says
//!   itself.
//!
//! # What a connection made here keeps
//!
//! - **The policy's wait.** A dial, its TLS and a WebSocket's handshake
//!   each open within the policy's `connect`; a read waits as long as its
//!   caller does.
//! - **Nothing read ahead across TLS.** A stream turns to TLS in place with
//!   `startTls()`. A read hands out what fits the caller's buffer and keeps
//!   the rest of its chunk for the next, so `start_tls` refuses where it
//!   holds any, or a read was begun and not answered: what it brought
//!   could not be told from what came over TLS. What the platform received
//!   and nobody read is the platform's, and never reaches the stream that
//!   is secured.
//! - **Cancel-safe reads.** A read or a receive given up on loses nothing:
//!   a read keeps the platform's pending answer for the next, and a
//!   WebSocket's messages wait in a queue until they are received.
//! - **A secret only once secured.** Every stream and socket is `Guarded`,
//!   as `lunarlight-egress` holds every connection it hands out, and a
//!   secret leaves only through the write.
//! - **A WebSocket within its bounds.** The platform hands a message over
//!   whole, so one longer than the handshake allows is measured before it
//!   is copied where it can be, and closes the socket with `1009`, received
//!   as that close. A Worker's socket takes every message as it comes,
//!   whether or not one is received, so what is waiting is held to the
//!   same bound in all, and past it the socket closes with `1009` as well,
//!   after what was held is received. What is dropped is wiped. A redirect
//!   answering the handshake is refused with its status, a sub-protocol is
//!   taken only where an offered one is chosen, and no header of the
//!   caller's stands in for the protocol's own, as every adapter has it.
//! - **A close is answered.** A close the other side sends is received
//!   with its code and answered with the same; one that ends without a
//!   close fails the receive.
//!
//! # The other end
//!
//! `accepted` takes the server's end of a WebSocket a Worker answers a
//! request's upgrade with, the one of a `WebSocketPair` it keeps, and hands
//! it over as the same `lunarlight_socket` `WebSocket`, held to the same
//! bound and answering a close the same way. No policy holds it, as
//! nothing is dialled: the client opened it.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod inbox;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod js;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod rules;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod socket;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod stream;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod workers;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use socket::accepted;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use workers::{Workers, client};
