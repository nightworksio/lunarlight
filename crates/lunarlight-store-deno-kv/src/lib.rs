//! Layer 3, edges, runtime adapter: the key-value port over Deno KV.
//!
//! [`DenoKv`] is a [`Kv`](lunarlight_store::Kv) over what `Deno.openKv()` answers.
//! It exists on `wasm32-unknown-unknown`, beside the Deno that has the store:
//! anywhere else this crate is empty.

#![forbid(unsafe_code)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod binding;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod stamp;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use binding::DenoKv;
