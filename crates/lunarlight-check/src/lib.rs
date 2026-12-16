//! The quality baseline a project that builds on Lunarlight runs in its CI,
//! as one command: `lunarlight-check <tier>`, each tier the one of the
//! kit's reusable workflows by the same name, run as the kit runs it.
//!
//! ```text
//! lunarlight-check <tier> [--manifest <file>] [--sarif <file>] [<option>...]
//! ```
//!
//! ## smoke
//!
//! ```text
//! lunarlight-check smoke [--no-typos] [--no-workflows] [-- <command>...]
//! ```
//!
//! The checks Lunarlight's own gate runs before anything is built, as the
//! kit's smoke action runs them: the spelling (typos), the repository's
//! workflows (actionlint and zizmor) and scripts (shellcheck over every
//! script git tracks), and the project's own fast commands, each run by
//! `sh -c`, each whatever the one before it found.
//!
//! ## test
//!
//! ```text
//! lunarlight-check test [-- <command>...]
//! ```
//!
//! The project's suite, as the kit's test tier runs it: each command run by
//! `sh -c`, each whatever the one before it found, and `cargo test
//! --workspace --all-features --locked`, the default of the kit's Rust
//! workflow, where the project names none.
//!
//! ## The pins
//!
//! A tool the manifest of pins names is held to the version pinned there
//! before it runs, so what runs is what was read. The manifest is the kit's
//! `.github/tools.json`, the one its install script installs from, which
//! the command carries, or the one `--manifest` names, and a pin in it with
//! no SHA-256 is refused.
//!
//! ## What it found
//!
//! What a tier found is one `lunarlight-doctor` report: lines on the
//! standard output, annotations where the job runs on GitHub Actions or a
//! CI that sets its variables, the Markdown of the step's summary where the
//! job's CI names a file for one, as `lunarlight-ci` reads the job, and a
//! SARIF log for code scanning where `--sarif` names a file. It exits 1
//! where a check failed and 0 where none did, and 2 where it could not
//! look, or could not write what it found: an argument it cannot read, a
//! manifest it cannot read, or a summary or log it cannot write.
//!
//! It is a program above every layer of components, and names `ci` and
//! `doctor`. Reaching the host is its purpose: it reads its arguments, its
//! environment and the manifest, starts the tools, each with the PATH it
//! was found on, and writes the summary and the log.

#![forbid(unsafe_code)]

mod checks;
mod manifest;
mod options;
mod smoke;
mod suite;
mod tools;

use std::ffi::OsStr;
use std::fmt::Display;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use lunarlight_ci::{Ci, Job, Variables};
use lunarlight_doctor::ExitCodes;

pub use manifest::{KIT, Manifest, ManifestError, Pin};
pub use options::{Options, Tier, USAGE, options};
pub use smoke::{NAME, Smoke, smoke};
pub use suite::{SUITE, Test, test};
pub use tools::{Ran, Tools};

/// The code of a run that could not look, or could not write what it
/// found. The report's own codes are [`ExitCodes::FAILURES`].
pub const UNREAD: u8 = 2;

/// One run of the command: `arguments` after the program's name, read in
/// the job `variables` describe, over the project in `directory`, where a
/// file an argument names is resolved too. The report goes to `out`, and
/// why nothing could be checked to `err`. It answers the code the process
/// exits with.
pub fn run<S: AsRef<str>>(
    arguments: &[S],
    variables: &Variables,
    directory: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    match checked(arguments, variables, directory, out) {
        Ok(code) => code,
        Err(why) => {
            // Where even this cannot be written there is nowhere left to say
            // it, and the code says it.
            let _ = writeln!(err, "lunarlight-check: {why}");
            UNREAD
        }
    }
}

/// The run, or why it could not look or write.
fn checked<S: AsRef<str>>(
    arguments: &[S],
    variables: &Variables,
    directory: &Path,
    out: &mut impl Write,
) -> Result<u8, String> {
    let options = options(arguments)?;
    let manifest = match &options.manifest {
        None => Manifest::parse(KIT).map_err(|error| format!("the kit's manifest: {error}"))?,
        Some(named) => {
            let file = directory.join(named);
            std::fs::read_to_string(&file)
                .map_err(|error| format!("{} cannot be read: {error}", file.display()))
                .and_then(|text| {
                    Manifest::parse(&text).map_err(|error| format!("{}: {error}", file.display()))
                })?
        }
    };
    let tools = Tools::new(
        OsStr::new(variables.get("PATH").unwrap_or_default()),
        directory,
    );
    let report = match &options.tier {
        Tier::Smoke(asked) => smoke(&tools, &manifest, asked),
        Tier::Test(asked) => test(&tools, asked),
    };
    write(out, "the standard output", report.text())?;
    let job = Job::read(variables);
    if let Some(job) = &job {
        if matches!(
            job.ci(),
            Ci::GithubActions | Ci::ForgejoActions | Ci::GiteaActions
        ) {
            write(out, "the standard output", report.github())?;
        }
        if let Some(summary) = job.summary_file() {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(summary)
                .map_err(|error| format!("{summary} cannot be opened: {error}"))?;
            write(&mut file, summary, report.markdown())?;
        }
    }
    if let Some(sarif) = &options.sarif {
        let file = directory.join(sarif);
        std::fs::write(&file, report.sarif().to_string())
            .map_err(|error| format!("{} cannot be written: {error}", file.display()))?;
    }
    Ok(report.exit_code(ExitCodes::FAILURES))
}

/// `what` written to `to`, which `name` names where it cannot be.
fn write(to: &mut impl Write, name: &str, what: impl Display) -> Result<(), String> {
    write!(to, "{what}").map_err(|error| format!("{name} cannot be written: {error}"))
}
