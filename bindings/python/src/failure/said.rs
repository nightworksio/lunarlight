//! `Failure.said`, what an engine's error said in no language.
//!
//! A class of pyo3's own cannot extend an exception in the stable ABI of
//! Python 3.11, which the module is built for, so `said` is a property the
//! module sets on the exception's type: it reads the argument, which keeps
//! one copy of what was said, and one that `copy` and `pickle` carry.

use pyo3::prelude::*;
use pyo3::types::{PyString, PyType};

use super::Result;

/// What the engine's error said in no language, for a caller that says it
/// in a language of its own: its message's `id` and its `arguments`, each
/// private one None, or None where it is said in words alone.
#[pyfunction]
fn said<'py>(failure: &Bound<'py, PyAny>) -> Result<Option<Bound<'py, PyAny>>> {
    // A failure made with one argument, as a test makes one, said nothing
    // besides its words.
    let Ok(written) = failure.getattr("args")?.get_item(1) else {
        return Ok(None);
    };
    if !written.is_instance_of::<PyString>() {
        return Ok(None);
    }
    let loads = failure.py().import("json")?.getattr("loads")?;
    loads.call1((written,)).map(Some)
}

/// Gives `Failure` its property `said`.
pub(crate) fn told(failure: &Bound<'_, PyType>) -> Result<()> {
    let py = failure.py();
    let read = wrap_pyfunction!(said, py)?;
    let property = py.import("builtins")?.getattr("property")?.call1((read,))?;
    failure.setattr("said", property)
}
