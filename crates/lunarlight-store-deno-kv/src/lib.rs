//! Layer 3, edges, runtime adapter: the key-value port over Deno KV.
//!
//! `DenoKv` is a [`Kv`](lunarlight_store::Kv) over what `Deno.openKv()` answers.
//! It exists on `wasm32-unknown-unknown`, beside the Deno that has the store:
//! anywhere else this crate is empty.
//!
//! A page of the keys under a prefix is a list Deno is asked to begin after the
//! cursor's key and to end one entry past the page, in Deno's own order: that of
//! the keys' parts, each compared byte by byte.
//!
//! A batch of up to 100 writes is one atomic operation, a check and a set or a
//! delete for each, and the check alone for a key that was only read. Deno says
//! only that a check failed, so each key is read after to name the one that
//! moved.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod binding;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod stamp;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use binding::DenoKv;
