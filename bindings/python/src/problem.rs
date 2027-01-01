//! `problem`: a problem as its document, problems said once, what a code
//! declares and what a retry comes to. A request and an answer are JSON,
//! as the bridge's module writes them.

use lunarlight_bridge::problem as bridge;
use pyo3::prelude::*;

use crate::failure::{guarded, guarded_over};

/// Adds the functions of `problem` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(problem_document, module)?)?;
    module.add_function(wrap_pyfunction!(problem_folded, module)?)?;
    module.add_function(wrap_pyfunction!(problem_explained, module)?)?;
    module.add_function(wrap_pyfunction!(problem_retry, module)?)?;
    Ok(())
}

/// The document of the problem the JSON `problem` writes, and what a
/// process that ends on it exits with, as JSON.
#[pyfunction]
fn problem_document(problem: &str) -> PyResult<String> {
    guarded_over(problem.len(), || bridge::document(problem))
}

/// The problems of the JSON list `problems`, each said once, with how often
/// it came, as JSON.
#[pyfunction]
fn problem_folded(problems: &str) -> PyResult<String> {
    guarded_over(problems.len(), || bridge::folded(problems))
}

/// Whether what the JSON `declared` declares about a code explains it, and
/// its exit is a failure's.
#[pyfunction]
fn problem_explained(declared: &str) -> PyResult<bool> {
    guarded(|| bridge::explained(declared))
}

/// What the retry the JSON `retry` writes comes to after its attempt, as
/// JSON.
#[pyfunction]
fn problem_retry(retry: &str) -> PyResult<String> {
    guarded(|| bridge::retry(retry))
}
