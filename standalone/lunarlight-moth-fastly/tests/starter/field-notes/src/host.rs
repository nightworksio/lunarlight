//! What Fastly Compute gives the application, and how a service serves it:
//! a key-value store kept in a Fastly KV store linked to the service.
//!
//! It is written on `wasm32-wasip1` alone, where a Compute program runs;
//! the tests run the application natively, over a store in memory.
#![cfg(all(target_arch = "wasm32", target_os = "wasi"))]

use std::error::Error;

use lunarlight_moth::App;
use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
use lunarlight_moth_fastly::serve;
use lunarlight_rand::SystemRandom;

use crate::{Context, app};

/// The KV store the notes are kept in, as the service is linked to it.
const STORE: &str = "notes";

/// The application over the KV store [`STORE`]. That one of two writers
/// that expect the same is answered rests on Fastly's word, as the store's
/// adapter says.
fn application() -> Result<App<Context>, Box<dyn Error>> {
    let store = Fastly::open(STORE)?;
    app(FastlyKv::overwrite_protection_unproven(store, SystemRandom))
}

/// Answers the request this run was started for: Fastly starts the
/// program for each.
pub fn served() {
    serve(application);
}
