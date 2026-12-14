//! The bridge's surface, answered through the C ABI: each function and
//! handle the bridge's vector runners name, written over the library's
//! functions as a C caller calls them. A text is lent as its pointer and
//! its length, an answer is read back from the buffer or the handle the
//! library wrote and freed as a C caller frees it, and a failure is read
//! from the `LunarlightFailure` it wrote.

#![allow(
    dead_code,
    reason = "each test crate names the part of the surface it calls"
)]

#[cfg(feature = "cassette")]
pub mod cassette;
#[cfg(feature = "doctor")]
pub mod doctor;
#[cfg(feature = "egress")]
pub mod egress;
#[cfg(feature = "locale")]
pub mod locale;
#[cfg(feature = "messageformat")]
pub mod messageformat;
#[cfg(feature = "problem")]
pub mod problem;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(feature = "secret")]
pub mod secret;
#[cfg(feature = "statement")]
pub mod statement;
#[cfg(feature = "webhook")]
pub mod webhook;

use std::mem::MaybeUninit;
use std::{slice, str};

pub use lunarlight_bridge::Failure;
use lunarlight_c::abi::{lunarlight_buffer_free, lunarlight_failure_free};
use lunarlight_c::{LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr};

/// What an operation that may ask the host comes to at each step.
pub enum Step<T: Asking> {
    /// It is done, with its answer or its failure.
    Done(Result<T, Failure>),
    /// It asks the host, and goes on when the task is answered.
    Asks(Task<T>),
}

/// What an operation that may ask answers, with the task that waits for
/// the host to answer it.
pub trait Asking: Sized {
    /// The library's handle of the task.
    type Handle;

    /// The step `task` comes to, answered with `answer`.
    fn answer(task: Box<Self::Handle>, answer: &str) -> Step<Self>;

    /// Frees `task`, unanswered.
    fn free(task: Box<Self::Handle>);
}

/// An operation that waits for the host to answer its question.
pub struct Task<T: Asking> {
    handle: Option<Box<T::Handle>>,
    question: String,
}

impl<T: Asking> Task<T> {
    /// What it asks, as JSON.
    pub fn question(&self) -> &str {
        &self.question
    }

    /// The next step, once the question is answered with `answer`.
    pub fn answer(mut self, answer: &str) -> Step<T> {
        T::answer(self.handle.take().unwrap(), answer)
    }
}

impl<T: Asking> Drop for Task<T> {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            T::free(handle);
        }
    }
}

/// A call's out-parameter, as a C caller declares one: written by the call
/// where it is done, and read by no one before.
pub type Out<T> = MaybeUninit<T>;

/// What a call that answers through `out` comes to: its answer where it is
/// done, or the failure it wrote.
pub fn called<T>(
    call: impl FnOnce(Option<&mut Out<T>>, Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus,
) -> Result<T, Failure> {
    let mut out = Out::uninit();
    let mut failure = Out::uninit();
    match call(Some(&mut out), Some(&mut failure)) {
        // SAFETY: a call that is done wrote its answer.
        LunarlightStatus::Done => Ok(unsafe { out.assume_init() }),
        // SAFETY: a call that failed wrote its failure.
        LunarlightStatus::Failed => Err(failed(unsafe { failure.assume_init() })),
        LunarlightStatus::Asks => panic!("a call that answers through one pointer asked"),
    }
}

/// What a call that answers nothing but its status comes to.
pub fn checked(
    call: impl FnOnce(Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus,
) -> Result<(), Failure> {
    called(|out: Option<&mut Out<()>>, failure| {
        let status = call(failure);
        if let (LunarlightStatus::Done, Some(out)) = (status, out) {
            out.write(());
        }
        status
    })
}

/// The failure the library wrote, read and freed as a C caller does.
pub fn failed(mut failure: LunarlightFailure) -> Failure {
    let kind = kept(failure.kind);
    let message = String::from_utf8(read(&failure.message)).unwrap();
    let detail = serde_json::from_slice(&read(&failure.detail)).unwrap();
    // SAFETY: the failure is the library's, and nothing reads it after.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
    Failure {
        kind,
        message,
        detail,
    }
}

/// The text the library keeps for as long as it lives, such as a kind.
pub fn kept(text: LunarlightStr) -> &'static str {
    // SAFETY: the library keeps the text it hands over as a `LunarlightStr`
    // for as long as it lives, or, for a question, for as long as its task,
    // which every caller of this copies before it answers the task.
    let bytes = unsafe { slice::from_raw_parts(text.ptr, text.len) };
    str::from_utf8(bytes).unwrap()
}

/// The bytes of `buffer`, which it still holds.
fn read(buffer: &LunarlightBuffer) -> Vec<u8> {
    assert!(!buffer.ptr.is_null(), "the buffer holds nothing");
    // SAFETY: a buffer the library handed over holds `len` bytes at `ptr`.
    unsafe { slice::from_raw_parts(buffer.ptr, buffer.len) }.to_vec()
}

/// The bytes the library handed over in `buffer`, which is freed, or none
/// where it holds nothing.
pub fn bytes_or_none(buffer: LunarlightBuffer) -> Option<Vec<u8>> {
    if buffer.ptr.is_null() {
        return None;
    }
    let bytes = read(&buffer);
    // SAFETY: the buffer is the library's, and nothing reads it after.
    unsafe { lunarlight_buffer_free(buffer.ptr, buffer.len) };
    Some(bytes)
}

/// The bytes the library handed over in `buffer`, which is freed.
pub fn bytes(buffer: LunarlightBuffer) -> Vec<u8> {
    bytes_or_none(buffer).unwrap()
}

/// The text the library handed over in `buffer`, which is freed.
pub fn text(buffer: LunarlightBuffer) -> String {
    String::from_utf8(bytes(buffer)).unwrap()
}

/// The text the library handed over in `buffer`, which is freed, or none.
pub fn text_or_none(buffer: LunarlightBuffer) -> Option<String> {
    bytes_or_none(buffer).map(|bytes| String::from_utf8(bytes).unwrap())
}

/// A handle the library handed over, which a call that is done writes.
pub fn handle<H>(handle: Option<Box<H>>) -> Box<H> {
    handle.expect("a call that is done hands its handle over")
}

/// The step the call `call` comes to, which writes the answer to its first
/// pointer and the task to its second, with the call `question` that reads
/// what a task asks and `done`, which reads the answer.
pub fn stepped<T: Asking, A>(
    call: impl FnOnce(
        Option<&mut Out<A>>,
        Option<&mut Out<Option<Box<T::Handle>>>>,
        Option<&mut Out<LunarlightFailure>>,
    ) -> LunarlightStatus,
    question: impl FnOnce(
        Option<&T::Handle>,
        Option<&mut Out<LunarlightStr>>,
        Option<&mut Out<LunarlightFailure>>,
    ) -> LunarlightStatus,
    done: impl FnOnce(A) -> T,
) -> Step<T> {
    let mut out = Out::uninit();
    let mut task = Out::uninit();
    let mut failure = Out::uninit();
    match call(Some(&mut out), Some(&mut task), Some(&mut failure)) {
        // SAFETY: a step that is done wrote its answer.
        LunarlightStatus::Done => Step::Done(Ok(done(unsafe { out.assume_init() }))),
        // SAFETY: a step that failed wrote its failure.
        LunarlightStatus::Failed => Step::Done(Err(failed(unsafe { failure.assume_init() }))),
        LunarlightStatus::Asks => {
            // SAFETY: a step that asks wrote its task.
            let handle = self::handle(unsafe { task.assume_init() });
            let asked = called(|out, failure| question(Some(&handle), out, failure)).unwrap();
            let question = kept(asked).to_owned();
            Step::Asks(Task {
                handle: Some(handle),
                question,
            })
        }
    }
}

/// A handle the library handed over, freed by its own `_free` when it is
/// dropped, as a C caller frees it.
pub struct Owned<H> {
    handle: Option<Box<H>>,
    free: extern "C" fn(Option<Box<H>>),
}

impl<H> Owned<H> {
    /// `handle`, freed by `free`.
    pub fn new(handle: Option<Box<H>>, free: extern "C" fn(Option<Box<H>>)) -> Self {
        Self {
            handle: Some(self::handle(handle)),
            free,
        }
    }

    /// The handle, lent to a call.
    pub fn lent(&self) -> Option<&H> {
        self.handle.as_deref()
    }

    /// The handle, lent to a call that changes it.
    pub fn lent_mut(&mut self) -> Option<&mut H> {
        self.handle.as_deref_mut()
    }
}

impl<H> Drop for Owned<H> {
    fn drop(&mut self) {
        (self.free)(self.handle.take());
    }
}
