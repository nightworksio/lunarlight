//! Layer 3, edges, runtime adapter: the SQL port over Cloudflare D1.
//!
//! `D1` is a [`Sql`](lunarlight_store::Sql) over the binding a Worker has to its
//! database. It exists on `wasm32-unknown-unknown`, beside the JavaScript host that
//! has the binding: anywhere else this crate is empty.
//!
//! Every transaction is run by the database's primary, so its reads are never
//! old. A session of D1's Sessions API may read a replica, and is refused.

#![forbid(unsafe_code)]

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod batch;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod binding;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use binding::D1;
