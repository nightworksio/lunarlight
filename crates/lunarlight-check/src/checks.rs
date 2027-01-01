//! What every tier says of a tool it runs: that it is missing, that it is
//! not the version the manifest pins, that it passed, or that it failed with
//! what it said.

use std::ffi::OsStr;

use lunarlight_doctor::Finding;

use crate::{Manifest, Ran, Tools};

/// A tool a tier runs, and what is said of what it finds.
pub(crate) struct Tool {
    /// The name the manifest pins it by, which is the program on the PATH.
    pub(crate) name: &'static str,
    /// How it is asked its version: the program, then its words. A cargo
    /// subcommand is asked through cargo, as it is run.
    pub(crate) version: &'static [&'static str],
    pub(crate) title: &'static str,
    pub(crate) holds: &'static str,
    pub(crate) broken: &'static str,
    pub(crate) means: &'static str,
    pub(crate) todo: &'static str,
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
        None => missing(program, tool.title),
        Some(ran) if ran.passed() => Finding::ok(tool.holds),
        Some(ran) => failed(Finding::fail(tool.broken, tool.means, tool.todo), &ran),
    }
}

/// Why `tool` cannot be run: it is on no directory of the PATH, or it says
/// it is another version than the one the manifest pins; nothing where it
/// can.
pub(crate) fn unfit(tools: &Tools, manifest: &Manifest, tool: &Tool) -> Option<Finding> {
    if tools.find(tool.name).is_none() {
        return Some(missing(tool.name, tool.title));
    }
    let pin = manifest.pin(tool.name)?;
    let (program, words) = tool.version.split_first()?;
    let Some(said) = tools.run(program, words) else {
        return Some(missing(program, tool.title));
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
            format!(
                "the {} on the PATH says it is another version than the {} the manifest pins",
                tool.name,
                pin.version()
            ),
            "the checksum was of another version's download: the version a tool says it is \
             is what is compared",
            format!("install the {} the manifest pins", tool.name),
        )
        .shown("said", said.output().to_owned())
    })
}

/// What one of the project's commands found, run by `sh -c` with the
/// variables `with` beside the job's.
pub(crate) fn commanded(tools: &Tools, command: &str, with: &[(&str, &OsStr)]) -> Finding {
    match tools.run_with("sh", &["-c", command], with) {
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
pub(crate) fn missing(program: &str, title: &str) -> Finding {
    Finding::fail(
        format!("{program} is on no directory of the PATH"),
        format!("{title} cannot be checked"),
        format!("install {program}"),
    )
}

/// What is found of a tool that had not ended in the time it was given, or
/// nothing where it ended by itself.
fn late(ran: &Ran) -> Option<Finding> {
    let longest = ran.ended_after()?;
    Some(Finding::fail(
        format!(
            "it had not ended after {} s, and was ended",
            longest.as_secs()
        ),
        "what it checks is not known: it hangs, or takes longer than it was given",
        "read what it wrote last, and mend what hangs or hand --timeout more seconds",
    ))
}

/// A failure, with what the tool said: `finding`, unless the tool was ended
/// before it could find anything.
pub(crate) fn failed(finding: Finding, ran: &Ran) -> Finding {
    late(ran)
        .unwrap_or(finding)
        .shown("output", ran.output().to_owned())
}
