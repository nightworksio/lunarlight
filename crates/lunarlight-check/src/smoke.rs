//! The smoke tier: what is checked before anything is built, as the kit's
//! smoke action checks it.

use lunarlight_doctor::{Finding, Report};

use crate::checks::{Tool, checked, commanded, failed, missing};
use crate::{Manifest, Tools};

/// The name a smoke report goes by, which titles its annotations.
pub const NAME: &str = "lunarlight-check smoke";

/// What the smoke tier runs: which of its own checks, and the project's
/// commands beside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Smoke {
    /// Whether the spelling is checked.
    pub typos: bool,
    /// Whether the repository's workflows and scripts are checked.
    pub workflows: bool,
    /// The project's own fast commands, each run by `sh -c`, whatever the
    /// one before it said.
    pub commands: Vec<String>,
}

const TYPOS: Tool = Tool {
    name: "typos",
    version: &["typos", "--version"],
    title: "Spelling",
    holds: "typos finds no misspelling",
    broken: "typos finds a misspelling",
    means: "a word is misspelt, or typos was not taught a word it does not know",
    todo: "correct the word, or teach it to typos in its configuration",
};

const ACTIONLINT: Tool = Tool {
    name: "actionlint",
    version: &["actionlint", "--version"],
    title: "Workflows",
    holds: "actionlint finds every workflow sound",
    broken: "actionlint finds a fault in a workflow",
    means: "a workflow fails or misbehaves where actionlint says",
    todo: "fix what actionlint names",
};

const ZIZMOR: Tool = Tool {
    name: "zizmor",
    version: &["zizmor", "--version"],
    title: "Workflow security",
    holds: "zizmor finds no weakness in the workflows",
    broken: "zizmor finds a weakness in a workflow",
    means: "a workflow can be turned against the repository where zizmor says",
    todo: "fix what zizmor names, or say beside it in the workflow why it is none",
};

const SHELLCHECK: Tool = Tool {
    name: "shellcheck",
    version: &["shellcheck", "--version"],
    title: "Scripts",
    holds: "shellcheck finds every script git tracks sound",
    broken: "shellcheck finds a fault in a script",
    means: "a script misbehaves where shellcheck says",
    todo: "fix what shellcheck names",
};

/// The smoke tier over the project `tools` run in: each check `smoke` asks
/// for, each whatever the one before it found, a tool the manifest pins held
/// to its pin first.
#[must_use]
pub fn smoke(tools: &Tools, manifest: &Manifest, smoke: &Smoke) -> Report {
    let mut report = Report::new(NAME);
    let none: [&str; 0] = [];
    if smoke.typos {
        report.push(TYPOS.name, TYPOS.title, own(tools, manifest, &TYPOS, &none));
    }
    if smoke.workflows {
        // actionlint and zizmor read GitHub's workflows, and a project of
        // another CI has none for them to read, which both take for a fault.
        let workflows = tools.directory().join(".github/workflows").is_dir();
        let read = |tool: &Tool, arguments: &[&str]| {
            if workflows {
                own(tools, manifest, tool, arguments)
            } else {
                Finding::skip("the project has no .github/workflows for it to read")
            }
        };
        report.push(ACTIONLINT.name, ACTIONLINT.title, read(&ACTIONLINT, &none));
        report.push(ZIZMOR.name, ZIZMOR.title, read(&ZIZMOR, &["."]));
        report.push(SHELLCHECK.name, SHELLCHECK.title, scripts(tools, manifest));
    }
    for command in &smoke.commands {
        report.push("command", command.as_str(), commanded(tools, command, &[]));
    }
    report
}

/// What `tool` finds when it is run by its own name with `arguments`.
fn own(tools: &Tools, manifest: &Manifest, tool: &Tool, arguments: &[&str]) -> Finding {
    checked(tools, manifest, tool, (tool.name, arguments), &[])
}

/// What shellcheck finds over every script git tracks.
fn scripts(tools: &Tools, manifest: &Manifest) -> Finding {
    match tools.run("git", &["ls-files", "-z", "*.sh"]) {
        None => missing("git", SHELLCHECK.title),
        Some(ran) if !ran.passed() => failed(
            Finding::fail(
                "git cannot list the scripts it tracks",
                "the scripts are not checked",
                "run the check in a git repository",
            ),
            &ran,
        ),
        Some(ran) => {
            // The names alone, without a warning git writes to its standard
            // error beside them.
            let files: Vec<&str> = ran
                .stdout()
                .split('\0')
                .filter(|file| !file.is_empty())
                .collect();
            if files.is_empty() {
                Finding::skip("git tracks no script")
            } else {
                own(tools, manifest, &SHELLCHECK, &files)
            }
        }
    }
}
