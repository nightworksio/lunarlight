//! Layer 3, edges, runtime adapter: the SQL port over the storage of a Cloudflare
//! Durable Object, in the object and from a Worker.
//!
//! `DurableObject` is a [`Sql`](lunarlight_store::Sql) over the SQLite
//! database an object has to itself, for the code that runs in the object.
//!
//! `Reached` is one over the same database, for a Worker: each transaction
//! makes a stub of the object and calls a method of its class, `METHOD`
//! unless the Worker names another, which hands what it was given to
//! `DurableObject::answer`.
//!
//! The object runs the statements in its storage, all or none, and what it
//! answers, or why it did not, crosses back as it would have been answered
//! in the object.
//!
//! Each exists on `wasm32-unknown-unknown`, beside the JavaScript host that
//! has the storage and the binding: anywhere else this crate is empty.

#![forbid(unsafe_code)]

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
pub use reached::{METHOD, Reached};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use storage::DurableObject;
