//! The fuzz tier: each fuzz target run a while, as Lunarlight's own fuzz
//! workflow runs its targets.

use std::ffi::OsStr;

use lunarlight_doctor::Report;

use crate::checks::{Tool, checked};
use crate::kit::Kit;
use crate::{Manifest, Tools};

/// How long each target runs, and which targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fuzz {
    /// The seconds each target runs, as the command line wrote them.
    pub seconds: String,
    /// The commit whose change since chooses the targets it reaches, or
    /// nothing for every target.
    pub base: Option<String>,
}

impl Default for Fuzz {
    fn default() -> Self {
        Self {
            seconds: "60".to_owned(),
            base: None,
        }
    }
}

const CARGO_FUZZ: Tool = Tool {
    name: "cargo-fuzz",
    version: &["cargo", "fuzz", "--version"],
    title: "Fuzzing",
    holds: "every fuzz target ran its time and held",
    broken: "a fuzz target found an input it does not hold, or ran none",
    means: "an input a stranger can send panics, trips a sanitizer or takes too long, or \
            a target tested nothing",
    todo: "fix what the input in fuzz/artifacts shows, and keep the input as a test",
};

/// The fuzz tier over the project `tools` run in, with the kit's scripts in
/// `kit`: every target of the project's `fuzz/Cargo.toml`, or those the
/// change since the base reaches, built once on the nightly toolchain and
/// each run for its seconds, by the kit's `fuzz.sh`, the script
/// Lunarlight's own fuzz workflow runs. A target fails where it found an
/// input, where it never started, and where it ran no input. cargo-fuzz is
/// held to its pin first.
#[must_use]
pub fn fuzz(tools: &Tools, manifest: &Manifest, kit: &Kit, fuzz: &Fuzz) -> Report {
    let mut report = Report::new("lunarlight-check fuzz");
    let script = kit.script("fuzz.sh");
    let mut arguments = vec![script.as_os_str(), OsStr::new(&fuzz.seconds)];
    if let Some(base) = &fuzz.base {
        arguments.extend([OsStr::new("--since"), OsStr::new(base)]);
    }
    report.push(
        CARGO_FUZZ.name,
        CARGO_FUZZ.title,
        checked(
            tools,
            manifest,
            &CARGO_FUZZ,
            ("bash", &arguments),
            &[("FUZZ_ROOT", tools.directory().as_os_str())],
        ),
    );
    report
}
