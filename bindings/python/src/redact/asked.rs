//! The functions of `redact`: what is asked of a shape, a spelling, a set of
//! keys or a name, with no redactor made.

use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret;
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

/// `value`, a secret under `name` where it has one, in the spelling named
/// `spelling`. The value is held as the bridge's secret while it is spelled,
/// and its spelling is handed back as a text of its own.
#[pyfunction]
#[pyo3(signature = (spelling, value, name=None))]
fn redact_spelled(spelling: &str, value: String, name: Option<String>) -> PyResult<String> {
    let value = Secret::of_text(value, name.as_deref());
    guarded(|| bridge::spelled(spelling, &value)).map(|spelled| text(&spelled))
}

/// `value`, a secret under `name` where it has one, in every spelling, each
/// text once, and each also in lower case and in upper case where
/// `either_case`, as a list of texts, none inside JSON.
#[pyfunction]
#[pyo3(signature = (value, either_case, name=None))]
fn redact_spellings(
    value: String,
    either_case: bool,
    name: Option<String>,
) -> PyResult<Vec<String>> {
    let value = Secret::of_text(value, name.as_deref());
    guarded(|| bridge::spellings(&value, either_case)).map(|spelled| texts(&spelled))
}

/// The text `secret` holds, as Python takes it: a credential the bridge made
/// is handed to the package's own `Secret`, which holds it from there.
fn text(secret: &Secret) -> String {
    String::from_utf8_lossy(secret.expose()).into_owned()
}

/// The text of each of `secrets`, in their order.
pub(super) fn texts(secrets: &[Secret]) -> Vec<String> {
    secrets.iter().map(text).collect()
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
