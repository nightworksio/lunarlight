//! Bindings: the engines of Lunarlight as one WebAssembly module, for
//! JavaScript hosts such as Cloudflare Workers.
//!
//! Each engine is behind a feature of its own name, so a Worker that only
//! verifies webhooks carries no redactor and no statement reader (SPEC 2.3):
//!
//! - `redact`: a redactor made from rules, its text, value and stream;
//! - `webhook`: verifying a delivery or a pushed token, and accepting it once;
//! - `statement`: detecting and reading a bank's export, and its self-check.
//!
//! What crosses into the module and out of it is JSON and bytes. A value of
//! the host is never read here, so what a JavaScript value means, such as a
//! `toJSON` or a `Date`, is settled by the TypeScript package that calls in,
//! in one place, the same way with and without this module. A failure is a
//! JavaScript `Error` whose `kind` is the name the kind has in every language.
//!
//! The engines answer the shared vectors through this module, by
//! `vectors.sh`. Off `wasm32-unknown-unknown` the module has no glue, and what
//! is left is the translation between JSON and the engines, which the suite
//! tests on the host.

#![forbid(unsafe_code)]

mod failure;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod js;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(feature = "statement")]
pub mod statement;
#[cfg(feature = "webhook")]
pub mod webhook;

pub use failure::Failure;
