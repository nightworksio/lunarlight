//! `statement`: detecting the format of a bank's export from its bytes, and
//! reading it with options written as JSON, as the bridge's module writes
//! them.

use lunarlight_bridge::statement as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded, guarded_over};

/// Adds the functions of `statement` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(statement_detect, module)?)?;
    module.add_function(wrap_pyfunction!(statement_formats, module)?)?;
    module.add_function(wrap_pyfunction!(statement_format, module)?)?;
    module.add_function(wrap_pyfunction!(statement_check_options, module)?)?;
    module.add_function(wrap_pyfunction!(statement_read, module)?)?;
    Ok(())
}

/// The format `data` is in, by its name, or `None`.
#[pyfunction]
fn statement_detect(data: &[u8]) -> PyResult<Option<String>> {
    guarded_over(data.len(), || Ok(bridge::detect(data)))
}

/// The name of every format, in the order `statement_detect` tries them,
/// as JSON.
#[pyfunction]
fn statement_formats() -> PyResult<String> {
    answered(bridge::formats)
}

/// The format `name` names, by the name it has in every language.
#[pyfunction]
fn statement_format(name: &str) -> PyResult<String> {
    guarded(|| bridge::format(name))
}

/// Checks the JSON `options` as `statement_read` checks them, without
/// reading a file.
#[pyfunction]
fn statement_check_options(options: &str) -> PyResult<()> {
    guarded(|| bridge::check_options(options))
}

/// Every statement of `data`, read with the JSON `options`, and the
/// self-check of each, as JSON.
#[pyfunction]
fn statement_read(data: &[u8], options: &str) -> PyResult<String> {
    guarded_over(data.len(), || bridge::read_statements(data, options))
}
