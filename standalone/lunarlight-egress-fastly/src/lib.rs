//! Layer 3, edges, runtime adapter: the egress policy carried out with
//! Fastly Compute's dynamic backends.
//!
//! `client` is an [`Http`](lunarlight_http::Http) that checks every request
//! against a [`Policy`](lunarlight_egress::Policy) before it is sent.
//!
//! It exists where a Compute service runs (`wasm32-wasip1`), and sends
//! through a backend it makes for each origin and each pair of limits, with
//! the `fastly` crate
//! (<https://docs.rs/fastly/0.13.3/fastly/backend/struct.BackendBuilder.html>).
//! Anywhere else this crate holds nothing a program can call.
//!
//! The service has to be allowed dynamic backends, which Fastly turns on
//! for it (<https://www.fastly.com/documentation/guides/integrations/backends/#dynamic-backends>):
//! without them every request is refused, and says so.
//!
//! It is a `StreamedHttp` too: a body is read as it arrives under the same
//! policy, and a whole body is a streamed one read to its end.
//!
//! # What cannot be kept here
//!
//! Fastly looks names up, trusts certificates and connects by its own rules.
//! So:
//!
//! - **A name that leads inward is not caught.** Only the host a URL spells is
//!   judged, and a policy has to say that this is enough, with
//!   [`Outward::NamesUnchecked`](lunarlight_egress::Outward::NamesUnchecked).
//! - A policy with pins, further roots, an identity or a proxy is refused,
//!   and so is a request held to addresses.
//! - The time a request may take is kept by Fastly up to the head of the
//!   answer, and asked after each part of the body. Fastly stops waiting
//!   between two parts only once as long as the whole has passed, so a body
//!   that stalls can take up to twice the time before it fails as one that
//!   timed out.
//! - A request blocks the program until it is answered, so nothing gives up
//!   one that follows redirects as a whole: a policy with a
//!   [`deadline`](lunarlight_egress::Policy::deadline) is refused.
//! - A request's `Content-Length` and `Transfer-Encoding` are Fastly's to
//!   write: its body is sent whole, with its length.
//!
//! # How it sends
//!
//! A backend is made once in a service's run for each origin and each pair
//! of limits, named by all of them, `1000ms 30000ms https://api.example:443`,
//! and found by that name after that.
//!
//! It connects to the host and port of the URL, sends that host as `Host`,
//! and over HTTPS checks the certificate against the host and names a
//! domain in the handshake. Every request is passed to the service, so no
//! answer is taken from Fastly's cache, and none is kept there.
//!
//! A backend found by its name is asked where it leads and what it sends
//! as `Host` before it is used: one that another part of the service made
//! under the name, and that leads to another origin or sends another
//! `Host`, is refused.
//!
//! One of the service's settings under the name is refused whatever it
//! tells, as Fastly does not tell how a backend checks a certificate or
//! what it names in the handshake.
//!
//! A backend another part of the program made under the name is trusted on
//! those two, and on how long it waits: Viceroy does not tell a backend's
//! timeouts, Fastly's SDK ends the program where a host does not, and the
//! limits lead the name, so a backend found by it was made with them.
//!
//! # Waiting
//!
//! A Compute service has no executor that waits for the host: Fastly
//! answers each call before the program runs on. A request is sent when
//! its future is first polled, and answered by then, under any executor,
//! and requests that are awaited together are sent one after the other.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod asked;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod error;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod fastly;

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use crate::fastly::{FastlyHttp, client};
