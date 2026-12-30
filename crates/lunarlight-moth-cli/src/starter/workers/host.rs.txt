//! What a Worker gives the application, and how Cloudflare Workers serve
//! it: a key-value store kept in the D1 database bound as `NOTES`.
//!
//! It is written on `wasm32-unknown-unknown` alone, where a Worker runs;
//! the tests run the application natively, over a store in memory.
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use std::error::Error;
use std::sync::Arc;

use lunarlight_moth_workers::{Env, Worker, serve};
use lunarlight_store::SqlKv;

use crate::{Context, app};

/// The binding of the D1 database the notes are kept in.
const DATABASE: &str = "NOTES";

/// The key-value store of that database the notes are kept in.
const STORE: &str = "notes";

/// The Worker over the database `env` binds as [`DATABASE`], whose table
/// is made as the isolate starts the application.
fn served(env: &Env) -> Result<Worker<Context>, Box<dyn Error>> {
    let notes = Arc::new(SqlKv::new(env.d1(DATABASE)?, STORE));
    let laid = Arc::clone(&notes);
    let application = app(notes)?.starting("store", async move { laid.lay_out().await });
    Ok(Worker::new(application))
}

serve!(served);
