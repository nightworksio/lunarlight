//! `lunarlight-bundle`, the command: the crate's [`run`] over the process's
//! own arguments and environment.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use lunarlight_bundle::run;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    ExitCode::from(run(
        &arguments,
        &std::env::vars_os().collect(),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    ))
}
