//! `lunarlight-shots`, the command: the crate's [`run`] over the process's
//! own arguments, its PATH and the system's directory of temporary files.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use lunarlight_shots::run;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let path = std::env::vars_os()
        .find_map(|(name, value)| (name == "PATH").then_some(value))
        .unwrap_or_default();
    ExitCode::from(run(
        &arguments,
        &path,
        &std::env::temp_dir(),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    ))
}
