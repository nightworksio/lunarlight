//! Layer 0, base: the port a component draws random bytes through.
//!
//! A webhook id, a nonce and a fake identifier all need randomness, and each
//! host supplies it differently: the operating system natively, the Web
//! Crypto API in a Worker. The port lets a component ask for bytes without
//! knowing which host it is on, and lets a test supply bytes it chose.
//!
//! # What is here, and what is not
//!
//! - [`Random`], the port, and [`RandomError`], what it answers when the
//!   host has no bytes to give.
//! - [`SystemRandom`], the host's own source, through `getrandom`. It is the
//!   one thing in this crate that reaches outside the process.
//! - [`draw`], two bytes read as a number of 16 bits, or nothing where the
//!   host has none: the draw every component that spreads a wait at random
//!   takes, so each takes it alike.
//! - No generator seeded from a few bytes, no ranges, no shuffling. Bytes
//!   are what a secret, a nonce and an id are made of, and a component that
//!   wants more builds it on the port.
//! - No fakes. A source that answers bytes a test chose is in
//!   `lunarlight-testkit`.
//!
//! # `SystemRandom` on wasm32
//!
//! `wasm32-wasip2` has `wasi:random`, and `SystemRandom` draws from it there
//! as it does from the operating system natively. `wasm32-unknown-unknown`
//! has no source: from the target alone nothing says whether JavaScript is
//! beside the module, and `getrandom` refuses to compile for it until told.
//! So on that target `SystemRandom` does not exist, and `getrandom` is not
//! a dependency, unless the `js` feature is on. With it on, the bytes come
//! from `crypto.getRandomValues`. The application turns the feature on, not
//! a library between it and this crate: it puts `wasm-bindgen` in the build,
//! and a wasm host without JavaScript cannot load what that produces. The
//! port itself is on every target.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod draw;
mod random;
#[cfg(any(
    not(all(target_family = "wasm", target_os = "unknown")),
    feature = "js"
))]
mod system;

pub use draw::draw;
pub use random::{Random, RandomError};
#[cfg(any(
    not(all(target_family = "wasm", target_os = "unknown")),
    feature = "js"
))]
pub use system::SystemRandom;
