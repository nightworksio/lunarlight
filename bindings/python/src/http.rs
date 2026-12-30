//! `http`'s byte ranges: a `Range` written and read, a `Content-Range`
//! read, how a server answers a range, and what came back held to what was
//! asked, each as the bridge's module writes it.

use lunarlight_bridge::http as bridge;
use pyo3::prelude::*;

use crate::failure::guarded;

/// Adds the functions of `http` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(http_write_range, module)?)?;
    module.add_function(wrap_pyfunction!(http_read_range, module)?)?;
    module.add_function(wrap_pyfunction!(http_read_content_range, module)?)?;
    module.add_function(wrap_pyfunction!(http_answer_range, module)?)?;
    module.add_function(wrap_pyfunction!(http_received_range, module)?)?;
    Ok(())
}

/// The value of a `Range` that asks for the ranges the JSON list `ranges`
/// writes.
#[pyfunction]
fn http_write_range(ranges: &str) -> PyResult<String> {
    guarded(|| bridge::write_range(ranges))
}

/// The value `field` of a `Range`, read, as JSON.
#[pyfunction]
fn http_read_range(field: &str) -> PyResult<String> {
    guarded(|| bridge::read_range(field))
}

/// The value `field` of a `Content-Range`, read, as JSON.
#[pyfunction]
fn http_read_content_range(field: &str) -> PyResult<String> {
    guarded(|| bridge::read_content_range(field))
}

/// How a server answers the request the JSON `request` writes, as JSON.
#[pyfunction]
fn http_answer_range(request: &str) -> PyResult<String> {
    guarded(|| bridge::answer_range(request))
}

/// What came back, which the JSON `came` writes, held to what was asked:
/// `"whole"` or the `Content-Range` of the part, as JSON.
#[pyfunction]
fn http_received_range(came: &str) -> PyResult<String> {
    guarded(|| bridge::received_range(came))
}
