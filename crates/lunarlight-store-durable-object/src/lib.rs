//! Layer 3, edges, runtime adapter: the SQL port over the storage of a Cloudflare
//! Durable Object.
//!
//! [`DurableObject`] is a [`Sql`](lunarlight_store::Sql) over the SQLite database
//! an object has to itself, for the code that runs in the object. It exists on
//! `wasm32-unknown-unknown`, beside the JavaScript host that has the storage:
//! anywhere else this crate is empty.

#![forbid(unsafe_code)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod storage;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod transaction;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use storage::DurableObject;
