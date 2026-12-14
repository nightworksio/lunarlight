//! The bridge's `problem` module, through the C ABI.

use lunarlight_c::problem::{
    lunarlight_problem_document, lunarlight_problem_explained, lunarlight_problem_folded,
    lunarlight_problem_retry,
};

use super::{Failure, called, text};

pub fn document(problem: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the problem is lent for the call.
        unsafe { lunarlight_problem_document(problem.as_ptr(), problem.len(), out, failure) }
    })
    .map(text)
}

pub fn folded(problems: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the problems are lent for the call.
        unsafe { lunarlight_problem_folded(problems.as_ptr(), problems.len(), out, failure) }
    })
    .map(text)
}

pub fn explained(declared: &str) -> Result<bool, Failure> {
    called(|out, failure| {
        // SAFETY: the declaration is lent for the call.
        unsafe { lunarlight_problem_explained(declared.as_ptr(), declared.len(), out, failure) }
    })
}

pub fn retry(retry: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the retry is lent for the call.
        unsafe { lunarlight_problem_retry(retry.as_ptr(), retry.len(), out, failure) }
    })
    .map(text)
}
