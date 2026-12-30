//! The program a function runs: the application served until Lambda's
//! runtime API is gone, and why it ended written to the function's log.

use std::process::ExitCode;

use field_notes::host;

fn main() -> ExitCode {
    let ended = host::served(|name| std::env::var(name).ok());
    eprintln!("{ended}");
    ExitCode::FAILURE
}
