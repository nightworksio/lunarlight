//! The boundary's own rules: a panic is told as a fault and never crosses
//! it, and what is lent is refused where it cannot be read.

use std::{ptr, slice, str};

use super::*;

/// The failure `called` wrote for `work`, read and freed.
fn failed(work: impl FnOnce() -> Result<LunarlightStatus, Failure>) -> (&'static str, String) {
    let mut failure = MaybeUninit::uninit();
    assert_eq!(called(Some(&mut failure), work), LunarlightStatus::Failed);
    // SAFETY: a call that failed wrote its failure.
    let mut failure = unsafe { failure.assume_init() };
    // SAFETY: a kind is text the library keeps.
    let kind = unsafe { slice::from_raw_parts(failure.kind.ptr, failure.kind.len) };
    let kind = str::from_utf8(kind).unwrap();
    // SAFETY: the message is a buffer the library handed over.
    let message = unsafe { slice::from_raw_parts(failure.message.ptr, failure.message.len) };
    let message = String::from_utf8(message.to_vec()).unwrap();
    let kind: &'static str = [FAULT, Failure::REQUEST, "kind"]
        .into_iter()
        .find(|known| *known == kind)
        .unwrap();
    // SAFETY: the failure is the library's, and is freed once.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
    (kind, message)
}

#[test]
fn a_panic_is_told_as_a_fault_and_goes_no_further() {
    let (kind, message) = failed(|| panic!("hunter2"));
    assert_eq!(
        (kind, message.as_str()),
        (FAULT, "the library broke off where it panicked")
    );
    assert_eq!(called(None, || panic!("hunter2")), LunarlightStatus::Failed);
}

#[test]
fn a_panic_beside_the_library_reaches_the_hook_it_would_without_it() {
    thread_local! {
        /// How many panics of this thread the test's hook was told of.
        static TOLD: Cell<usize> = const { Cell::new(0) };
    }
    assert_eq!(
        called(None, || Ok(LunarlightStatus::Done)),
        LunarlightStatus::Done
    );
    assert!(
        HOOKED.is_completed(),
        "a call puts the library's hook in place"
    );
    // The tests run beside each other, so another may have put the
    // library's hook in place before this one could put its own under it.
    // The test's hook is wrapped as the library wraps the hook before its
    // own, which holds whichever came first.
    let earlier = panic::take_hook();
    panic::set_hook(quiet(Box::new(move |info| {
        TOLD.with(|told| told.set(told.get().saturating_add(1)));
        earlier(info);
    })));
    // A panic inside a call, whose payload may quote what the call was
    // lent, reaches no hook the library's wraps.
    assert_eq!(called(None, || panic!("hunter2")), LunarlightStatus::Failed);
    assert_eq!(TOLD.with(Cell::get), 0);
    assert!(panic::catch_unwind(|| panic!("beside the library")).is_err());
    assert_eq!(TOLD.with(Cell::get), 1);
}

#[test]
fn a_thread_is_inside_a_call_for_as_long_as_it_runs_however_it_ends() {
    assert!(!inside());
    let status = called(None, || {
        assert!(inside(), "the call's own work is inside it");
        Ok(LunarlightStatus::Done)
    });
    assert_eq!(status, LunarlightStatus::Done);
    assert!(!inside());
    assert_eq!(called(None, || panic!("hunter2")), LunarlightStatus::Failed);
    assert!(!inside(), "a panic leaves the call it broke off");
    let nested = called(None, || {
        let inner = called(None, || Ok(LunarlightStatus::Done));
        assert_eq!(inner, LunarlightStatus::Done);
        assert!(inside(), "a call inside a call leaves the outer one inside");
        Ok(LunarlightStatus::Asks)
    });
    assert_eq!(nested, LunarlightStatus::Asks);
}

#[test]
fn a_status_is_told_as_it_is_and_a_failure_where_it_is_handed_one() {
    for status in [LunarlightStatus::Done, LunarlightStatus::Asks] {
        assert_eq!(called(None, || Ok(status)), status);
    }
    let refused = failed(|| Err(Failure::new("kind", "said")));
    assert_eq!(refused, ("kind", "said".to_owned()));
    assert_eq!(
        called(None, || Err(Failure::new("kind", "said"))),
        LunarlightStatus::Failed
    );
}

#[test]
fn a_failure_hands_over_its_detail_as_a_json_object() {
    let failure = LunarlightFailure::of(&Failure::new("kind", "said").with("what", "it"));
    // SAFETY: the detail is a buffer the library handed over.
    let detail = unsafe { slice::from_raw_parts(failure.detail.ptr, failure.detail.len) };
    assert_eq!(detail, br#"{"what":"it"}"#);
    let mut failure = failure;
    // SAFETY: the failure is the library's, and is freed once.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
#[test]
fn bytes_of_length_0_are_none_wherever_they_point() {
    // SAFETY: a length of 0 is read as none.
    assert_eq!(unsafe { bytes(ptr::null(), 0) }, Ok(&[][..]));
    // SAFETY: a null pointer with a length is refused, and never read.
    let refused = unsafe { bytes(ptr::null(), 2) }.unwrap_err();
    assert_eq!(
        refused.message,
        "a pointer to bytes of a length above 0 is null"
    );
    assert_eq!(refused.kind, Failure::REQUEST);
    let lent = b"lent";
    // SAFETY: the bytes are lent for the call.
    assert_eq!(unsafe { bytes(lent.as_ptr(), 3) }, Ok(&b"len"[..]));
}

#[cfg(feature = "secret")]
#[test]
fn text_that_is_not_utf8_is_refused_without_quoting_it() {
    let lent = b"\xffhunter2";
    // SAFETY: the bytes are lent for the call.
    let refused = unsafe { text(lent.as_ptr(), lent.len()) }.unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (Failure::REQUEST, "the text is not UTF-8")
    );
    // SAFETY: the bytes are lent for the call.
    assert_eq!(unsafe { text(lent[1..].as_ptr(), 7) }, Ok("hunter2"));
    // SAFETY: a null pointer is no text, and never read.
    assert_eq!(unsafe { text_or_none(ptr::null(), 4) }, Ok(None));
    // SAFETY: the bytes are lent for the call.
    let some = unsafe { text_or_none(lent[1..].as_ptr(), 2) };
    assert_eq!(some, Ok(Some("hu")));
}

#[cfg(feature = "redact")]
#[test]
fn numbers_are_read_only_from_where_a_number_may_start() {
    let lent: [u32; 3] = [1, 2, 3];
    // SAFETY: the numbers are lent for the call.
    assert_eq!(unsafe { numbers(lent.as_ptr(), 2) }, Ok(&[1, 2][..]));
    // SAFETY: a length of 0 is read as none.
    assert_eq!(unsafe { numbers(ptr::null(), 0) }, Ok(&[][..]));
    // SAFETY: a null pointer with a length is refused, and never read.
    let refused = unsafe { numbers(ptr::null(), 1) }.unwrap_err();
    assert_eq!(
        refused.message,
        "a pointer to numbers of a length above 0 is null"
    );
    let askew = lent.as_ptr().wrapping_byte_add(1);
    // SAFETY: a pointer out of line is refused, and never read.
    let refused = unsafe { numbers(askew, 1) }.unwrap_err();
    assert_eq!(
        refused.message,
        "the numbers do not start where a number of four bytes may"
    );
}

#[cfg(any(
    feature = "locale",
    feature = "secret",
    feature = "statement",
    feature = "webhook-id-token"
))]
#[test]
fn an_answer_that_is_absent_is_a_buffer_of_nothing() {
    let mut out = MaybeUninit::uninit();
    assert_eq!(
        answered_or_none(&mut out, None::<Vec<u8>>),
        LunarlightStatus::Done
    );
    // SAFETY: a call that is done wrote its answer.
    let none = unsafe { out.assume_init_read() };
    assert!(none.ptr.is_null());
    assert_eq!(none.len, 0);
    assert_eq!(
        answered_or_none(&mut out, Some("hi")),
        LunarlightStatus::Done
    );
    // SAFETY: a call that is done wrote its answer.
    let some = unsafe { out.assume_init() };
    assert_eq!(some.len, 2);
    // SAFETY: the buffer is the library's, and is freed once.
    unsafe { lunarlight_buffer_free(some.ptr, some.len) };
}

#[test]
fn a_buffer_the_host_writes_into_is_freed() {
    let mut out = MaybeUninit::uninit();
    assert_eq!(
        lunarlight_buffer_new(4, Some(&mut out), None),
        LunarlightStatus::Done
    );
    // SAFETY: a call that is done wrote its answer.
    let made = unsafe { out.assume_init() };
    // SAFETY: the buffer is the library's, and the host writes into it.
    unsafe { slice::from_raw_parts_mut(made.ptr, made.len) }.copy_from_slice(b"pass");
    // SAFETY: the buffer is the library's, and is freed once.
    unsafe { lunarlight_buffer_free(made.ptr, made.len) };
    assert_eq!(
        lunarlight_buffer_new(4, None, None),
        LunarlightStatus::Failed
    );
}

#[cfg(feature = "secret")]
#[test]
fn a_handle_is_one_that_is_sent_between_threads() {
    sent::<crate::secret::LunarlightSecret>();
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "secret",
    feature = "webhook"
))]
#[test]
fn a_handle_that_is_not_there_is_named_where_it_is_refused() {
    let refused = held(None::<&u8>, "the redactor").unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (Failure::REQUEST, "the redactor is null")
    );
    assert_eq!(held(Some(7), "the number"), Ok(7));
    let mut out = MaybeUninit::uninit();
    assert_eq!(handed(&mut out, 5_u8), LunarlightStatus::Done);
    // SAFETY: a call that is done wrote its answer.
    assert_eq!(unsafe { out.assume_init() }.as_deref(), Some(&5));
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    let refused = place(None::<&mut MaybeUninit<u8>>).unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (
            Failure::REQUEST,
            "the pointer the answer is written to is null"
        )
    );
    let mut out = MaybeUninit::<u8>::uninit();
    assert!(place(Some(&mut out)).is_ok());
}
