//! `egress`'s address check, over the bridge's `egress` module, whose doc
//! writes the policy, the dial, the handshake and what each answers.
//!
//! A policy is made once, `lunarlight_egress_new`, and judges each dial
//! and each WebSocket's handshake. Where it looks a name up, it answers
//! `ASKS` with a task whose question asks the host's resolver, and
//! `lunarlight_lookup_task_answer` takes the task on with what the
//! resolver answered.

use std::mem::MaybeUninit;

use lunarlight_bridge::egress::Egress;
use lunarlight_bridge::{Failure, Task};

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, called, handed,
    held, secrets, text,
};
use crate::secret::LunarlightSecrets;
use crate::task::{self, Asking};

/// A policy of where a connection may be made.
pub struct LunarlightEgress(Egress);

/// A dial or a handshake being judged, which waits for the host's resolver
/// to say what a name stands for.
pub struct LunarlightLookupTask(Task<String>);

/// The policy the JSON at `policy` writes.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_egress_new(
    policy: *const u8,
    policy_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightEgress>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `policy_len` bytes at `policy`.
        let policy = unsafe { text(policy, policy_len) }?;
        handed(out, LunarlightEgress(Egress::new(policy)?))
    })
}

/// The dial the JSON at `dial` writes, as the policy lets it be made:
/// `DONE` with `{ "host", "addresses" }` written to `out`, or `ASKS` with
/// the task that waits for the host's resolver written to `task`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_egress_dialing(
    egress: Option<&LunarlightEgress>,
    dial: *const u8,
    dial_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightLookupTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let egress = held(egress, "the policy")?;
        // SAFETY: the caller lends `dial_len` bytes at `dial`.
        let dial = unsafe { text(dial, dial_len) }?;
        task::stepped(out, task, || egress.0.dialing(dial))
    })
}

/// The WebSocket's handshake the JSON at `handshake` writes, as the policy
/// lets it be sent, each secret of its headers the one at its place among
/// the handles of `secrets`, which are lent for the call: `DONE` with
/// `{ "url", "addresses" }` written to `out`, or `ASKS` with the task that
/// waits for the host's resolver written to `task`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_egress_opening(
    egress: Option<&LunarlightEgress>,
    handshake: *const u8,
    handshake_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightLookupTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let egress = held(egress, "the policy")?;
        // SAFETY: the caller lends `handshake_len` bytes at `handshake`.
        let handshake = unsafe { text(handshake, handshake_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        task::stepped(out, task, || egress.0.opening(handshake, &secrets))
    })
}

/// Frees `egress`. A null `egress` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_egress_free(egress: Option<Box<LunarlightEgress>>) {
    drop(egress);
}

/// What `task` asks, as JSON, which lasts as long as the task.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_lookup_task_question(
    task: Option<&LunarlightLookupTask>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    task::question(task, out, failure)
}

/// Takes `task` on with the answer the JSON at `answer` writes, and answers
/// as `lunarlight_egress_dialing` does. The task is taken whatever the call
/// comes to, and is not freed by the host after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function,
/// and `task` is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_lookup_task_answer(
    task: Option<Box<LunarlightLookupTask>>,
    answer: *const u8,
    answer_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    next: Option<&mut MaybeUninit<Option<Box<LunarlightLookupTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `answer_len` bytes at `answer`, and uses
    // `task` no more, as `task::answer` asks.
    unsafe { task::answer(task, answer, answer_len, out, next, failure) }
}

/// Frees `task`, which then asks nothing more. A null `task` is nothing to
/// free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_lookup_task_free(task: Option<Box<LunarlightLookupTask>>) {
    drop(task);
}

impl Asking for LunarlightLookupTask {
    type Answer = String;
    type Out = LunarlightBuffer;

    fn of(task: Task<String>) -> Self {
        Self(task)
    }

    fn task(&self) -> &Task<String> {
        &self.0
    }

    fn taken(self) -> Task<String> {
        self.0
    }

    fn done(
        out: &mut MaybeUninit<LunarlightBuffer>,
        answer: String,
    ) -> Result<LunarlightStatus, Failure> {
        answered(Some(out), answer)
    }
}
