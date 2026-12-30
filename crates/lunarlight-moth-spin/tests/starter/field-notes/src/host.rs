//! What Spin gives the application, and how Spin serves it: a key-value
//! store of Spin's, the one its manifest names `default`.
//!
//! It is written on `wasm32-wasip2` alone, where a Spin component runs;
//! the tests run the application natively, over a store in memory.
#![cfg(all(target_os = "wasi", target_env = "p2"))]

use std::convert::Infallible;
use std::error::Error;
use std::future::{Ready, ready};

use lunarlight_moth::App;
use lunarlight_moth_spin::{Backend, Config, Host};

use crate::{Context, app};

/// The key-value store the notes are kept in, as `spin.toml` names it.
const STORE: &str = "default";

/// How the component is run: over Spin's own SQLite, which the host keeps
/// its own tables in where the application asks it to.
fn config() -> Ready<Result<Config, Infallible>> {
    ready(Ok(Config::new(Backend::sqlite("default"))))
}

/// The application over the store `host` opens as [`STORE`]: Spin makes an
/// instance of the component for each request, and this for each.
fn served(host: &Host) -> Result<App<Context>, Box<dyn Error>> {
    app(host.kv(STORE)?)
}

lunarlight_moth_spin::export!(served, config);
