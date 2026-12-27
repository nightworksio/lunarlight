//! `lunarlight-ask`, the command: the crate's [`run`] over the process's
//! own arguments, environment and standard streams.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use lunarlight_ask::run;
use lunarlight_secret::EnvSecrets;

fn main() -> ExitCode {
    // An argument that is no text is read with its bytes replaced, and so
    // names nothing a service has.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let code = run(
        &arguments,
        &EnvSecrets::from_env(),
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    ExitCode::from(code)
}
