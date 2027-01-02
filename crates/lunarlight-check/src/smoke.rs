//! The smoke tier: what is checked before anything is built, as the kit's
//! smoke action checks it.

use lunarlight_doctor::{Finding, Report};

use crate::checks::{Tool, checked, commanded, failed, missing};
use crate::{Manifest, Tools, words};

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
    title: words::typos_title,
    holds: words::typos_holds,
    broken: words::typos_broken,
    means: words::typos_means,
    todo: words::typos_todo,
};

const ACTIONLINT: Tool = Tool {
    name: "actionlint",
    version: &["actionlint", "--version"],
    title: words::actionlint_title,
    holds: words::actionlint_holds,
    broken: words::actionlint_broken,
    means: words::actionlint_means,
    todo: words::actionlint_todo,
};

const ZIZMOR: Tool = Tool {
    name: "zizmor",
    version: &["zizmor", "--version"],
    title: words::zizmor_title,
    holds: words::zizmor_holds,
    broken: words::zizmor_broken,
    means: words::zizmor_means,
    todo: words::zizmor_todo,
};

const SHELLCHECK: Tool = Tool {
    name: "shellcheck",
    version: &["shellcheck", "--version"],
    title: words::shellcheck_title,
    holds: words::shellcheck_holds,
    broken: words::shellcheck_broken,
    means: words::shellcheck_means,
    todo: words::shellcheck_todo,
};

/// The smoke tier over the project `tools` run in: each check `smoke` asks
/// for, each whatever the one before it found, a tool the manifest pins held
/// to its pin first.
#[must_use]
pub fn smoke(tools: &Tools, manifest: &Manifest, smoke: &Smoke) -> Report {
    let mut report = Report::new(NAME);
    let none: [&str; 0] = [];
    if smoke.typos {
        report.push(
            TYPOS.name,
            (TYPOS.title)(),
            own(tools, manifest, &TYPOS, &none),
        );
    }
    if smoke.workflows {
        // actionlint and zizmor read GitHub's workflows, and a project of
        // another CI has none for them to read, which both take for a fault.
        let workflows = tools.directory().join(".github/workflows").is_dir();
        let read = |tool: &Tool, arguments: &[&str]| {
            if workflows {
                own(tools, manifest, tool, arguments)
            } else {
                Finding::skip(words::workflows_none())
            }
        };
        report.push(
            ACTIONLINT.name,
            (ACTIONLINT.title)(),
            read(&ACTIONLINT, &none),
        );
        report.push(ZIZMOR.name, (ZIZMOR.title)(), read(&ZIZMOR, &["."]));
        report.push(
            SHELLCHECK.name,
            (SHELLCHECK.title)(),
            scripts(tools, manifest),
        );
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
    let Some(ran) = tools.run("git", &["ls-files", "-z", "*.sh"]) else {
        return missing("git", &(SHELLCHECK.title)());
    };
    // The names alone, without a warning git writes to its standard error
    // beside them.
    let Some(listed) = ran.answer() else {
        return failed(
            Finding::fail(
                words::scripts_unlisted_what(),
                words::scripts_unlisted_means(),
                words::repository_todo(),
            ),
            &ran,
        );
    };
    let files: Vec<&str> = listed.split('\0').filter(|file| !file.is_empty()).collect();
    if files.is_empty() {
        Finding::skip(words::scripts_none())
    } else {
        own(tools, manifest, &SHELLCHECK, &files)
    }
}
