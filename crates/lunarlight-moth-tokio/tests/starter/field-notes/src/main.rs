//! The program: the application served by a native process, or its
//! contract written on the standard output.

use std::error::Error;
use std::io::Write;

use lunarlight_moth_tokio::{Backend, Config, Host, Store};
use lunarlight_secret::EnvSecrets;

use field_notes::{app, openapi};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().nth(1).as_deref() == Some("contract") {
        let described = app(Store::open(&Backend::Memory).await?)?;
        let document = openapi(&described).unwrap_or_default();
        std::io::stdout().write_all(document.as_bytes())?;
        return Ok(());
    }
    let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
    let host = Host::open(config).await?;
    let served = app(host.store())?;
    host.serve(served).await?;
    Ok(())
}
