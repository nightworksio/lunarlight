//! The application every host is held to, `lunarlight_moth::conformance`,
//! served as a Function app's custom handler, which `tests/conformance.mjs`
//! asks the shared suite of `vectors/moth/hosts/` over HTTP, as the
//! Functions host forwards a client's request.
//!
//! Its rate limit's buckets and the keys of its receipts are kept in
//! memory. It listens on a port of this machine that the machine hands
//! out, says which in its line `listening on …` on the standard error, and
//! is served until the script stops it.

use std::error::Error;
use std::future::pending;
use std::io::stderr;

use lunarlight_clock::SystemClock;
use lunarlight_log::Line;
use lunarlight_moth::conformance;
use lunarlight_moth_azure::Azure;
use lunarlight_rand::SystemRandom;
use lunarlight_store::{Limiter, MemoryKv, Once};
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let limiter = Limiter::new(MemoryKv::new(), SystemClock, vec!["limits".to_owned()]);
    let receipts = vec!["receipts".to_owned()];
    let once = Once::new(MemoryKv::new(), SystemClock, SystemRandom, receipts);
    let app = conformance::later(conformance::application(limiter, once)?)?;
    let app = conformance::waking(app)?.log(|line: &Line| line.write_to(stderr()));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    // The script forwards as a Functions host with a prefix does, and no
    // `host.json` is beside this.
    let azure = Azure::new().route_prefix("api");
    azure.serve_on(app, listener, pending()).await?;
    Ok(())
}
