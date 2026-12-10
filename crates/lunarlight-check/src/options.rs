//! What the command line asks for.

use lunarlight_named::{Budget, nearest};

use crate::Smoke;

/// How the command is written.
pub const USAGE: &str = "usage: lunarlight-check smoke [--manifest <file>] [--sarif <file>] [--no-typos] [--no-workflows] [-- <command>...]";

/// The tiers this checks.
const TIERS: [&str; 1] = ["smoke"];

/// The options of `smoke`.
const SMOKE_OPTIONS: [&str; 5] = [
    "--manifest",
    "--sarif",
    "--no-typos",
    "--no-workflows",
    "--",
];

/// The manifest read where none is named: the kit's, at the root of the
/// repository the kit is checked out from.
pub const MANIFEST: &str = ".github/tools.json";

/// What one run is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The manifest of the tools' pins, relative to the directory checked.
    pub manifest: String,
    /// Where the SARIF log is written, relative to the directory checked,
    /// if anywhere.
    pub sarif: Option<String>,
    /// What the smoke tier runs.
    pub smoke: Smoke,
}

/// What `arguments`, the command line after the program's name, ask for,
/// or why they cannot be read, the usage with it. The first is the tier,
/// and `smoke` is the one there is. Every word after `--` is one of the
/// project's own commands. A tier or an option there is not is refused
/// with the one it most likely meant, where one is near it.
///
/// # Errors
///
/// What is wrong with the arguments, followed by [`USAGE`].
pub fn options<S: AsRef<str>>(arguments: &[S]) -> Result<Options, String> {
    let mut words = arguments.iter().map(AsRef::as_ref);
    match words.next() {
        Some("smoke") => {}
        Some(tier) => return Err(refused(tier, "no tier this checks", &TIERS)),
        None => return Err(USAGE.to_owned()),
    }
    let mut options = Options {
        manifest: MANIFEST.to_owned(),
        sarif: None,
        smoke: Smoke {
            typos: true,
            workflows: true,
            commands: Vec::new(),
        },
    };
    while let Some(word) = words.next() {
        match word {
            "--manifest" => options.manifest = file(word, words.next())?,
            "--sarif" => options.sarif = Some(file(word, words.next())?),
            "--no-typos" => options.smoke.typos = false,
            "--no-workflows" => options.smoke.workflows = false,
            "--" => {
                options.smoke.commands = words.by_ref().map(str::to_owned).collect();
            }
            other => return Err(refused(other, "no option of `smoke`", &SMOKE_OPTIONS)),
        }
    }
    Ok(options)
}

/// Why `word` is refused, as `what`, with the one of `known` it most likely
/// meant, and the usage.
fn refused(word: &str, what: &str, known: &[&str]) -> String {
    match nearest(word, known.iter().copied(), Budget::STANDARD) {
        Some(meant) => format!("`{word}` is {what}; did you mean `{meant}`?\n{USAGE}"),
        None => format!("`{word}` is {what}\n{USAGE}"),
    }
}

/// The file the option `option` names, which is the word after it.
fn file(option: &str, named: Option<&str>) -> Result<String, String> {
    named
        .map(str::to_owned)
        .ok_or_else(|| format!("{option} names no file\n{USAGE}"))
}

#[cfg(test)]
mod tests;
