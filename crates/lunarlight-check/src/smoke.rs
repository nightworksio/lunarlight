//! The smoke tier: what is checked before anything is built, as the kit's
//! smoke action checks it.

use std::ffi::OsStr;

use lunarlight_doctor::{Finding, Report};

use crate::{Manifest, Ran, Tools};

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

/// A tool of the tier, and what is said of what it finds.
struct Tool {
    program: &'static str,
    title: &'static str,
    holds: &'static str,
    broken: &'static str,
    means: &'static str,
    todo: &'static str,
}

const TYPOS: Tool = Tool {
    program: "typos",
    title: "Spelling",
    holds: "typos finds no misspelling",
    broken: "typos finds a misspelling",
    means: "a word is misspelt, or typos was not taught a word it does not know",
    todo: "correct the word, or teach it to typos in its configuration",
};

const ACTIONLINT: Tool = Tool {
    program: "actionlint",
    title: "Workflows",
    holds: "actionlint finds every workflow sound",
    broken: "actionlint finds a fault in a workflow",
    means: "a workflow fails or misbehaves where actionlint says",
    todo: "fix what actionlint names",
};

const ZIZMOR: Tool = Tool {
    program: "zizmor",
    title: "Workflow security",
    holds: "zizmor finds no weakness in the workflows",
    broken: "zizmor finds a weakness in a workflow",
    means: "a workflow can be turned against the repository where zizmor says",
    todo: "fix what zizmor names, or say beside it in the workflow why it is none",
};

const SHELLCHECK: Tool = Tool {
    program: "shellcheck",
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
    if smoke.typos {
        let none: [&str; 0] = [];
        report.push(
            TYPOS.program,
            TYPOS.title,
            checked(tools, manifest, &TYPOS, &none),
        );
    }
    if smoke.workflows {
        let none: [&str; 0] = [];
        report.push(
            ACTIONLINT.program,
            ACTIONLINT.title,
            checked(tools, manifest, &ACTIONLINT, &none),
        );
        report.push(
            ZIZMOR.program,
            ZIZMOR.title,
            checked(tools, manifest, &ZIZMOR, &["."]),
        );
        report.push(
            SHELLCHECK.program,
            SHELLCHECK.title,
            scripts(tools, manifest),
        );
    }
    for command in &smoke.commands {
        report.push("command", command.as_str(), commanded(tools, command));
    }
    report
}

/// What `tool` finds when run with `arguments`, once it is the version the
/// manifest pins, where it pins one.
fn checked<S: AsRef<OsStr>>(
    tools: &Tools,
    manifest: &Manifest,
    tool: &Tool,
    arguments: &[S],
) -> Finding {
    if let Some(pin) = manifest.pin(tool.program) {
        let Some(said) = tools.run(tool.program, &["--version"]) else {
            return missing(tool.program, tool.title);
        };
        let pinned = said
            .output()
            .split_whitespace()
            .any(|word| word.trim_start_matches('v') == pin.version());
        if !pinned {
            return Finding::fail(
                format!(
                    "the {} on the PATH says it is another version than the {} the manifest pins",
                    tool.program,
                    pin.version()
                ),
                "the checksum was of another version's download: the version a tool says it is \
                 is what is compared",
                format!("install the {} the manifest pins", tool.program),
            )
            .shown("said", said.output().trim().to_owned());
        }
    }
    match tools.run(tool.program, arguments) {
        None => missing(tool.program, tool.title),
        Some(ran) if ran.passed() => Finding::ok(tool.holds),
        Some(ran) => failed(Finding::fail(tool.broken, tool.means, tool.todo), &ran),
    }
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
                checked(tools, manifest, &SHELLCHECK, &files)
            }
        }
    }
}

/// What one of the project's commands found.
fn commanded(tools: &Tools, command: &str) -> Finding {
    match tools.run("sh", &["-c", command]) {
        None => missing("sh", "The project's commands"),
        Some(ran) if ran.passed() => Finding::ok(format!("`{command}` passes")),
        Some(ran) => failed(
            Finding::fail(
                format!("`{command}` fails"),
                "the project's own check of itself does not hold",
                "make it pass",
            ),
            &ran,
        ),
    }
}

/// A check whose tool is on no directory of the PATH.
fn missing(program: &str, title: &str) -> Finding {
    Finding::fail(
        format!("{program} is on no directory of the PATH"),
        format!("{title} cannot be checked"),
        format!("install {program}"),
    )
}

/// A failure, with what the tool said.
fn failed(finding: Finding, ran: &Ran) -> Finding {
    finding.shown("output", ran.output().trim().to_owned())
}
