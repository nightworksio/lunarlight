//! The question loop, through the C ABI: one task handle, whichever
//! operation handed it over, read, answered and freed as a C caller does.

use lunarlight_c::task::{
    LunarlightTask, lunarlight_task_answer, lunarlight_task_free, lunarlight_task_question,
};
use lunarlight_c::{LunarlightBuffer, LunarlightFailure, LunarlightStatus};

use super::{Failure, Out, called, failed, handle, kept, text};

/// What an operation that may ask the host comes to at each step.
pub enum Step<T> {
    /// It is done, with its answer or its failure.
    Done(Result<T, Failure>),
    /// It asks the host, and goes on when the task is answered.
    Asks(Task<T>),
}

/// An operation that waits for the host to answer its question, and what
/// it makes of the JSON it is done with.
pub struct Task<T> {
    handle: Option<Box<LunarlightTask>>,
    question: String,
    done: Option<Box<dyn FnOnce(String) -> T>>,
}

impl<T> Task<T> {
    /// What it asks, as JSON.
    pub fn question(&self) -> &str {
        &self.question
    }

    /// The next step, once the question is answered with `answer`.
    pub fn answer(mut self, answer: &str) -> Step<T> {
        let handle = self.handle.take().unwrap();
        let done = self.done.take().unwrap();
        stepped_boxed(
            |out, next, failure| {
                // SAFETY: the answer is lent for the call, which takes the
                // task.
                unsafe {
                    lunarlight_task_answer(
                        Some(handle),
                        answer.as_ptr(),
                        answer.len(),
                        out,
                        next,
                        failure,
                    )
                }
            },
            done,
        )
    }
}

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            lunarlight_task_free(Some(handle));
        }
    }
}

/// The step the call `call` comes to, which writes the answer to its first
/// pointer and the task to its second, with `done`, which makes its value
/// of the JSON the operation is done with.
pub fn stepped<T>(
    call: impl FnOnce(
        Option<&mut Out<LunarlightBuffer>>,
        Option<&mut Out<Option<Box<LunarlightTask>>>>,
        Option<&mut Out<LunarlightFailure>>,
    ) -> LunarlightStatus,
    done: impl FnOnce(String) -> T + 'static,
) -> Step<T> {
    stepped_boxed(call, Box::new(done))
}

/// [`stepped`], with `done` boxed once, so a task answered again keeps it
/// as it is.
fn stepped_boxed<T>(
    call: impl FnOnce(
        Option<&mut Out<LunarlightBuffer>>,
        Option<&mut Out<Option<Box<LunarlightTask>>>>,
        Option<&mut Out<LunarlightFailure>>,
    ) -> LunarlightStatus,
    done: Box<dyn FnOnce(String) -> T>,
) -> Step<T> {
    let mut out = Out::uninit();
    let mut task = Out::uninit();
    let mut failure = Out::uninit();
    match call(Some(&mut out), Some(&mut task), Some(&mut failure)) {
        // SAFETY: a step that is done wrote its answer.
        LunarlightStatus::Done => Step::Done(Ok(done(text(unsafe { out.assume_init() })))),
        // SAFETY: a step that failed wrote its failure.
        LunarlightStatus::Failed => Step::Done(Err(failed(unsafe { failure.assume_init() }))),
        LunarlightStatus::Asks => {
            // SAFETY: a step that asks wrote its task.
            let handle = handle(unsafe { task.assume_init() });
            let asked =
                called(|out, failure| lunarlight_task_question(Some(&handle), out, failure));
            Step::Asks(Task {
                question: kept(asked.unwrap()).to_owned(),
                handle: Some(handle),
                done: Some(done),
            })
        }
    }
}
