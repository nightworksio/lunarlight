//! The question loop of every operation that may ask the host, over the
//! bridge's `Task`: one copy of the step, the question and the answer, which
//! each task handle of the ABI names its types to.

use std::mem::MaybeUninit;

use lunarlight_bridge::{Failure, Step, Task};

use crate::abi::{LunarlightFailure, LunarlightStatus, LunarlightStr, called, held, place, text, told};

/// A task handle of the C ABI: what an operation that may ask the host
/// hands over where it asks, over the bridge's task, and how the answer it
/// comes to is handed over once it is done.
pub(crate) trait Asking: Sized {
    /// What the operation answers once it is done.
    type Answer;
    /// What the host is handed for that answer.
    type Out;

    /// The handle of `task`.
    fn of(task: Task<Self::Answer>) -> Self;

    /// The bridge's task, lent.
    fn task(&self) -> &Task<Self::Answer>;

    /// The bridge's task, taken.
    fn taken(self) -> Task<Self::Answer>;

    /// Hands `answer` over where `out` points.
    ///
    /// # Errors
    ///
    /// None of its own: a failure is the one handing it over meets.
    fn done(
        out: &mut MaybeUninit<Self::Out>,
        answer: Self::Answer,
    ) -> Result<LunarlightStatus, Failure>;
}

/// What the step `step` makes comes to: the answer handed over where `out`
/// points, or the task handle written where `task` points.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `out` or `task` is null, and the
/// step's own.
pub(crate) fn stepped<H: Asking>(
    out: Option<&mut MaybeUninit<H::Out>>,
    task: Option<&mut MaybeUninit<Option<Box<H>>>>,
    step: impl FnOnce() -> Step<H::Answer>,
) -> Result<LunarlightStatus, Failure> {
    let (out, task) = (place(out)?, place(task)?);
    match step() {
        Step::Done(done) => H::done(out, done?),
        Step::Asks(asks) => {
            task.write(Some(Box::new(H::of(asks))));
            Ok(LunarlightStatus::Asks)
        }
    }
}

/// What `task` asks, as JSON, written where `out` points: text the task
/// keeps, which lasts as long as it.
pub(crate) fn question<H: Asking>(
    task: Option<&H>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        told(out, LunarlightStr::of(held(task, "the task")?.task().question()))
    })
}

/// Takes `task` on with the answer the JSON at `answer` writes, and answers
/// as the operation that handed it over does: the task is taken whatever
/// the call comes to.
///
/// # Safety
///
/// Where `answer_len` is not 0 and `answer` is not null, `answer` points to
/// `answer_len` bytes that are not written while the call reads them, and
/// `task` is not used again.
pub(crate) unsafe fn answer<H: Asking>(
    task: Option<Box<H>>,
    answer: *const u8,
    answer_len: usize,
    out: Option<&mut MaybeUninit<H::Out>>,
    next: Option<&mut MaybeUninit<Option<Box<H>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let task = *held(task, "the task")?;
        // SAFETY: this function's caller lends `answer_len` bytes at
        // `answer`.
        let answer = unsafe { text(answer, answer_len) }?;
        stepped::<H>(out, next, || task.taken().answer(answer))
    })
}
