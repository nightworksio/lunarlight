//! Bindings: the engines of Lunarlight as a WebAssembly component, for every
//! language and host that speaks WIT.
//!
//! The world is in `wit/`: an interface for each component
//! `lunarlight-bridge` carries, with a record, a variant or a resource for
//! each value. What each function does and refuses is written there. This
//! crate is the glue between it and the bridge, which holds every decision.
//!
//! A credential is a `secret`, a resource nothing shows, which leaves
//! through `expose` alone. A redactor, a verified delivery, a tracer and
//! whatever else has a life is a resource too, and its memory is freed when
//! its handle is dropped.
//!
//! Every failure carries `said`, of the interface of that name: what its
//! engine's error said in no language, for a caller that says it in a
//! language of its own. Its first message is the one said, and a message
//! given to another is named by its place among them. A private argument
//! has no value.
//!
//! An instant is a record of whole milliseconds, of the interface `time`, so
//! that no count of seconds is taken for one, and a length of time is whole
//! seconds. A count past the year 9999, or before the year -9999, is refused.
//! How long a span lasted is told to the nanosecond, as `said.lasting`.
//!
//! # The questions an engine asks
//!
//! An engine may need what only the host can answer: whether a delivery was
//! seen before, or what a name stands for. The world imports nothing for
//! it, so a component is composed with no store and no resolver it does not
//! use. A function that may ask answers a variant, `done` with its result
//! or `asks` with a resource that says what it asks. Its `answer` takes it on
//! to the next, and a resource that is dropped ends what it asked for.
//!
//! # A fault
//!
//! No engine panics on purpose. One that does traps, as WebAssembly cannot
//! unwind, and its host ends the instance: nothing it held can be used
//! again. What the panic said is written nowhere.
//!
//! # Building it
//!
//! `just wit` builds the component and answers every vector through it.
//! The component is the crate `lunarlight-wit-component`, which exports
//! what this crate implements. The code wit-bindgen writes for an export
//! holds `unsafe`, which this crate forbids.
//!
//! ```sh
//! cargo build --release -p lunarlight-wit-component --target wasm32-wasip2
//! ```
//!
//! This crate exists on `wasm32-wasip2` alone: anywhere else it is empty,
//! so a workspace that names it builds.
//!
//! # Versions
//!
//! The WIT package has a version of its own, `nightworksio:lunarlight@0.1.0`.
//! `wit/world.wit` says what breaks it, a field more in a record among it,
//! and `carried.versions` which version of each engine a component holds.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

#[macro_use]
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod bound;
#[macro_use]
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod crossing;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod carried;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod cassette;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod cloudevents;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod doctor;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod egress;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod hls;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod http;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod locale;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod messageformat;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod openid;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod placed;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod problem;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod quiet;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod redact;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod said;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod schedule;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod secret;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod session;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod shapes;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod statement;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod token;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod trace;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod webauthn;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod webhook;

/// What the macro writes over the world: its types, and the macro that
/// exports an implementation of it.
///
/// It exports every function but `secret.expose`: what wit-bindgen's export
/// answers is freed with the credential still in it, so
/// `lunarlight-wit-component` exports that one by hand, and wipes it.
#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[doc(hidden)]
pub mod bindings {
    bound! {
        world: "lunarlight",
        path: "wit",
        pub_export_macro: true,
        skip: ["[method]secret.expose"],
    }
}

#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[doc(hidden)]
pub use secret::Held;

/// What implements the world, for [`bindings`]' macro to export.
#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[derive(Debug, Clone, Copy)]
pub struct Component;
