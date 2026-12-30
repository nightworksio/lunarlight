//! `lunarlight-shots`, the command: the crate's [`run`] over the process's
//! own arguments, its environment and the system's directory of temporary
//! files.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use lunarlight_shots::{Host, run};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let named = |wanted: &str| {
        std::env::vars_os().find_map(|(name, value)| (name == wanted).then_some(value))
    };
    let path = named("PATH").unwrap_or_default();
    // macOS keeps the program of an app off the PATH, in the app, which is
    // in `/Applications` or in the user's own.
    let applications: Vec<PathBuf> = if cfg!(target_os = "macos") {
        let own = named("HOME").map(|home| PathBuf::from(home).join("Applications"));
        std::iter::once(PathBuf::from("/Applications"))
            .chain(own)
            .collect()
    } else {
        Vec::new()
    };
    // A value that is no text is one no field can be filled with.
    let variable = |wanted: &str| named(wanted)?.into_string().ok();
    ExitCode::from(run(
        &arguments,
        Host {
            path: &path,
            applications: &applications,
            temp: &std::env::temp_dir(),
            variable: &variable,
        },
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    ))
}
