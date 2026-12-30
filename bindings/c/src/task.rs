//! The question loop of every operation that may ask the host, over the
//! bridge's `Task`: one task handle, which every such operation hands over
//! where it asks, and one copy of its question, its answer and its free.
//!
//! Each operation answers JSON once it is done, so one handle serves them
//! all: a task carries its own operation, and whichever handed it over, its
//! answer goes on as that operation does.

use std::mem::MaybeUninit;

use lunarlight_bridge::{Failure, Step, Task};

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, called,
    handle, held, place, text, told,
};

/// An operation that asks the host, waiting for its answer: writing a
/// message with the application's own functions, accepting a delivery
/// once, looking a name up for the address check, or sending a request a
/// recorder records.
pub struct LunarlightTask(Task<String>, Broken);

handle!(LunarlightTask(Task<String>));

/// What the step `step` makes comes to: the answer handed over where `out`
/// points, or the task written where `task` points, each of which [`place`]
/// found before the step was taken.
///
/// # Errors
///
/// The step's own.
pub(crate) fn stepped(
    out: &mut MaybeUninit<LunarlightBuffer>,
    task: &mut MaybeUninit<Option<Box<LunarlightTask>>>,
    step: impl FnOnce() -> Step<String>,
) -> Result<LunarlightStatus, Failure> {
    match step() {
        Step::Done(done) => Ok(answered(out, done?)),
        Step::Asks(asks) => {
            task.write(Some(Box::new(LunarlightTask::of(asks))));
            Ok(LunarlightStatus::Asks)
        }
    }
}

/// What `task` asks, as JSON, which lasts as long as the task.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_task_question(
    task: Option<&LunarlightTask>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(
            out,
            LunarlightStr::lent(held(task, "the task")?.0.question()),
        ))
    })
}

/// Takes `task` on with the answer the JSON at `answer` writes, and answers
/// as the operation that handed it over does: `DONE` with its answer
/// written to `out`, `FAILED`, or `ASKS` with the next task written to
/// `next`. The task is taken whatever the call comes to, and is not freed
/// by the host after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function,
/// and `task` is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_task_answer(
    task: Option<Box<LunarlightTask>>,
    answer: *const u8,
    answer_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    next: Option<&mut MaybeUninit<Option<Box<LunarlightTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let next = place(next)?;
        let LunarlightTask(task, _) = *held(task, "the task")?;
        // SAFETY: the caller lends `answer_len` bytes at `answer`.
        let answer = unsafe { text(answer, answer_len) }?;
        stepped(out, next, || task.answer(answer))
    })
}

/// Frees `task`, which then asks nothing more. A null `task` is nothing to
/// free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_task_free(task: Option<Box<LunarlightTask>>) {
    drop(task);
}
