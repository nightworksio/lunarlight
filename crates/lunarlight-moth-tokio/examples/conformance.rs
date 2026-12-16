//! The application every host is held to, `lunarlight_moth::conformance`,
//! served natively, which `tests/conformance.mjs` asks the shared suite of
//! `vectors/moth/hosts/` over HTTP.
//!
//! Its rate limit's buckets are kept in a database in memory. It listens on
//! a port of this machine that the machine hands out, says which in its
//! line `listening on …` on the standard error, and is served until the
//! script stops it.

use std::error::Error;
use std::future::pending;

use lunarlight_moth::conformance;
use lunarlight_moth_tokio::{Backend, Config, Host};
use lunarlight_store::Limiter;
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let host = Host::open(Config::new(Backend::Memory)).await?;
    let kv = host.kv("limits");
    let laid = kv.clone();
    let limiter = Limiter::new(kv, host.clock(), vec!["limits".to_owned()]);
    let app = conformance::application(limiter)?
        .starting("the limits' table", async move { laid.lay_out().await });
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    host.serve_on(app, listener, pending()).await?;
    Ok(())
}
