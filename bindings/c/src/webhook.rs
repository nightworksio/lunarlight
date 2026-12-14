//! Verifying a delivery, described as JSON, with its body as bytes, and
//! accepting it once, over the bridge's `webhook` module, whose doc writes
//! every request and answer.
//!
//! A verified delivery is accepted once through the question loop:
//! `lunarlight_verified_once` answers `ASKS` with a task where it asks the
//! host's store whether it has seen the delivery, and
//! `lunarlight_once_task_answer` takes the task on. An ID token is checked
//! in a build with `webhook-id-token`, and a delivery signed in a build
//! with `webhook-sign`, in [`id_token`] and [`sign`].

#[cfg(feature = "webhook-id-token")]
pub mod id_token;
#[cfg(feature = "webhook-sign")]
pub mod sign;

use std::mem::MaybeUninit;

use lunarlight_bridge::webhook::{self, Verified};
use lunarlight_bridge::{Failure, Step, Task};

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, bytes, called,
    handed, held, place, refused, text, told,
};

/// A delivery that is its vendor's.
pub struct LunarlightVerified(pub(crate) Verified);

/// A delivery being accepted once, which waits for the host's store to say
/// whether it has seen it.
pub struct LunarlightOnceTask(Task<Verified>);

/// The names of the vendors in the catalogue, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_webhook_vendors(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || answered(out, webhook::vendors()))
}

/// Verifies the delivery the JSON at `request` describes, whose body is the
/// bytes at `body`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_verify(
    request: *const u8,
    request_len: usize,
    body: *const u8,
    body_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends `body_len` bytes at `body`.
        let body = unsafe { bytes(body, body_len) }?;
        handed(out, LunarlightVerified(webhook::verify(request, body)?))
    })
}

/// Verifies the token pushed with the delivery the JSON at `request`
/// describes.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_verify_token(
    request: *const u8,
    request_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        handed(out, LunarlightVerified(webhook::verify_token(request)?))
    })
}

/// Checks the issuer's keys at `jwks`, as they are published: `DONE` where
/// a token can be read with them.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_check_jwks(
    jwks: *const u8,
    jwks_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `jwks_len` bytes at `jwks`.
        let jwks = unsafe { bytes(jwks, jwks_len) }?;
        webhook::check_jwks(jwks)?;
        Ok(LunarlightStatus::Done)
    })
}

/// What was proven, as JSON: `{ "proof", "id", "until" }`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_verified_proven(
    verified: Option<&LunarlightVerified>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        answered(out, held(verified, "the delivery")?.0.proven())
    })
}

/// The delivery, unless the host's store was told of it before, which the
/// store is asked as a question: `DONE` with the delivery written to
/// `out`, or `ASKS` with the task that waits for the store written to
/// `task`. It is remembered until the instant in RFC 3339 at `until`. The
/// delivery is lent and not given: `verified` is still the host's after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_verified_once(
    verified: Option<&LunarlightVerified>,
    until: *const u8,
    until_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightOnceTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let verified = held(verified, "the delivery")?;
        // SAFETY: the caller lends `until_len` bytes at `until`.
        let until = unsafe { text(until, until_len) }?;
        stepped(out, task, || verified.0.once(until))
    })
}

/// Frees `verified`. A null `verified` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_verified_free(verified: Option<Box<LunarlightVerified>>) {
    drop(verified);
}

/// What `task` asks, as JSON, which lasts as long as the task.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_once_task_question(
    task: Option<&LunarlightOnceTask>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        told(out, LunarlightStr::of(held(task, "the task")?.0.question()))
    })
}

/// Takes `task` on with the answer the JSON at `answer` writes, and answers
/// as `lunarlight_verified_once` does. The task is taken whatever the call
/// comes to, and is not freed by the host after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function,
/// and `task` is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_once_task_answer(
    task: Option<Box<LunarlightOnceTask>>,
    answer: *const u8,
    answer_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    next: Option<&mut MaybeUninit<Option<Box<LunarlightOnceTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let task = held(task, "the task")?;
        // SAFETY: the caller lends `answer_len` bytes at `answer`.
        let answer = unsafe { text(answer, answer_len) }?;
        stepped(out, next, || task.0.answer(answer))
    })
}

/// Frees `task`, which then asks nothing more. A null `task` is nothing to
/// free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_once_task_free(task: Option<Box<LunarlightOnceTask>>) {
    drop(task);
}

/// What the step `step` makes comes to: the delivery written to `out`, or
/// the task written to `task`.
fn stepped(
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightOnceTask>>>>,
    step: impl FnOnce() -> Step<Verified>,
) -> Result<LunarlightStatus, Failure> {
    let (out, task) = (place(out)?, place(task)?);
    match step() {
        Step::Done(done) => handed(Some(out), LunarlightVerified(done?)),
        Step::Asks(asks) => {
            task.write(Some(Box::new(LunarlightOnceTask(asks))));
            Ok(LunarlightStatus::Asks)
        }
    }
}

/// The refusal of the kind named at `kind` about what the JSON at `about`
/// describes, `{ "what", "timing" }`, as the engine tells it, written into
/// `refusal`, for a host that makes one itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_refused(
    kind: *const u8,
    kind_len: usize,
    about: *const u8,
    about_len: usize,
    refusal: Option<&mut MaybeUninit<LunarlightFailure>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `kind_len` bytes at `kind`.
        let kind = unsafe { text(kind, kind_len) }?;
        // SAFETY: the caller lends `about_len` bytes at `about`.
        let about = unsafe { text(about, about_len) }?;
        refused(refusal, &webhook::refused(kind, about)?)
    })
}

/// What a refusal says of the time the text at `name` names, where it is
/// not accepted: `is not valid yet` of `not_yet`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_timing(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        answered(out, webhook::timing(name)?)
    })
}
