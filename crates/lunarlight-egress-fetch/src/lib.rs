//! Layer 3, edges, runtime adapter: the egress policy carried out with
//! `fetch`, for Cloudflare Workers, and the requests of a page to its own
//! server.
//!
//! `client` is an [`Http`](lunarlight_http::Http) that checks
//! every request against a [`Policy`](lunarlight_egress::Policy) before it is
//! sent. It exists on `wasm32-unknown-unknown`, beside the JavaScript host that
//! has `fetch`: anywhere else this crate is empty.
//!
//! A policy's deadline over a request and every redirect it follows is kept,
//! on the host's `setTimeout`, and what is under way as it passes is aborted.
//!
//! `client_through` is the same client over a `fetch` it is handed: for a
//! host whose ports are handed in from JavaScript rather than found by name,
//! and for a test that hands in its own. What the policy refuses never
//! reaches it.
//!
//! It is a `StreamedHttp` too, as a page's client is: a body is read as it
//! arrives under the same policy, the idle counted only while a piece is
//! waited for, and one dropped before its end is aborted. A whole body is a
//! streamed one read to its end.
//!
//! # What cannot be kept here
//!
//! A Worker has no socket, only `fetch`, and `fetch` looks names up, trusts
//! certificates and connects by its own rules. So:
//!
//! - **A name that leads inward is not caught.** Only the host a URL spells is
//!   judged, and a policy has to say that this is enough, with
//!   [`Outward::NamesUnchecked`](lunarlight_egress::Outward::NamesUnchecked).
//! - A policy with pins, further roots or a proxy is refused, and so is a
//!   request held to addresses.
//! - The time a connection may take to open is not counted apart. It is part
//!   of the whole, which is kept to the end of the body, and of the idle,
//!   the longest the head of an answer or the next part of its body is
//!   waited for.
//! - `fetch` sends no `GET` or `HEAD` that has a body, so one is refused.
//! - `fetch` decompresses. The body is the one it decoded, and is what the most
//!   bytes are counted of.
//! - workerd reads a header's bytes as UTF-8 and hands over the text, so a
//!   byte past ASCII that is no part of a character is U+FFFD, where Fetch
//!   reads each byte as the character of its own number.
//!
//! # In a page
//!
//! `page` is an `Http` over the same `fetch` for an app that runs in a
//! browser, held to the origin the page came from, which `page_origin` names.
//! It sends the browser's cookies of that origin along, gives a request up by
//! its two time limits, and aborts one whose future is dropped, as one that is
//! asked anew or whose page is left is. `lunarlight-client` asks an
//! application's API through it.
//!
//! - A browser that says it is offline sends nothing, and the request is
//!   unconnected, but where the page came from this machine itself, whose
//!   programs are reached without a network. One that failed on its way may have been acted on.
//! - A redirect is not followed, and a page is not shown where it leads: the
//!   request is broken off.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod fetch;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod limits;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod page;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod timer;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use fetch::{FetchHttp, client, client_through};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use page::{PageHttp, page, page_origin};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use timer::FetchTimer;
