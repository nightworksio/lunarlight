//! What a native process gives the application, and how it serves it: a
//! key-value store kept in the database `DATABASE_URL` names.

use std::error::Error;

use lunarlight_moth_tokio::{Config, Host};
use lunarlight_secret::EnvSecrets;

use crate::app;

/// The key-value store of the database the notes are kept in.
const STORE: &str = "notes";

/// Serves the application until the process is told to stop: its
/// configuration read from the environment, its database opened, and the
/// table its store is kept in made as it starts.
///
/// # Errors
///
/// Where the configuration cannot be read, the database cannot be opened,
/// or the application cannot be built, started or served.
pub async fn served() -> Result<(), Box<dyn Error>> {
    let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
    let host = Host::open(config).await?;
    let notes = host.kv(STORE);
    let laid = notes.clone();
    let application = app(notes)?.starting("store", async move { laid.lay_out().await });
    host.serve(application).await?;
    Ok(())
}
