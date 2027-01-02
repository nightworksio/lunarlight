//! A redactor's and a stream's calls lent a null.

use std::ptr;

use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

#[cfg(feature = "redact")]
#[test]
fn a_redactor_s_calls_refuse_a_null_and_free_one() {
    use lunarlight_c::redact::{
        lunarlight_alike_difference, lunarlight_alike_free, lunarlight_alike_new,
        lunarlight_redact_standard, lunarlight_redactor_free, lunarlight_redactor_left_out,
        lunarlight_redactor_new, lunarlight_redactor_scan, lunarlight_redactor_stream,
        lunarlight_redactor_taken, lunarlight_redactor_text, lunarlight_redactor_texts,
        lunarlight_redactor_value, lunarlight_stream_finish, lunarlight_stream_free,
        lunarlight_stream_push, lunarlight_stream_report,
    };

    use super::super::surface::redact::Redactor;

    let redactor = Redactor::new("{}", &[]).unwrap();
    let lent = redactor.0.lent();

    unplaced(|failure| lunarlight_redact_standard(None, failure));
    unplaced(|failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_redactor_new(b"{}".as_ptr(), 2, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_redactor_text(lent, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the texts are lent for the call.
        unsafe { lunarlight_redactor_texts(lent, b"[]".as_ptr(), 2, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_redactor_taken(lent, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_redactor_scan(lent, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_redactor_left_out(lent, None, failure));
    unplaced(|failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_redactor_value(lent, b"1".as_ptr(), 1, None, failure) }
    });
    unplaced(|failure| lunarlight_redactor_stream(lent, None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_stream_push(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_stream_finish(None, None, failure));
    unplaced(|failure| lunarlight_stream_report(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_alike_new(true, ptr::null(), 0, true, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_alike_difference(None, NOTHING, 0, NOTHING, 0, None, failure) }
    });

    unheld("the redactor", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_redactor_text(None, NOTHING, 0, out, failure) }
    });
    unheld("the redactor", |out, failure| {
        // SAFETY: the texts are lent for the call.
        unsafe { lunarlight_redactor_texts(None, b"[]".as_ptr(), 2, out, failure) }
    });
    unheld("the redactor", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_redactor_taken(None, NOTHING, 0, out, failure) }
    });
    unheld("the redactor", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_redactor_scan(None, NOTHING, 0, out, failure) }
    });
    unheld("the redactor", |out, failure| {
        lunarlight_redactor_left_out(None, out, failure)
    });
    unheld("the redactor", |out, failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_redactor_value(None, b"1".as_ptr(), 1, out, failure) }
    });
    unheld("the redactor", |out, failure| {
        lunarlight_redactor_stream(None, None, out, failure)
    });
    unheld("the stream", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_stream_push(None, NOTHING, 0, out, failure) }
    });
    unheld("the stream", |out, failure| {
        lunarlight_stream_finish(None, out, failure)
    });
    unheld("the stream", |out, failure| {
        lunarlight_stream_report(None, out, failure)
    });
    unheld("the alike handle", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_alike_difference(None, NOTHING, 0, NOTHING, 0, out, failure) }
    });

    lunarlight_redactor_free(None);
    lunarlight_stream_free(None);
    lunarlight_alike_free(None);
}

#[cfg(feature = "redact")]
#[test]
fn a_spelling_and_a_name_s_calls_refuse_a_null() {
    use lunarlight_c::redact::{
        lunarlight_redact_holds, lunarlight_redact_is_reference, lunarlight_redact_refused,
        lunarlight_redact_spelled, lunarlight_redact_spellings,
    };

    use super::super::surface::secret::Secret;

    let value = Secret::new(b"a", None);
    unplaced(|failure| {
        // SAFETY: the spelling is lent for the call.
        unsafe { lunarlight_redact_spelled(b"base64".as_ptr(), 6, value.0.lent(), None, failure) }
    });
    unplaced(|failure| lunarlight_redact_spellings(value.0.lent(), false, None, failure));
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_redact_refused(b"leak".as_ptr(), 4, b"{}".as_ptr(), 2, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_redact_is_reference(b"A".as_ptr(), 1, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_redact_holds(b"[]".as_ptr(), 2, b"a".as_ptr(), 1, None, failure) }
    });

    unheld("the value", |out, failure| {
        // SAFETY: the spelling is lent for the call.
        unsafe { lunarlight_redact_spelled(b"url".as_ptr(), 3, None, out, failure) }
    });
    unheld("the value", |out, failure| {
        lunarlight_redact_spellings(None, false, out, failure)
    });
}

#[cfg(feature = "redact")]
#[test]
fn a_stream_lent_nowhere_to_answer_keeps_what_it_was_handed() {
    use lunarlight_c::redact::{lunarlight_stream_finish, lunarlight_stream_push};

    use super::super::surface::redact::Redactor;

    let redactor = Redactor::new("{}", &[]).unwrap();
    let mut stream = redactor.stream(None);
    // A line not yet ended, which a stream that took it would hold, and
    // write once the line ends.
    let piece = b"held ";
    unplaced(|failure| {
        // SAFETY: the piece is lent for the call.
        unsafe {
            lunarlight_stream_push(
                stream.0.lent_mut(),
                piece.as_ptr(),
                piece.len(),
                None,
                failure,
            )
        }
    });
    unplaced(|failure| lunarlight_stream_finish(stream.0.lent_mut(), None, failure));
    let mut written = stream.push(b"two\n");
    written.extend(stream.finish());
    assert_eq!(written, b"two\n");
}
