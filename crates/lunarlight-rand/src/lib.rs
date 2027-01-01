//! Layer 0, base: the port a component draws random bytes through.
//!
//! A webhook id, a nonce and a fake identifier all need randomness, and each
//! host supplies it differently: the operating system natively, the Web
//! Crypto API in a Worker. The port lets a component ask for bytes without
//! knowing which host it is on, and lets a test supply bytes it chose.
//!
//! # Drawing a token
//!
//! A component takes the port, and the application hands it the host's
//! source. Here an API token is drawn: 32 bytes, written in hex.
//!
//! ```
//! use lunarlight_rand::{Random, RandomError};
//!
//! /// A token no one can guess, for a link or a key a person is sent.
//! fn token(random: &impl Random) -> Result<String, RandomError> {
//!     let bytes = random.bytes(32)?;
//!     Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
//! }
//! # #[cfg(not(feature = "system"))]
//! # fn main() {}
//! # #[cfg(feature = "system")]
//! # fn main() -> Result<(), RandomError> {
//!
//! // The host's own source, which the `system` feature turns on.
//! let sent = token(&lunarlight_rand::SystemRandom)?;
//! assert_eq!(sent.len(), 64);
//! # Ok(())
//! # }
//! ```
//!
//! A test hands `token` a source of its own, such as
//! `lunarlight-testkit`'s `FakeRandom`, and knows the token it gets.
//!
//! # What is here, and what is not
//!
//! - [`Random`], the port, and [`RandomError`], what it answers when the
//!   host has no bytes to give.
//! - [`SystemRandom`], the host's own source, through `getrandom`, with the
//!   `system` feature. It is the one thing in this crate that reaches
//!   outside the process.
//! - [`draw`], two bytes read as a number of 16 bits, or nothing where the
//!   host has none: the draw every component that spreads a wait at random
//!   takes, so each takes it alike.
//! - [`Undrawn`], a source that draws nothing, for a component generic
//!   over [`Random`] that is made in a way that needs no bytes. Asked for
//!   some after all, it refuses, as a source that holds too few does.
//! - No generator seeded from a few bytes, no ranges, no shuffling. Bytes
//!   are what a secret, a nonce and an id are made of, and a component that
//!   wants more builds it on the port.
//! - No fakes. A source that answers bytes a test chose is in
//!   `lunarlight-testkit`.
//!
//! # `SystemRandom` is the application's to name
//!
//! A component takes [`Random`] as a port and draws from what it is handed,
//! so it has no use for the host's source and does not name it. That source
//! is `getrandom`, which is a call to the host, and a core that keeps every
//! such call out of itself could not take a component that pulled it in.
//! So [`SystemRandom`] and `getrandom` are behind the `system` feature, off
//! by default, and the application that runs the components turns it on.
//!
//! # `SystemRandom` on wasm32
//!
//! `wasm32-wasip2` has `wasi:random`, and `SystemRandom` draws from it there
//! as it does from the operating system natively. `wasm32-unknown-unknown`
//! has no source of its own: from the target alone nothing says whether
//! JavaScript is beside the module.
//!
//! There `SystemRandom` draws from the JavaScript host's
//! `crypto.getRandomValues`, so `system` puts `wasm-bindgen` in the build,
//! and a wasm host without JavaScript cannot load what that produces.
//!
//! `js` is the same choice under the name every crate that reaches a
//! JavaScript host gives it. The application makes it, not a library
//! between it and this crate. The port itself is on every target, with no
//! feature.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod draw;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod random;
#[cfg(feature = "system")]
mod system;
mod undrawn;

pub use draw::draw;
pub use random::{Random, RandomError};
#[cfg(feature = "system")]
pub use system::SystemRandom;
pub use undrawn::Undrawn;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// what a source of random bytes answers with into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
