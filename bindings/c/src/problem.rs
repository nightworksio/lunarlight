//! A problem's document, problems said once, a code's declaration and a
//! retry's wait, over the bridge's `problem` module, whose doc writes every
//! request and answer.

use std::mem::MaybeUninit;

use lunarlight_bridge::problem;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, called, place, text, told,
};

/// The document of the problem the JSON at `problem` writes, and the exit
/// code a process that ends on it exits with: `{ "document", "exit" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_problem_document(
    problem: *const u8,
    problem_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `problem_len` bytes at `problem`.
        let problem = unsafe { text(problem, problem_len) }?;
        Ok(answered(out, problem::document(problem)?))
    })
}

/// The problems the JSON list at `problems` writes, each said once, in the
/// order they first came, with how often it came.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_problem_folded(
    problems: *const u8,
    problems_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `problems_len` bytes at `problems`.
        let problems = unsafe { text(problems, problems_len) }?;
        Ok(answered(out, problem::folded(problems)?))
    })
}

/// Whether what the JSON at `declared` declares about a code explains it,
/// and its exit is a failure's.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_problem_explained(
    declared: *const u8,
    declared_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `declared_len` bytes at `declared`.
        let declared = unsafe { text(declared, declared_len) }?;
        Ok(told(out, problem::explained(declared)?))
    })
}

/// What the retry the JSON at `retry` writes comes to after its attempt:
/// `{ "wait_ms", "said" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_problem_retry(
    retry: *const u8,
    retry_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `retry_len` bytes at `retry`.
        let retry = unsafe { text(retry, retry_len) }?;
        Ok(answered(out, problem::retry(retry)?))
    })
}
