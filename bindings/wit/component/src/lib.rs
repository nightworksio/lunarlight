//! The engines of Lunarlight as a WebAssembly component, built: the world
//! `lunarlight-wit` implements, exported.
//!
//! This is the crate a host runs. `lunarlight-wit` holds the glue between
//! the world and the bridge, and forbids `unsafe`. The code wit-bindgen
//! writes for an export holds `unsafe`, so it is written here, in a crate
//! that holds nothing else.
//!
//! ```sh
//! cargo build --release -p lunarlight-wit-component --target wasm32-wasip2
//! ```
//!
//! The component is `lunarlight_wit_component.wasm`. It exists on
//! `wasm32-wasip2` alone: anywhere else this crate is empty, so a workspace
//! that names it builds.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
use lunarlight_wit::Component;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
lunarlight_wit::bindings::export!(Component with_types_in lunarlight_wit::bindings);
