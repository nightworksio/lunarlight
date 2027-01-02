//! What every tier says of a tool it runs: that it is missing, that it is
//! not the version the manifest pins, that it passed, or that it failed with
//! what it said.

use std::ffi::OsStr;

use lunarlight_doctor::Finding;
use lunarlight_said::{Message, Says};

use crate::{Manifest, Ran, Tools, words};

/// A tool a tier runs, and what is said of what it finds.
pub(crate) struct Tool {
    /// The name the manifest pins it by, which is the program on the PATH.
    pub(crate) name: &'static str,
    /// How it is asked its version: the program, then its words. A cargo
    /// subcommand is asked through cargo, as it is run.
    pub(crate) version: &'static [&'static str],
    /// What it checks.
    pub(crate) title: fn() -> Message<'static>,
    /// What is said where it finds nothing wrong.
    pub(crate) holds: fn() -> Message<'static>,
    /// What is said where it does, with what that means and what to do.
    pub(crate) broken: fn() -> Message<'static>,
    pub(crate) means: fn() -> Message<'static>,
    pub(crate) todo: fn() -> Message<'static>,
}

impl Tool {
    /// The failure of a tool that finds something wrong.
    pub(crate) fn fault(&self) -> Finding {
        Finding::fail((self.broken)(), (self.means)(), (self.todo)())
    }
}

/// What `tool` finds when `program` is run with `arguments` and the
/// variables `with` beside the job's, once the tool is on the PATH and is
/// the version the manifest pins, where it pins one.
pub(crate) fn checked<S: AsRef<OsStr>>(
    tools: &Tools,
    manifest: &Manifest,
    tool: &Tool,
    (program, arguments): (&str, &[S]),
    with: &[(&str, &OsStr)],
) -> Finding {
    if let Some(unfit) = unfit(tools, manifest, tool) {
        return unfit;
    }
    match tools.run_with(program, arguments, with) {
        None => missing(program, &(tool.title)()),
        Some(ran) if ran.passed() => Finding::ok((tool.holds)()),
        Some(ran) => failed(tool.fault(), &ran),
    }
}

/// Why `tool` cannot be run: it is on no directory of the PATH, or it says
/// it is another version than the one the manifest pins; nothing where it
/// can.
pub(crate) fn unfit(tools: &Tools, manifest: &Manifest, tool: &Tool) -> Option<Finding> {
    if tools.find(tool.name).is_none() {
        return Some(missing(tool.name, &(tool.title)()));
    }
    let pin = manifest.pin(tool.name)?;
    let (program, words) = tool.version.split_first()?;
    let Some(said) = tools.run(program, words) else {
        return Some(missing(program, &(tool.title)()));
    };
    if said.ended_after().is_some() {
        return late(&said);
    }
    let pinned = said
        .output()
        .split_whitespace()
        .any(|word| word.trim_start_matches('v') == pin.version());
    (!pinned).then(|| {
        Finding::fail(
            words::unpinned_what(tool.name, pin.version()),
            words::unpinned_means(),
            words::unpinned_todo(tool.name),
        )
        .shown("said", said.output().to_owned())
    })
}

/// What one of the project's commands found, run by `sh -c` with the
/// variables `with` beside the job's.
pub(crate) fn commanded(tools: &Tools, command: &str, with: &[(&str, &OsStr)]) -> Finding {
    match tools.run_with("sh", &["-c", command], with) {
        None => missing("sh", &words::title_commands()),
        Some(ran) if ran.passed() => Finding::ok(words::command_passes(command)),
        Some(ran) => failed(
            Finding::fail(
                words::command_fails(command),
                words::command_means(),
                words::command_todo(),
            ),
            &ran,
        ),
    }
}

/// A check whose tool is on no directory of the PATH: `what` is its title.
pub(crate) fn missing(program: &str, what: &dyn Says) -> Finding {
    Finding::fail(
        words::missing_what(program),
        words::missing_means(what),
        words::missing_todo(program),
    )
}

/// What is found of a tool that had not ended in the time it was given, or
/// nothing where it ended by itself.
fn late(ran: &Ran) -> Option<Finding> {
    let longest = ran.ended_after()?;
    Some(Finding::fail(
        words::late_what(longest.as_secs()),
        words::late_means(),
        words::late_todo(),
    ))
}

/// A failure, with what the tool said: `finding`, unless the tool was ended
/// before it could find anything.
pub(crate) fn failed(finding: Finding, ran: &Ran) -> Finding {
    late(ran)
        .unwrap_or(finding)
        .shown("output", ran.output().to_owned())
}
