//! Every function of the C ABI lent a null where it wants a handle or a
//! place for its answer: each refuses it as a request written wrong, names
//! the handle, and refuses an answer with nowhere to go before it reads or
//! does anything else, so a stream, a replay or a once-only store is left
//! as it was. Each handle's `_free` takes a null as nothing to free.

use std::ptr;

#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "openid",
    feature = "redact",
    feature = "webhook"
))]
use lunarlight_c::secret::LunarlightSecrets;

#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
use super::surface::Out;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "secret",
    feature = "webhook"
))]
use super::unheld;
use super::unplaced;

#[cfg(feature = "cassette")]
mod cassette;
#[cfg(feature = "doctor")]
mod doctor;
#[cfg(feature = "egress")]
mod egress;
#[cfg(feature = "redact")]
mod learned;
#[cfg(feature = "locale")]
mod locale;
#[cfg(feature = "messageformat")]
mod messageformat;
#[cfg(feature = "openid")]
mod openid;
#[cfg(feature = "redact")]
mod redact;
#[cfg(feature = "trace")]
mod trace;
#[cfg(feature = "webhook")]
mod webhook;

/// Nothing lent: a pointer of length 0, which no call reads.
const NOTHING: *const u8 = ptr::null();

/// No secrets lent.
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "openid",
    feature = "redact",
    feature = "webhook"
))]
const NO_SECRETS: LunarlightSecrets = LunarlightSecrets {
    ptr: ptr::null(),
    len: 0,
};

#[test]
fn the_versions_and_a_buffer_refuse_an_answer_with_nowhere_to_go() {
    use lunarlight_c::abi::{lunarlight_buffer_free, lunarlight_buffer_new};
    use lunarlight_c::lunarlight_versions;

    unplaced(|failure| lunarlight_versions(None, failure));
    unplaced(|failure| lunarlight_buffer_new(4, None, failure));
    // SAFETY: a null buffer of length 0 is nothing to free.
    unsafe { lunarlight_buffer_free(ptr::null_mut(), 0) };
}

#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
#[test]
fn a_task_refuses_a_null_and_frees_one() {
    use lunarlight_c::task::{
        lunarlight_task_answer, lunarlight_task_free, lunarlight_task_question,
    };

    unplaced(|failure| lunarlight_task_question(None, None, failure));
    let mut next = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_task_answer(None, NOTHING, 0, None, Some(&mut next), failure) }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_task_answer(None, NOTHING, 0, Some(&mut out), None, failure) }
    });
    unheld("the task", |out, failure| {
        lunarlight_task_question(None, out, failure)
    });
    let mut next = Out::uninit();
    unheld("the task", |out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe { lunarlight_task_answer(None, b"{}".as_ptr(), 2, out, Some(&mut next), failure) }
    });
    lunarlight_task_free(None);
}

#[cfg(feature = "secret")]
#[test]
fn a_secret_refuses_a_null_and_frees_one() {
    use lunarlight_c::secret::{
        lunarlight_secret_bound, lunarlight_secret_bound_to, lunarlight_secret_expose,
        lunarlight_secret_free, lunarlight_secret_list_free, lunarlight_secret_list_len,
        lunarlight_secret_list_secret, lunarlight_secret_name, lunarlight_secret_new,
        lunarlight_secret_redacted, lunarlight_secret_same, lunarlight_secret_with_expires,
    };

    use super::surface::secret::Secret;

    unplaced(|failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_secret_new(b"x".as_ptr(), 1, NOTHING, 0, None, failure) }
    });
    let secret = Secret::new(b"hunter2", None);
    unplaced(|failure| lunarlight_secret_with_expires(secret.0.lent(), 1.0, None, failure));
    unplaced(|failure| {
        // SAFETY: the list is lent for the call.
        unsafe {
            lunarlight_secret_bound_to(secret.0.lent(), b"[]".as_ptr(), 2, false, None, failure)
        }
    });
    unheld("the secret", |out, failure| {
        // SAFETY: the list is lent for the call.
        unsafe { lunarlight_secret_bound_to(None, b"[]".as_ptr(), 2, false, out, failure) }
    });
    unplaced(|failure| lunarlight_secret_name(secret.0.lent(), None, failure));
    unplaced(|failure| lunarlight_secret_bound(secret.0.lent(), None, failure));
    unplaced(|failure| lunarlight_secret_expose(secret.0.lent(), None, failure));
    unplaced(|failure| lunarlight_secret_redacted(secret.0.lent(), None, failure));
    unplaced(|failure| lunarlight_secret_same(secret.0.lent(), secret.0.lent(), None, failure));
    unheld("the secret", |out, failure| {
        lunarlight_secret_with_expires(None, 1.0, out, failure)
    });
    unheld("the secret", |out, failure| {
        lunarlight_secret_name(None, out, failure)
    });
    unheld("the secret", |out, failure| {
        lunarlight_secret_bound(None, out, failure)
    });
    unheld("the secret", |out, failure| {
        lunarlight_secret_expose(None, out, failure)
    });
    unheld("the secret", |out, failure| {
        lunarlight_secret_redacted(None, out, failure)
    });
    unheld("the secret", |out, failure| {
        lunarlight_secret_same(None, secret.0.lent(), out, failure)
    });
    unheld("the other secret", |out, failure| {
        lunarlight_secret_same(secret.0.lent(), None, out, failure)
    });
    unplaced(|failure| lunarlight_secret_list_len(None, None, failure));
    unplaced(|failure| lunarlight_secret_list_secret(None, 0, None, failure));
    unheld("the list", |out, failure| {
        lunarlight_secret_list_len(None, out, failure)
    });
    unheld("the list", |out, failure| {
        lunarlight_secret_list_secret(None, 0, out, failure)
    });
    lunarlight_secret_free(None);
    lunarlight_secret_list_free(None);
}

#[cfg(feature = "statement")]
#[test]
fn a_statement_s_calls_refuse_an_answer_with_nowhere_to_go() {
    use lunarlight_c::statement::{
        lunarlight_statement_detect, lunarlight_statement_format, lunarlight_statement_formats,
        lunarlight_statement_read,
    };

    unplaced(|failure| lunarlight_statement_formats(None, failure));
    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_statement_format(b"mt940".as_ptr(), 5, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_statement_detect(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the options are lent for the call.
        unsafe { lunarlight_statement_read(NOTHING, 0, b"{}".as_ptr(), 2, None, failure) }
    });
}

#[cfg(feature = "problem")]
#[test]
fn a_problem_s_calls_refuse_an_answer_with_nowhere_to_go() {
    use lunarlight_c::problem::{
        lunarlight_problem_document, lunarlight_problem_explained, lunarlight_problem_folded,
        lunarlight_problem_retry,
    };

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_problem_document(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_problem_folded(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_problem_explained(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_problem_retry(NOTHING, 0, None, failure) }
    });
}
