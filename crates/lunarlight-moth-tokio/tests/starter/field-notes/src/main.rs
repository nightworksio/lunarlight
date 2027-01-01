//! The program: the application served by a native process, or its
//! contract written on the standard output.

use std::error::Error;
use std::io::Write;

use lunarlight_store::MemoryKv;

use field_notes::{app, host, openapi};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().nth(1).as_deref() == Some("contract") {
        let described = app(MemoryKv::new())?;
        let document = openapi(&described).unwrap_or_default();
        std::io::stdout().write_all(document.as_bytes())?;
        return Ok(());
    }
    Box::pin(host::served()).await
}
