//! `lunarlight-shots`, the command: the crate's [`run`] over the process's
//! own arguments, its environment and the system's directory of temporary
//! files.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use lunarlight_shots::{Host, applications, run};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let named = |wanted: &str| {
        std::env::vars_os().find_map(|(name, value)| (name == wanted).then_some(value))
    };
    let path = named("PATH").unwrap_or_default();
    let applications = applications(cfg!(target_os = "macos"), named("HOME").as_deref());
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
