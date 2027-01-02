//! `cloudevents`: an event as CloudEvents 1.0 writes one, read and written
//! as its parts, JSON the bridge's module writes and reads.

use lunarlight_bridge::cloudevents as bridge;
use pyo3::prelude::*;

use crate::failure::{guarded, guarded_over};

/// Adds the functions of `cloudevents` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(cloudevents_received, module)?)?;
    module.add_function(wrap_pyfunction!(cloudevents_each, module)?)?;
    module.add_function(wrap_pyfunction!(cloudevents_checked, module)?)?;
    module.add_function(wrap_pyfunction!(cloudevents_message, module)?)?;
    Ok(())
}

/// The events of the message whose headers are the JSON list `headers` and
/// whose body is `body`, read within the JSON `limits`, as JSON.
#[pyfunction]
fn cloudevents_received(headers: &str, body: &[u8], limits: &str) -> PyResult<String> {
    guarded_over(body.len(), || bridge::received(headers, body, limits))
}

/// What is answered for each event of the batch `document` writes, read
/// within the JSON `limits`, as JSON.
#[pyfunction]
fn cloudevents_each(document: &[u8], limits: &str) -> PyResult<String> {
    guarded_over(document.len(), || bridge::each(document, limits))
}

/// The parts of the event the JSON `event` writes, each held to its rule,
/// as JSON.
#[pyfunction]
fn cloudevents_checked(event: &str) -> PyResult<String> {
    guarded_over(event.len(), || bridge::checked(event))
}

/// The message that carries the events of the JSON list `events` in the mode
/// `mode`, as JSON.
#[pyfunction]
fn cloudevents_message(mode: &str, events: &str) -> PyResult<String> {
    guarded_over(events.len(), || bridge::message(mode, events))
}
