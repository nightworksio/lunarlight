//! Layer 3, edges, host: a future run by its own request among the others of
//! an isolate of Cloudflare Workers, and let go of where that request is gone.
//!
//! An isolate takes many requests at once, and one may wait for another: for a
//! turn at a lock or a gate the whole Worker shares, for a value or a token
//! another is asking for. The runtime cancels one that has nothing of its own
//! under way, lets none use what belongs to another, and never drops what a
//! request it cut still held, so that a lock one held is held for good.
//!
//! `apart` runs a future so that none of that is felt: in the turn of its own
//! request, with a beat of its own, and dropped by another's beat, some two
//! seconds later, where its request is gone. Nothing that waits knows of it: it
//! holds for everything that waits by a waker.
//!
//! # Where a Worker needs it
//!
//! Wherever a `static`, or anything else that outlives a request, holds one of
//! these, and two requests may wait for it:
//!
//! - `lunarlight-lock`'s `Lock`, `Line` and `Keyed`;
//! - `lunarlight-pace`'s `AtOnce`, `Pace` and `Gate`;
//! - `lunarlight-cache`'s `Cache`, whose readers wait for the one that works a
//!   value out;
//! - `lunarlight-oauth`'s `ProviderKeys`, whose tokens wait for the one that asks
//!   the provider.
//!
//! Hand it the whole of an event's work, and not the wait alone:
//!
//! ```ignore
//! use lunarlight_apart::apart;
//! use wasm_bindgen_futures::future_to_promise;
//!
//! pub fn fetch(request: web_sys::Request) -> js_sys::Promise {
//!     future_to_promise(apart(async move { answered(request).await }))
//! }
//! ```
//!
//! A call of a Durable Object is handed to `apart_in_object`, as an object's
//! timers wait while it reads its storage. The hosts of `lunarlight-moth` run
//! every event through the two themselves.
//!
//! It needs a compatibility date of 2024-10-14 or later. A text, a token, a key
//! or a row one request fetched may be kept for the others; a body, a socket, a
//! stream or a response may not, as the runtime holds each to its request. In a
//! process, which has one turn for everything and cuts nothing, `apart` is the
//! future it is given and nothing more.
//!
//! It is a host crate: it reaches the runtime's timers and promises, so no core
//! crate names it. It is there on `wasm32-unknown-unknown` alone, and is empty on
//! any other target.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod apart;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod turns;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::turns::{apart, apart_in_object};
