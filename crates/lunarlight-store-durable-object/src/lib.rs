//! Layer 3, edges, runtime adapter: the SQL port over the storage of a Cloudflare
//! Durable Object, in the object and from a Worker.
//!
//! `DurableObjectSql` is a [`Sql`](lunarlight_store::Sql) over the SQLite
//! database an object has to itself, for the code that runs in the object.
//! It keeps a row of up to 2 MB, `MOST_ROW`, which `most_bytes` says, so a
//! key-value store over it keeps a value of that less the rest of its row.
//!
//! `ReachedSql` is one over the same database, for a Worker: each transaction
//! makes a stub of the object and calls a method of its class, `METHOD`
//! unless the Worker names another, which hands what it was given to
//! `DurableObjectSql::answer`.
//!
//! The object runs the statements in its storage, all or none, and what it
//! answers, or why it did not, crosses back as it would have been answered
//! in the object.
//!
//! # Two versions at once
//!
//! While Cloudflare rolls a Worker out, a Worker of one version reaches an
//! object of another, either being the older. So what crosses between them is
//! changed only so that each side reads the other's:
//!
//! - A member may be added to an answer or an error. The other side passes over
//!   one it does not know, and reads one that is absent as nothing told: an
//!   object that tells no names of columns is answered with none.
//! - A member may be added to a statement only where an object that passes over
//!   it still does what was asked. What an older object must not run without
//!   knowing it is asked by a new word in `answers`, which it refuses before
//!   any statement runs.
//! - A new side an error `failed` on is read by an older Worker as a store that
//!   could not be reached, and a new kind of what a column `held` as an error
//!   that names no column.
//! - Nothing is taken away, renamed or given another meaning, and there is no
//!   further kind of value: a side reads one it does not know as bytes.
//!   `METHOD` keeps its name.
//!
//! `tests/crossed.mjs` keeps messages of an earlier commit as it wrote them,
//! and holds both sides to them.
//!
//! # Where it exists
//!
//! Each exists on `wasm32-unknown-unknown`, beside the JavaScript host that
//! has the storage and the binding: anywhere else this crate is empty.
//!
//! # Where its suites run
//!
//! The suites of every SQL database run over an object inside workerd, under
//! Miniflare (`just workerd`), and in Node over storage made of Node's own
//! SQLite (`just node`): in the object, from a Worker, and across two
//! versions. So a build with no workerd holds the binding to the port too.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod crossing;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod reached;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod storage;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod transaction;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod wire;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use reached::{METHOD, ReachedSql};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use storage::DurableObjectSql;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
/// The most bytes of a row an object's SQLite storage keeps, and of a text
/// or bytes in one: a key-value store over it keeps a value of this less
/// the rest of its row.
pub const MOST_ROW: usize = 2_000_000;
