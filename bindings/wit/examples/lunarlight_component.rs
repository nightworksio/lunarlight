//! The component of the engines: what `lunarlight-wit` implements, exported.
//!
//! It is built for `wasm32-wasip2`, and is empty anywhere else.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
use lunarlight_wit::Component;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
lunarlight_wit::bindings::export!(Component with_types_in lunarlight_wit::bindings);
