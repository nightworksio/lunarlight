//! Layer 3, edges, runtime adapter: the key-value port over the key-value store
//! Spin gives a component.
//!
//! # Which store it is for
//!
//! **Spin's built-in store**: the SQLite store a component has as `default` unless
//! the runtime configuration says otherwise. There, of several writers that expect
//! the same, one wins, whether they make a key that never was, make one again that
//! was deleted, replace a value or delete it. `tests/component.rs` runs the suite of
//! every key-value store in Spin 4.3.0 over that store, lets several requests at
//! once do each of the four, and fails where one of those races has other than one
//! winner.
//!
//! **Not the stores Spin has over Redis, Azure Cosmos DB and AWS `DynamoDB`.** The
//! cell of a key is made by the host's count, and is read back as the eight bytes
//! the built-in store keeps a count as. A store that keeps a count another way
//! makes no key: the first write of each is refused, as
//! [`FailedKind::Refused`](lunarlight_store::FailedKind::Refused), and nothing is written
//! without protection. By the source of Spin 4.3.0 the one over Redis keeps a count
//! as text. None of the three is run by the tests of this crate.
//!
//! # How a write is made
//!
//! A key is two rows. Its **cell**, under the name of the key, is eight bytes: the
//! versionstamp of its value, or zeros where it has none. Its **value** is a row of
//! its own, whose name ends with that versionstamp.
//!
//! - **A write is a swap of the cell.** The value is written to a new row first,
//!   which nothing reads yet. Then the cell is written with the host's
//!   compare-and-swap, which writes only where the cell still holds what was read.
//!   Of the writers that read one cell, one swaps it.
//! - **A cell is made by the host's count.** The built-in store holds a row to what
//!   was read only where there was a row: one that was absent is written whatever is
//!   there by then. So no cell is written through a read of no row. The host's
//!   `increment`, by zero, is its one call that makes a row only where there is
//!   none, and the cell is swapped after it.
//! - **A cell is eight bytes whenever it is there.** In Spin 4.3.0 the built-in
//!   store stops where it is asked to count at a row of another length, and answers
//!   no call of any component until Spin is started again. So a value is never under
//!   the name of a key, and a row that something else wrote there is refused before
//!   the host is asked to count. **Give this crate a store of its own**: what writes
//!   rows under the names of its keys while it runs can still stop the host.
//!
//! Spin starts a component for each request, and several run at once. Within one of
//! them no call comes between two others.
//!
//! # What is here
//!
//! [`SpinKv`] is the store, over anything that has a [`Bucket`]. `Spin`, which
//! exists only on `wasm32-wasip2`, is a store of the host's, here with the host's
//! generator, which `lunarlight-rand` has with its `system` feature:
//!
//! ```ignore
//! let store = Spin::open("default")?;
//! let kv = SpinKv::new(store, SystemRandom);
//! ```
//!
//! `Spin` asks the host through `wasi:keyvalue@0.2.0-draft2`, its `store` and its
//! `atomics`, which Spin has beside a `key-value` interface of its own. That one
//! has no write that depends on what was read and no count, so nothing here calls
//! it. `wit/` describes the calls that are made.
//!
//! # What else is different about this store
//!
//! - **A versionstamp is eight random bytes**, which is what a cell holds. One key
//!   is written some billions of times before a versionstamp it had is as likely as
//!   not to come again.
//! - **A deleted key keeps its cell for ever.** The host has no delete that names
//!   what it deletes, and a cell is made once.
//! - **A write is three to five calls of the host, and a read is two.** A component
//!   that is stopped between the calls of a write may leave the row of a value that
//!   nothing reads. What a key holds is not changed by it.
//! - **A list reads the whole store's names.** The host has no list under a prefix,
//!   so [`list`](lunarlight_store::Kv::list) asks for every name, and then reads
//!   each key under the prefix by itself, deleted keys among them.
//! - **What reads the store without this crate** finds the cells and the rows of the
//!   values. A row under a name that is no key's is left alone.

#![forbid(unsafe_code)]

mod bucket;
mod cell;
mod key;
mod kv;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod spin;

pub use bucket::Bucket;
pub use kv::SpinKv;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use spin::Spin;
