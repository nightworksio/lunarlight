//! The application every host is held to, `lunarlight_moth::conformance`,
//! served natively, which `tests/conformance.mjs` asks the shared suite of
//! `vectors/moth/hosts/` over HTTP.
//!
//! Its rate limit's buckets and the keys of its receipts are kept in a
//! database in memory, and the files it serves in the directory the first
//! line of its standard input names. It listens on a port of this machine that the machine
//! hands out, says which in its line `listening on …` on the standard error,
//! and is served until the script stops it.

use std::error::Error;
use std::future::pending;
use std::io::{stderr, stdin};

use lunarlight_log::Line;
use lunarlight_moth::conformance;
use lunarlight_moth_files::conformance::serving;
use lunarlight_moth_tokio::{Backend, Config, Host};
use lunarlight_rand::SystemRandom;
use lunarlight_store::{Limiter, Once};
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let host = Host::open(Config::new(Backend::Memory)).await?;
    let kv = host.kv("kept");
    let laid = kv.clone();
    let limiter = Limiter::new(kv.clone(), host.clock(), vec!["limits".to_owned()]);
    let receipts = vec!["receipts".to_owned()];
    let once = Once::new(kv, host.clock(), SystemRandom, receipts);
    let root = stdin().lines().next().ok_or("no directory is named")??;
    let app = conformance::streaming(conformance::application(limiter, once)?)?;
    let app = conformance::waking(conformance::later(app)?)?;
    let app = app.log(|line: &Line| line.write_to(stderr()));
    let app = serving(app, host.files(root))?
        .starting("the store's table", async move { laid.lay_out().await });
    let app = conformance::holding(app)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    host.serve_on(app, listener, pending()).await?;
    Ok(())
}
