//! Layer 3, edges, runtime adapter: the SQL port over Cloudflare D1.
//!
//! `D1Sql` is a [`Sql`](lunarlight_store::Sql) over the binding a Worker has to its
//! database. It exists on `wasm32-unknown-unknown`, beside the JavaScript host that
//! has the binding: anywhere else this crate is empty.
//!
//! Every transaction is run by the database's primary, so its reads are never
//! old. A session of D1's Sessions API may read a replica, and is refused.
//!
//! D1 keeps a row of up to 2,000,000 bytes, `MOST_ROW`, which `most_bytes`
//! says, so a key-value store over it keeps a value of that less the rest of
//! its row.
//!
//! # Where its suites run
//!
//! The suites of every SQL database run over D1 inside workerd, under
//! Miniflare (`just workerd`), and in Node over a D1 made of Node's own
//! SQLite (`just node`), so a build with no workerd holds the binding to the
//! port too.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod batch;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod binding;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use binding::D1Sql;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
/// The most bytes of a row D1 keeps, and of a text or bytes in one: a
/// key-value store over it keeps a value of this less the rest of its row.
pub const MOST_ROW: usize = 2_000_000;
