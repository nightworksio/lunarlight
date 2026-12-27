//! What Python is told where the bridge does not answer: one exception,
//! `Failure`, whose one argument is the bridge's failure as JSON.
//!
//! The exception is in every build, since the module names it whatever it
//! carries; what raises it is in the builds of a component, which call it.

pyo3::create_exception!(
    lunarlight_native,
    Failure,
    pyo3::exceptions::PyException,
    "Why an engine did not answer: one argument, the failure as JSON, { \"kind\", \"message\", \"detail\" }, which the package of the component reads into an error of its own."
);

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

    /// `failed` as the exception Python is raised.
    fn raised(failed: &Failed) -> PyErr {
        Failure::new_err(failed.json())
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
