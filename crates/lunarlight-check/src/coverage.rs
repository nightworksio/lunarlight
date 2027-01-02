//! The coverage tier: the share of lines the suite runs, held to a floor,
//! as Lunarlight's own gate holds its workspace to one.

use std::ffi::OsStr;

use lunarlight_doctor::{Finding, Report, Status};

use crate::checks::{Tool, checked, commanded, failed, missing};
use crate::kit::Kit;
use crate::{Manifest, Tools, words};

/// What the coverage tier runs, and the floor it holds the report to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    /// The least share of lines run, in percent, as the command line wrote
    /// it: a number from 0 to 100.
    pub floor: String,
    /// The lcov report the suite leaves, relative to the directory checked.
    pub report: String,
    /// The project's commands, each run by `sh -c`, whatever the one before
    /// it said, which leave the report; or none, for cargo llvm-cov over
    /// the workspace.
    pub commands: Vec<String>,
}

impl Default for Coverage {
    fn default() -> Self {
        Self {
            floor: "100".to_owned(),
            report: "lcov.info".to_owned(),
            commands: Vec::new(),
        }
    }
}

const LLVM_COV: Tool = Tool {
    name: "cargo-llvm-cov",
    version: &["cargo", "llvm-cov", "--version"],
    title: words::suite_title,
    holds: words::suite_holds,
    broken: words::suite_broken,
    means: words::suite_means,
    todo: words::suite_todo,
};

/// The coverage tier over the project `tools` run in, with the kit's
/// scripts in `kit`: the suite run under coverage, by the project's
/// commands or by cargo llvm-cov, and then the report it left held to the
/// floor, every line counted as run where any instance of its function
/// runs it (`kit-coverage.py`, which Lunarlight's own `coverage.sh` reads
/// its workspace with). A report left by an earlier run is removed first,
/// so the one read is this run's.
#[must_use]
pub fn coverage(tools: &Tools, manifest: &Manifest, kit: &Kit, coverage: &Coverage) -> Report {
    let mut report = Report::new("lunarlight-check coverage");
    let file = tools.directory().join(&coverage.report);
    // A report that is not there is the one wanted.
    let _ = std::fs::remove_file(&file);
    let mut ran = true;
    if coverage.commands.is_empty() {
        let arguments = [
            "llvm-cov",
            "--workspace",
            "--all-features",
            "--locked",
            "--lcov",
            "--output-path",
            coverage.report.as_str(),
        ];
        let finding = checked(tools, manifest, &LLVM_COV, ("cargo", &arguments), &[]);
        ran = finding.status() == Status::Ok;
        report.push(LLVM_COV.name, (LLVM_COV.title)(), finding);
    }
    for command in &coverage.commands {
        let finding = commanded(tools, command, &[]);
        ran = ran && finding.status() == Status::Ok;
        report.push("command", command.as_str(), finding);
    }
    let floor = if !ran {
        Finding::skip(words::coverage_unread())
    } else if file.is_file() {
        held(tools, kit, coverage)
    } else {
        Finding::fail(
            words::coverage_gone_what(&coverage.report),
            words::coverage_gone_means(),
            words::coverage_gone_todo(),
        )
    };
    report.push("floor", words::title_coverage(), floor);
    report
}

/// What the report holds against the floor.
fn held(tools: &Tools, kit: &Kit, coverage: &Coverage) -> Finding {
    let script = kit.script("kit-coverage.py");
    let arguments = [
        script.as_os_str(),
        OsStr::new(&coverage.report),
        OsStr::new(&coverage.floor),
    ];
    match tools.run("python3", &arguments) {
        None => missing("python3", &words::title_coverage()),
        Some(said) if said.passed() => Finding::ok(words::coverage_holds(&coverage.floor))
            .shown("output", said.output().to_owned()),
        Some(said) => failed(
            Finding::fail(
                words::coverage_below_what(&coverage.floor),
                words::coverage_below_means(),
                words::coverage_below_todo(),
            ),
            &said,
        ),
    }
}
