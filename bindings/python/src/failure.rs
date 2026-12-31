//! What Python is told where the bridge does not answer: one exception,
//! `Failure`, whose arguments are the bridge's failure as JSON and what its
//! engine's error said, as JSON too, or `None`, which its `said` reads.
//!
//! The exception is in every build, since the module names it whatever it
//! carries; what raises it is in the builds of a component, which call it.
//!
//! A class of pyo3's own cannot extend an exception in the stable ABI of
//! Python 3.11, which the module is built for, so `said` is a property the
//! module sets on the exception's type: it reads the argument, which keeps
//! one copy of what was said, and one that `copy` and `pickle` carry.

use pyo3::prelude::*;
use pyo3::types::{PyString, PyType};

pyo3::create_exception!(
    lunarlight_native,
    Failure,
    pyo3::exceptions::PyException,
    "Why an engine did not answer: two arguments, the failure as JSON, { \"kind\", \"message\", \"detail\" }, which the package of the component reads into an error of its own, and what the engine's error said in no language as JSON, { \"id\", \"arguments\" } with each private argument null, or None where it is said in words alone, which said reads."
);

/// What the engine's error said in no language, for a caller that says it
/// in a language of its own: its message's `id` and its `arguments`, each
/// private one None, or None where it is said in words alone.
#[pyfunction]
fn said<'py>(failure: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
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
pub(crate) fn told(failure: &Bound<'_, PyType>) -> PyResult<()> {
    let py = failure.py();
    let read = wrap_pyfunction!(said, py)?;
    let property = py.import("builtins")?.getattr("property")?.call1((read,))?;
    failure.setattr("said", property)
}

#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "egress",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) use raising::guarded;

#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) use raising::answered;

/// How a call of a component is told to Python, in a build that carries one.
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "egress",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
mod raising {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use lunarlight_bridge::Failure as Failed;
    use pyo3::PyErr;

    use super::Failure;

    /// `failed` as the exception Python is raised, with what its engine's
    /// error said beside the failure, which no JSON of the failure writes.
    fn raised(failed: &Failed) -> PyErr {
        let said = failed.said.as_ref().map(|said| said.json());
        Failure::new_err((failed.json(), said))
    }

    /// What `call` comes to, as Python is told it: its answer, or the
    /// failure it answers raised. A panic is caught here, at the boundary it
    /// cannot cross, and told as the bridge's `fault`, in words that quote
    /// nothing it said.
    pub(crate) fn guarded<T>(call: impl FnOnce() -> Result<T, Failed>) -> Result<T, PyErr> {
        match catch_unwind(AssertUnwindSafe(call)) {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(failed)) => Err(raised(&failed)),
            Err(_) => Err(raised(&Failed::new(Failed::FAULT, Failed::FAULT_SAID))),
        }
    }

    /// What `call` answers, which fails in no way of its own: a panic is
    /// told as [`guarded`] tells it.
    #[cfg(any(
        feature = "cassette",
        feature = "doctor",
        feature = "egress",
        feature = "locale",
        feature = "messageformat",
        feature = "redact",
        feature = "secret",
        feature = "statement",
        feature = "webhook"
    ))]
    pub(crate) fn answered<T>(call: impl FnOnce() -> T) -> Result<T, PyErr> {
        guarded(|| Ok(call()))
    }
}
