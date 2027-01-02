//! Layer 3, edges, runtime adapter: the egress policy carried out with the
//! outgoing handler of `wasi:http`.
//!
//! `client` is an [`Http`](lunarlight_http::Http) that checks
//! every request against a [`Policy`](lunarlight_egress::Policy) before it is
//! sent. It exists on `wasm32-wasip2`, and sends through the host's `wasi:http`,
//! so it runs on any host of components that has one. Anywhere else this crate
//! is empty.
//!
//! It is a `StreamedHttp` too: a body is read as it arrives under the same
//! policy, the component waiting in the host for each piece as it is asked for,
//! and a whole body is a streamed one read to its end.
//!
//! # What cannot be kept here
//!
//! The host looks names up, trusts certificates and connects by its own rules.
//! So:
//!
//! - **A name that leads inward is not caught.** Only the host a URL spells is
//!   judged, and a policy has to say that this is enough, with
//!   [`Outward::NamesUnchecked`](lunarlight_egress::Outward::NamesUnchecked). Beneath
//!   it stands the host's own rule, where it keeps one, of the hosts a
//!   component may reach. A component that sends to URLs anybody else may
//!   choose needs one that leaves out what is internal, the host's own names
//!   for its components among it.
//! - A policy with pins, further roots or a proxy is refused, and so is a
//!   request held to addresses.
//! - The host may not time how long a connection takes to open. It is then part
//!   of the whole, which is kept to the end of the body.
//! - A request blocks the component until it is answered, so nothing gives up
//!   one that follows redirects as a whole: a policy with a
//!   [`deadline`](lunarlight_egress::Policy::deadline) is refused.
//!
//! # Waiting
//!
//! A component's executors each wait in a way of their own, and a wait made for
//! one fails under another. This one is made under none: the component waits in
//! the host until there is an answer. It runs under every executor, and
//! requests that are awaited together are sent one after the other.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod asked;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod error;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod http;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use http::{WasiHttp, client};
