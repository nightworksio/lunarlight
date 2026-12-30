//! The boundary's own rules: a panic is told as a fault and never crosses
//! it, and what is lent is refused where it cannot be read.

use std::cell::Cell;
use std::{panic, ptr, slice, str};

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
fn a_quiet_hook_hands_on_every_panic_but_one_inside_a_call() {
    thread_local! {
        /// How many panics of this thread the test's hook was told of.
        static TOLD: Cell<usize> = const { Cell::new(0) };
    }
    // The tests run beside each other, and the hook is the process's, so
    // the hook in place is kept under the one counted here. That the
    // library puts its own hook in place over the one before it is held by
    // `tests/panic_hook.rs`, a binary of its own whose one test orders it.
    let earlier = panic::take_hook();
    panic::set_hook(quiet(Box::new(move |info| {
        TOLD.with(|told| told.set(told.get().saturating_add(1)));
        earlier(info);
    })));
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
    assert!(failure.said.ptr.is_null() && failure.said.len == 0);
    let mut failure = failure;
    // SAFETY: the failure is the library's, and is freed once.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
}

#[cfg(feature = "locale")]
#[test]
fn a_failure_hands_over_what_its_error_said_and_withholds_what_is_private() {
    let refused = lunarlight_bridge::locale::refused("malformed", r#"{ "subtag": "x$" }"#).unwrap();
    let mut failure = LunarlightFailure::of(&refused);
    // SAFETY: what was said is a buffer the library handed over.
    let said = unsafe { slice::from_raw_parts(failure.said.ptr, failure.said.len) };
    assert_eq!(
        said,
        br#"{"id":"locale.tag.malformed","arguments":{"subtag":null}}"#
    );
    // SAFETY: the failure is the library's, and is freed once.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
    assert!(failure.said.ptr.is_null() && failure.said.len == 0);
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
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
/// A handle of the tests' own, which holds a number.
struct Kept(u8, Broken);

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
handle!(Kept(u8));

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
#[test]
fn a_handle_that_is_not_there_is_named_where_it_is_refused() {
    let refused = held(None::<&Kept>, "the redactor").err().unwrap();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (Failure::REQUEST, "the redactor is null")
    );
    let kept = Kept::of(7);
    assert_eq!(
        held(Some(&kept), "the number").ok().map(|lent| lent.0),
        Some(7)
    );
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

/// The length a host that counts with a sign hands over for -1, and the
/// first one no slice may have. Nothing is read of either.
#[cfg(any(
    feature = "cloudevents",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
#[test]
fn a_length_that_is_more_than_memory_holds_is_refused_and_nothing_read() {
    let past = isize::MAX.unsigned_abs() + 1;
    let said = "a length is more than memory holds";
    for len in [usize::MAX, past] {
        // SAFETY: a length past what memory holds is refused unread.
        let refused = unsafe { bytes(b"hush".as_ptr(), len) }.unwrap_err();
        assert_eq!((refused.kind, refused.message.as_str()), ("request", said));
    }
    assert_eq!(counted::<u8>(past - 1), Ok(()));
    assert_eq!(counted::<u32>((past - 1) / 4), Ok(()));
    assert!(counted::<u32>(past / 4).is_err());
    #[cfg(feature = "redact")]
    {
        let (seven, none) = ([7_u32], [ptr::null()]);
        // SAFETY: a length past what memory holds is refused unread.
        let refused = unsafe { numbers(seven.as_ptr(), past / 4) }.unwrap_err();
        assert_eq!(refused.message, said);
        let lent = LunarlightSecrets {
            ptr: none.as_ptr(),
            len: past / size_of::<usize>(),
        };
        // SAFETY: a length past what memory holds is refused unread.
        let refused = unsafe { secrets(lent) }.unwrap_err();
        assert_eq!(refused.message, said);
    }
}

/// The kind and the message of `failed`.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
fn told_of(failed: Failure) -> (&'static str, String) {
    (failed.kind, failed.message)
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
#[test]
fn a_handle_a_call_broke_off_with_is_a_fault_from_then_on() {
    let said = "the handle was lent to a call that broke off, and is used no more";
    let mut kept = Kept::of(7);
    let (kind, _) = failed(|| {
        let mut lent = held(Some(&mut kept), "the handle")?;
        lent.0 = 8;
        panic!("hunter2")
    });
    assert_eq!(kind, FAULT);
    assert_eq!(kept.0, 8);
    let refused = held(Some(&kept), "the handle").err().unwrap();
    assert_eq!(told_of(refused), (FAULT, said.to_owned()));
    let refused = held(Some(&mut kept), "the handle").err().unwrap();
    assert_eq!(told_of(refused), (FAULT, said.to_owned()));
    let refused = held(Some(Box::new(kept)), "the handle").err().unwrap();
    assert_eq!(told_of(refused), (FAULT, said.to_owned()));
    // A call lent it read alone breaks it as well, and one that ends
    // breaks none.
    let read = Kept::of(1);
    let (kind, _) = failed(|| {
        let lent = held(Some(&read), "the handle")?;
        assert_eq!(lent.0, 2, "the panic the call breaks off with");
        Ok(LunarlightStatus::Done)
    });
    assert_eq!(kind, FAULT);
    assert!(held(Some(&read), "the handle").is_err());
    let whole = Kept::of(3);
    let done = called(None, || {
        let lent = held(Some(&whole), "the handle")?;
        assert_eq!(lent.0, 3);
        Ok(LunarlightStatus::Done)
    });
    assert_eq!(done, LunarlightStatus::Done);
    assert_eq!(
        held(Some(Box::new(whole)), "the handle")
            .ok()
            .map(|kept| kept.0),
        Some(3)
    );
}

#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "redact",
    feature = "webhook"
))]
#[test]
fn a_secret_a_call_broke_off_with_is_a_fault_in_a_list() {
    let secret = LunarlightSecret::of(Secret::new(b"hunter2", None));
    let handles = [ptr::from_ref(&secret)];
    let lent = || LunarlightSecrets {
        ptr: handles.as_ptr(),
        len: handles.len(),
    };
    // SAFETY: the list is of a handle that lives past the call.
    assert_eq!(unsafe { secrets(lent()) }.map(|found| found.len()), Ok(1));
    let (kind, _) = failed(|| {
        let _lent = held(Some(&secret), "the secret")?;
        panic!("hunter2")
    });
    assert_eq!(kind, FAULT);
    // SAFETY: the list is of a handle that lives past the call.
    let refused = unsafe { secrets(lent()) }.unwrap_err();
    assert_eq!(refused.kind, FAULT);
}
