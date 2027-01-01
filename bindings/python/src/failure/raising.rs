//! How a call of a component is told to Python, in a build that carries
//! one: what raises `Failure`, for a call's failure and for a panic caught
//! where it cannot cross.

use std::panic::{AssertUnwindSafe, catch_unwind};

use lunarlight_bridge::Failure as Failed;
use pyo3::PyErr;
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "hls",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
use pyo3::Python;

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
    let broke = |_| Err(Failed::new(Failed::FAULT, Failed::FAULT_SAID));
    let called = catch_unwind(AssertUnwindSafe(call)).unwrap_or_else(broke);
    called.map_err(|failed| raised(&failed))
}

/// What `call` answers, which fails in no way of its own: a panic is
/// told as [`guarded`] tells it.
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "locale",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) fn answered<T>(call: impl FnOnce() -> T) -> Result<T, PyErr> {
    guarded(|| Ok(call()))
}

/// How many bytes a call reads before it lets go of the interpreter. What is
/// less is read sooner than the interpreter is had back: a thread that works
/// in Python hands it over only after the 5 ms of its switch interval, so a
/// service that redacts each short line of its log would wait that long for
/// each. It is the bound `hashlib` lets go at.
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "hls",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
const LARGE: usize = 2048;

/// What `call`, which reads `size` bytes the host handed, comes to, told as
/// [`guarded`] tells it. Where they are many, every other thread of Python's
/// goes on while they are read.
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "hls",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) fn guarded_over<T: Send>(
    size: usize,
    call: impl FnOnce() -> Result<T, Failed> + Send,
) -> Result<T, PyErr> {
    guarded(|| {
        if (LARGE..).contains(&size) {
            Python::attach(|py| py.detach(call))
        } else {
            call()
        }
    })
}
