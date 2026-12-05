//! Tooling, outside the layers: prints the crate lists the build steps need,
//! from the one table that places every crate.
//!
//! `just wasm` and the CI job build every core crate for wasm32, and the
//! vectors step reads which crates are engines. Both ask here, so a crate
//! that moves in the table moves in every step that reads it. `js` is
//! answered from the manifests too: it names the core crates that declare a
//! `js` feature, which the wasm32 step builds a second time with it on. It
//! reads the workspace in the directory it is started in.

#![forbid(unsafe_code)]

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use lunarlight_arch::{Workspace, table};

fn main() -> ExitCode {
    let workspace;
    let names: Vec<&str> = match std::env::args().nth(1).as_deref() {
        Some("core") => table::core_crates().collect(),
        Some("engines") => table::engines().collect(),
        Some("js") => match Workspace::read(Path::new(".")) {
            Ok(read) => {
                workspace = read;
                workspace.core_with_feature(&table::TABLE, "js")
            }
            Err(error) => {
                // Nothing is left to do when the reason cannot be written.
                let _ = writeln!(std::io::stderr(), "lunarlight-arch: {error}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            let usage = "usage: lunarlight-arch <core|engines|js>\n";
            // Nothing is left to do when the usage itself cannot be written.
            let _ = std::io::stderr().write_all(usage.as_bytes());
            return ExitCode::from(2);
        }
    };
    let mut out = std::io::stdout().lock();
    let written = names.iter().try_for_each(|name| writeln!(out, "{name}"));
    // A list that was cut short is no list: the step that asked fails.
    ExitCode::from(u8::from(written.is_err()))
}
