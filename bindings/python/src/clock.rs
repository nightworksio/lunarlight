//! The host's clock: a function of Python's, which the engine calls where it
//! needs the time.
//!
//! An engine may read it under a lock of its own. So a method that may read
//! it, or that takes such a lock, lets go of the interpreter first
//! (`Python::detach`), and the clock takes it back for as long as it is
//! read. One that waited for the lock and kept the interpreter would never
//! be done: the thread that holds the lock waits for the interpreter.

use pyo3::prelude::*;

/// What reads the clock `now`, a function that answers the milliseconds
/// since the Unix epoch. One that raises, or answers no number, reads as
/// `NaN`, the first instant there is.
pub(crate) fn read(now: Py<PyAny>) -> impl Fn() -> f64 + Send + Sync + 'static {
    move || {
        Python::attach(|py| {
            now.bind(py)
                .call0()
                .ok()
                .and_then(|read| read.extract::<f64>().ok())
                .unwrap_or(f64::NAN)
        })
    }
}
