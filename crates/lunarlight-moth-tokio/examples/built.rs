//! An application that serves the files `lunarlight-bundle` wrote of an app,
//! which `.github/scripts/built.sh` has a browser open.
//!
//! The first line of its standard input names their directory. It listens on
//! a port of this machine that the machine hands out, says which in its line
//! `listening on …` on the standard error, and is served until the script
//! stops it.

use std::error::Error;
use std::future::pending;
use std::io::stdin;
use std::path::PathBuf;

use lunarlight_moth::App;
use lunarlight_moth_spa::AppSpa as _;
use lunarlight_moth_tokio::Server;
use lunarlight_spa::{List, Spa};
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
#[expect(
    clippy::disallowed_methods,
    reason = "an application reads the files of its own app"
)]
async fn main() -> Result<(), Box<dyn Error>> {
    let named = stdin().lines().next().ok_or("no directory is named")??;
    let directory = PathBuf::from(named);
    let read = |name: &str| std::fs::read(directory.join(name));
    let list = List::read(&String::from_utf8(read("list.json")?)?)?;
    let site = Spa::of(&list, |name| read(name).ok())?.path("/").site()?;
    let app = App::new(()).spa(site)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    Server::new().serve_on(app, listener, pending()).await?;
    Ok(())
}
