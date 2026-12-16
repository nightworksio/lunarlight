//! The secrets tier: no secret in any commit, as the kit's secrets tier
//! reads the history.

use std::ffi::OsStr;

use lunarlight_doctor::Report;

use crate::checks::{Tool, checked};
use crate::kit::Kit;
use crate::{Manifest, Tools};

/// Which commits the secrets tier reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// What `git log` is handed to choose the commits read, as one word,
    /// or nothing for every commit.
    pub log_opts: Option<String>,
}

const GITLEAKS: Tool = Tool {
    name: "gitleaks",
    version: &["gitleaks", "--version"],
    title: "Secrets",
    holds: "gitleaks finds no secret in the commits read",
    broken: "gitleaks finds a secret in a commit",
    means: "a credential is in the history, where anyone who can read the repository can \
            read it, however the commits after it changed the file",
    todo: "revoke the credential and issue a new one, then take it out of the history, or \
           teach gitleaks in .gitleaks.toml why it is none",
};

/// The secrets tier over the project `tools` run in, with the kit's
/// scripts in `kit`: gitleaks, held to its pin, over the history of the
/// repository the project is in, by the kit's `kit-secrets.sh`, the script
/// the kit's secrets action runs.
#[must_use]
pub fn secrets(tools: &Tools, manifest: &Manifest, kit: &Kit, history: &History) -> Report {
    let mut report = Report::new("lunarlight-check secrets");
    let script = kit.script("kit-secrets.sh");
    let commits = history.log_opts.as_deref().unwrap_or_default();
    report.push(
        GITLEAKS.name,
        GITLEAKS.title,
        checked(
            tools,
            manifest,
            &GITLEAKS,
            ("bash", &[script.as_os_str()]),
            &[("LOG_OPTS", OsStr::new(commits))],
        ),
    );
    report
}
