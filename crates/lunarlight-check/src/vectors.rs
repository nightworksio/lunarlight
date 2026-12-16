//! The vectors tier: the project's runner held to the shared vectors, as
//! the kit's vectors tier holds it.

use std::ffi::OsStr;

use lunarlight_doctor::{Finding, Report};

use crate::Tools;
use crate::checks::{failed, missing};
use crate::kit::Kit;

/// What the vectors tier holds to which vectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vectors {
    /// The project's runner, a command split as a shell splits words, which
    /// is handed `<vectors directory> <component>`.
    pub runner: Option<String>,
    /// The directory of the vectors, relative to the directory checked.
    pub directory: String,
    /// The components whose vectors the runner answers.
    pub components: Vec<String>,
}

impl Default for Vectors {
    fn default() -> Self {
        Self {
            runner: None,
            directory: "vectors".to_owned(),
            components: Vec::new(),
        }
    }
}

/// The vectors tier over the project `tools` run in, with the kit's
/// scripts in `kit`: the runner started over each component, and what it
/// reports held to the files, by the kit's `kit-vectors.py`, which holds a
/// report as `vector_runner.problems` reads one, as vectors/README.md says
/// a runner must report. Each component is a check of its own.
#[must_use]
pub fn vectors(tools: &Tools, kit: &Kit, vectors: &Vectors) -> Report {
    let mut report = Report::new("lunarlight-check vectors");
    let script = kit.script("kit-vectors.py");
    let runner = vectors.runner.as_deref().unwrap_or_default();
    for component in &vectors.components {
        let with = [
            ("VECTORS_RUNNER", OsStr::new(runner)),
            ("VECTORS_DIRECTORY", OsStr::new(&vectors.directory)),
            ("VECTORS_COMPONENTS", OsStr::new(component)),
        ];
        let finding = match tools.run_with("python3", &[script.as_os_str()], &with) {
            None => missing("python3", "Vectors"),
            Some(ran) if ran.passed() => {
                Finding::ok(format!("the runner answers every vector of {component}"))
            }
            Some(ran) => failed(
                Finding::fail(
                    format!("the runner does not answer the vectors of {component} as they say"),
                    "the project gives another answer than every other implementation of \
                     the component, or reports what it ran otherwise than vectors/README.md \
                     says",
                    "make each case named pass, and report every case once",
                ),
                &ran,
            ),
        };
        report.push("vectors", component.as_str(), finding);
    }
    report
}
