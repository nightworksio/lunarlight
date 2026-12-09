//! `lunarlight-check`, the command: the crate's [`run`] over the process's
//! own arguments, environment and working directory.

#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;

use lunarlight_check::run;
use lunarlight_ci::Variables;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let variables: Variables = std::env::vars_os()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.to_string_lossy().into_owned(),
            )
        })
        .collect();
    ExitCode::from(run(
        &arguments,
        &variables,
        Path::new("."),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    ))
}
