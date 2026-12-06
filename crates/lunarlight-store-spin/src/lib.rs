//! Layer 3, edges, runtime adapter: the key-value port over the key-value store
//! Spin gives a component.
//!
//! # Warning: making a key is not protected on Spin's built-in store
//!
//! A [`Kv`](lunarlight_store::Kv) promises that of several writers that expect the
//! same, one wins. Here the host keeps that promise or nobody does: a row is written
//! with the host's compare-and-swap, which writes only where the row still holds what
//! was read. Every row starts with the versionstamp it was written at, sixteen random
//! bytes, so a row that was replaced and put back is still another row to the host.
//!
//! - **Replacing and deleting a value are protected.** One writer wins.
//! - **Making a key that was deleted is protected.** A deleted key keeps a row, and
//!   the write that makes it again replaces that row.
//! - **Making a key that never was is not protected on Spin's built-in store.** The
//!   SQLite store that Spin 4.3.0 gives a component as `default` writes a row that
//!   was absent when it was read whatever is there by then. Of several components
//!   that make one key at the same time, each may be answered a versionstamp, and
//!   the value of the last one stays. Where that would cost money or access, make
//!   the key before anything races for it, or choose another store. Once a key has
//!   a row, every write of it is protected.
//! - **The other stores are read, not run.** The source of Spin 4.3.0 refuses a row
//!   that appeared in its stores over Azure Cosmos DB and AWS `DynamoDB`, and watches
//!   the key in the one over Redis. None of them is run by the tests of this crate.
//!
//! Spin starts a component for each request, and several run at once. Within one of
//! them no call comes between another's read and write.
//!
//! `tests/component.rs` runs the suite of every key-value store in Spin, over its
//! built-in store, lets several requests race to replace one value, and counts how
//! often more than one of them made a key that never was.
//!
//! # What is here
//!
//! [`SpinKv`] is the store, over anything that has a [`Bucket`]. `Spin`, which
//! exists only on `wasm32-wasip2`, is a store of the host's:
//!
//! ```ignore
//! let store = Spin::open("default")?;
//! let kv = SpinKv::making_unprotected(store, SystemRandom);
//! ```
//!
//! `Spin` asks the host through `wasi:keyvalue@0.2.0-draft2`, its `store` and its
//! `atomics`, which Spin has beside a `key-value` interface of its own. That one
//! has no write that depends on what was read, so nothing here calls it. `wit/`
//! describes the calls that are made.
//!
//! # What else is different about this store
//!
//! - **A deleted key stays in the store for ever**, as a row of seventeen bytes. The
//!   host has no delete that names what it deletes, and one that names nothing would
//!   take the value another writer made there in between.
//! - **A list reads the whole store's names.** The host has no list under a prefix,
//!   so [`list`](lunarlight_store::Kv::list) asks for every name, and then for each
//!   row under the prefix by itself, deleted keys among them.
//! - **A row holds more than the value.** What reads the store without this crate
//!   finds the versionstamp before each value. A row that something else wrote under
//!   the name of a key is refused, and one under any other name is left alone.

#![forbid(unsafe_code)]

mod bucket;
mod key;
mod kv;
mod row;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod spin;

pub use bucket::Bucket;
pub use kv::SpinKv;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use spin::Spin;
