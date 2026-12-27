//! The functions of `redact`: what is asked of a shape, a spelling, a set of
//! keys or a name, with no redactor made.

use lunarlight_bridge::redact as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded};

/// Adds the functions to `module`.
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(redact_standard, module)?)?;
    module.add_function(wrap_pyfunction!(redact_check_shape, module)?)?;
    module.add_function(wrap_pyfunction!(redact_spelled, module)?)?;
    module.add_function(wrap_pyfunction!(redact_spellings, module)?)?;
    module.add_function(wrap_pyfunction!(redact_holds, module)?)?;
    module.add_function(wrap_pyfunction!(redact_is_reference, module)?)?;
    Ok(())
}

/// The names of the shapes that ship, in their order, as JSON.
#[pyfunction]
fn redact_standard() -> PyResult<String> {
    guarded(bridge::standard)
}

/// Checks the shape the JSON `shape` writes, as a redactor made with it
/// checks it.
#[pyfunction]
fn redact_check_shape(shape: &str) -> PyResult<()> {
    guarded(|| bridge::check_shape(shape))
}

/// `value` in the spelling named `spelling`.
#[pyfunction]
fn redact_spelled(spelling: &str, value: &str) -> PyResult<String> {
    guarded(|| bridge::spelled(spelling, value))
}

/// `value` in every spelling, each text once, and each also in lower case
/// and in upper case where `either_case`, as a JSON list.
#[pyfunction]
fn redact_spellings(value: &str, either_case: bool) -> PyResult<String> {
    answered(|| bridge::spellings(value, either_case))
}

/// Whether one of `keys`, the keys of rules as JSON, is `name`.
#[pyfunction]
fn redact_holds(keys: &str, name: &str) -> PyResult<bool> {
    guarded(|| bridge::holds(keys, name))
}

/// Whether `name`, the bytes of a text's UTF-8, is plainly the name of a
/// secret and no secret, one a redactor leaves as a reference.
#[pyfunction]
fn redact_is_reference(name: &[u8]) -> PyResult<bool> {
    answered(|| bridge::is_reference(name))
}
