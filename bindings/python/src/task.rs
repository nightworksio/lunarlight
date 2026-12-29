//! The question loop of every operation that may ask the host, over the
//! bridge's `Task`: one class, `Task`, whatever the operation answers.

use std::sync::{Mutex, PoisonError};

use lunarlight_bridge::{Failure as Failed, Step, Task as Asking};
use pyo3::prelude::*;

use crate::failure::{answered, guarded};

/// What an operation that may ask the host answers once it is done.
pub(crate) enum Asked {
    /// A text: a message written, what a policy lets be connected to, or what
    /// a recorder's request was answered, each as JSON.
    #[cfg(any(feature = "cassette", feature = "egress", feature = "messageformat"))]
    Written(Asking<String>),
    /// A delivery accepted once.
    #[cfg(feature = "webhook")]
    Accepted(Asking<lunarlight_bridge::webhook::Verified>),
    /// A delivery forgotten, so that its sender's next attempt is new.
    #[cfg(feature = "webhook")]
    Released(Asking<()>),
}

/// An operation that waits for the host to answer its question.
///
/// Its `question` is JSON, `{ "port", "call", … }`, and `answer` takes the
/// host's answer, `{ "ok": … }` or `{ "error": "<kind>" }`, and answers as
/// the operation did: its answer, or the next task. A task is answered
/// once, and one answered again fails as a `request`.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Task {
    /// The bridge's task, until it is answered.
    held: Mutex<Option<Asked>>,
    /// What it asks, kept for as long as the object.
    question: String,
}

/// The failure of a task that was answered already.
fn spent() -> Failed {
    Failed::new(Failed::REQUEST, "the task was answered already")
}

#[pymethods]
impl Task {
    /// What it asks, as JSON.
    #[getter]
    fn question(&self) -> String {
        self.question.clone()
    }

    /// The next step, once the question is answered with `answer`: what the
    /// operation answers where it is done, or the task of its next
    /// question.
    fn answer(&self, py: Python<'_>, answer: &str) -> PyResult<Py<PyAny>> {
        let held = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let asked = guarded(|| held.ok_or_else(spent))?;
        match asked {
            #[cfg(any(feature = "cassette", feature = "egress", feature = "messageformat"))]
            Asked::Written(task) => {
                // A recorder reads its clock as it goes on, as `clock` says.
                let step = answered(|| py.detach(|| task.answer(answer)))?;
                written(py, step)
            }
            #[cfg(feature = "webhook")]
            Asked::Accepted(task) => {
                let step = answered(|| task.answer(answer))?;
                stepped(py, step, Asked::Accepted, |py, verified| {
                    Ok(Bound::new(py, crate::webhook::Verified(verified))?
                        .into_any()
                        .unbind())
                })
            }
            #[cfg(feature = "webhook")]
            Asked::Released(task) => {
                let step = answered(|| task.answer(answer))?;
                stepped(py, step, Asked::Released, |py, ()| Ok(py.None()))
            }
        }
    }
}

/// What `step` comes to, as Python is handed it, where it answers a text.
#[cfg(any(feature = "cassette", feature = "egress", feature = "messageformat"))]
pub(crate) fn written(py: Python<'_>, step: Step<String>) -> PyResult<Py<PyAny>> {
    stepped(py, step, Asked::Written, |py, text| {
        Ok(pyo3::types::PyString::new(py, &text).into_any().unbind())
    })
}

/// What `step` comes to, as Python is handed it: the answer `done` makes
/// of it, a new task that `asked` holds, or its failure raised.
pub(crate) fn stepped<T>(
    py: Python<'_>,
    step: Step<T>,
    asked: impl FnOnce(Asking<T>) -> Asked,
    done: impl FnOnce(Python<'_>, T) -> PyResult<Py<PyAny>>,
) -> PyResult<Py<PyAny>> {
    match step {
        Step::Done(answer) => done(py, guarded(|| answer)?),
        Step::Asks(task) => {
            let question = task.question().to_owned();
            let task = Task {
                held: Mutex::new(Some(asked(task))),
                question,
            };
            Ok(Bound::new(py, task)?.into_any().unbind())
        }
    }
}
