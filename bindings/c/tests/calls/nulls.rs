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
use super::{unheld, unplaced};

/// Nothing lent: a pointer of length 0, which no call reads.
const NOTHING: *const u8 = ptr::null();

/// No secrets lent.
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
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
        lunarlight_secret_expose, lunarlight_secret_free, lunarlight_secret_name,
        lunarlight_secret_new, lunarlight_secret_redacted, lunarlight_secret_same,
        lunarlight_secret_with_expires,
    };

    use super::surface::secret::Secret;

    unplaced(|failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_secret_new(b"x".as_ptr(), 1, NOTHING, 0, None, failure) }
    });
    let secret = Secret::new(b"hunter2", None);
    unplaced(|failure| lunarlight_secret_with_expires(secret.0.lent(), 1.0, None, failure));
    unplaced(|failure| lunarlight_secret_name(secret.0.lent(), None, failure));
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
    lunarlight_secret_free(None);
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

#[cfg(feature = "locale")]
mod locale {
    use lunarlight_c::locale::{
        lunarlight_accept_language_free, lunarlight_accept_language_lookup,
        lunarlight_accept_language_ranges, lunarlight_accept_language_read,
        lunarlight_accept_language_refused, lunarlight_locale_fallbacks, lunarlight_locale_filter,
        lunarlight_locale_is_iso_639_1, lunarlight_locale_lookup,
        lunarlight_locale_read_any_spelled, lunarlight_locale_read_spelled,
        lunarlight_locale_refused, lunarlight_locale_shortened, lunarlight_locale_write_spelled,
        lunarlight_range_free, lunarlight_range_matches, lunarlight_range_of,
        lunarlight_range_parse, lunarlight_range_text, lunarlight_tag_canonical,
        lunarlight_tag_direction, lunarlight_tag_english_name, lunarlight_tag_free,
        lunarlight_tag_maximize, lunarlight_tag_minimize, lunarlight_tag_named,
        lunarlight_tag_own_name, lunarlight_tag_parse, lunarlight_tag_parts, lunarlight_tag_text,
        lunarlight_tag_validate,
    };

    use super::super::surface::locale::{Range, Tag};
    use super::super::surface::{Out, checked};
    use super::{NOTHING, unheld, unplaced};

    #[test]
    fn every_call_refuses_an_answer_with_nowhere_to_go() {
        let (tag, range) = (Tag::parse(b"nl").unwrap(), Range::parse(b"nl").unwrap());
        let tagged = tag.0.lent();

        unplaced(|failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_tag_parse(b"nl".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_tag_named(b"Dutch".as_ptr(), 5, None, failure) }
        });
        unplaced(|failure| lunarlight_tag_text(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_parts(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_canonical(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_maximize(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_minimize(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_english_name(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_own_name(tagged, None, failure));
        unplaced(|failure| lunarlight_tag_direction(tagged, None, failure));
        unplaced(|failure| {
            // SAFETY: the code is lent for the call.
            unsafe { lunarlight_locale_is_iso_639_1(b"nl".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_range_parse(b"nl".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| lunarlight_range_of(tagged, None, failure));
        unplaced(|failure| lunarlight_range_text(range.0.lent(), None, failure));
        unplaced(|failure| lunarlight_range_matches(range.0.lent(), tagged, None, failure));
        unplaced(|failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_locale_shortened(b"nl".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: both are lent for the call.
            unsafe { lunarlight_locale_filter(b"[]".as_ptr(), 2, b"[]".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: both are lent for the call.
            unsafe { lunarlight_locale_lookup(b"[]".as_ptr(), 2, b"[]".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the tags are lent for the call.
            unsafe { lunarlight_locale_fallbacks(b"[]".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the header is lent for the call.
            unsafe { lunarlight_accept_language_read(b"nl".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| lunarlight_accept_language_ranges(None, None, failure));
        unplaced(|failure| lunarlight_accept_language_refused(None, None, failure));
        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_accept_language_lookup(None, NOTHING, 0, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_locale_read_spelled(
                    b"bcp47".as_ptr(),
                    5,
                    b"nl".as_ptr(),
                    2,
                    None,
                    failure,
                )
            }
        });
        let mut spelling = Out::uninit();
        unplaced(|failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_locale_read_any_spelled(
                    b"nl".as_ptr(),
                    2,
                    None,
                    Some(&mut spelling),
                    failure,
                )
            }
        });
        let mut read = Out::uninit();
        unplaced(|failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_locale_read_any_spelled(
                    b"nl".as_ptr(),
                    2,
                    Some(&mut read),
                    None,
                    failure,
                )
            }
        });
        unplaced(|failure| {
            // SAFETY: the spelling is lent for the call.
            unsafe { lunarlight_locale_write_spelled(b"bcp47".as_ptr(), 5, tagged, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_locale_refused(b"tag".as_ptr(), 3, b"{}".as_ptr(), 2, None, failure)
            }
        });
    }

    #[test]
    fn every_call_refuses_a_null_handle_and_frees_one() {
        let (tag, range) = (Tag::parse(b"nl").unwrap(), Range::parse(b"nl").unwrap());
        let tagged = tag.0.lent();

        unheld("the tag", |out, failure| {
            lunarlight_tag_text(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_parts(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_canonical(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_maximize(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_minimize(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_english_name(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_own_name(None, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_tag_direction(None, out, failure)
        });
        let unvalidated = checked(|failure| lunarlight_tag_validate(None, failure));
        assert_eq!(unvalidated.unwrap_err().message, "the tag is null");
        unheld("the tag", |out, failure| {
            lunarlight_range_of(None, out, failure)
        });
        unheld("the range", |out, failure| {
            lunarlight_range_text(None, out, failure)
        });
        unheld("the range", |out, failure| {
            lunarlight_range_matches(None, tagged, out, failure)
        });
        unheld("the tag", |out, failure| {
            lunarlight_range_matches(range.0.lent(), None, out, failure)
        });
        unheld("the header", |out, failure| {
            lunarlight_accept_language_ranges(None, out, failure)
        });
        unheld("the header", |out, failure| {
            lunarlight_accept_language_refused(None, out, failure)
        });
        unheld("the header", |out, failure| {
            // SAFETY: the tags are lent for the call.
            unsafe { lunarlight_accept_language_lookup(None, b"[]".as_ptr(), 2, out, failure) }
        });
        unheld("the tag", |out, failure| {
            // SAFETY: the spelling is lent for the call.
            unsafe { lunarlight_locale_write_spelled(b"bcp47".as_ptr(), 5, None, out, failure) }
        });

        lunarlight_tag_free(None);
        lunarlight_range_free(None);
        lunarlight_accept_language_free(None);
    }
}

#[cfg(feature = "messageformat")]
mod messageformat {
    use lunarlight_c::messageformat::{
        lunarlight_message_arguments, lunarlight_message_check, lunarlight_message_compare,
        lunarlight_message_format, lunarlight_message_free, lunarlight_message_parse,
        lunarlight_messageformat_is_function_error, lunarlight_messageformat_number,
        lunarlight_plural_forms_categories, lunarlight_plural_forms_evaluate,
        lunarlight_plural_forms_form, lunarlight_plural_forms_free,
        lunarlight_plural_forms_from_header, lunarlight_plural_forms_nplurals,
        lunarlight_plural_forms_parse, lunarlight_plural_forms_written,
        lunarlight_plural_rules_cardinal, lunarlight_plural_rules_categories,
        lunarlight_plural_rules_category, lunarlight_plural_rules_free,
        lunarlight_plural_rules_ordinal, lunarlight_plural_rules_samples,
    };

    use super::super::surface::Out;
    use super::super::surface::messageformat::Message;
    use super::{NOTHING, unheld, unplaced};

    #[test]
    fn every_call_refuses_an_answer_with_nowhere_to_go() {
        let message = Message::parse("hi", "mf2").unwrap();
        let lent = message.0.lent();

        unplaced(|failure| {
            // SAFETY: the number is lent for the call.
            unsafe { lunarlight_messageformat_number(b"1".as_ptr(), 1, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the kind is lent for the call.
            unsafe { lunarlight_messageformat_is_function_error(b"x".as_ptr(), 1, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_message_parse(b"hi".as_ptr(), 2, b"mf2".as_ptr(), 3, None, failure)
            }
        });
        unplaced(|failure| lunarlight_message_arguments(lent, None, failure));
        unplaced(|failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_message_check(lent, b"en".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| lunarlight_message_compare(lent, lent, None, failure));
        let mut task = Out::uninit();
        unplaced(|failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_message_format(lent, b"{}".as_ptr(), 2, None, Some(&mut task), failure)
            }
        });
        let mut out = Out::uninit();
        unplaced(|failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_message_format(lent, b"{}".as_ptr(), 2, Some(&mut out), None, failure)
            }
        });
        unplaced(|failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_plural_rules_cardinal(b"en".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_plural_rules_ordinal(b"en".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the number is lent for the call.
            unsafe { lunarlight_plural_rules_category(None, b"1".as_ptr(), 1, None, failure) }
        });
        unplaced(|failure| lunarlight_plural_rules_categories(None, None, failure));
        unplaced(|failure| lunarlight_plural_rules_samples(None, None, failure));
        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_plural_forms_parse(NOTHING, 0, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_plural_forms_from_header(NOTHING, 0, None, failure) }
        });
        unplaced(|failure| lunarlight_plural_forms_nplurals(None, None, failure));
        unplaced(|failure| {
            // SAFETY: the count is lent for the call.
            unsafe { lunarlight_plural_forms_evaluate(None, b"1".as_ptr(), 1, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the count is lent for the call.
            unsafe { lunarlight_plural_forms_form(None, b"1".as_ptr(), 1, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_plural_forms_categories(None, b"en".as_ptr(), 2, None, failure) }
        });
        unplaced(|failure| lunarlight_plural_forms_written(None, None, failure));
    }

    #[test]
    fn every_call_refuses_a_null_handle_and_frees_one() {
        let message = Message::parse("hi", "mf2").unwrap();
        let lent = message.0.lent();

        unheld("the message", |out, failure| {
            lunarlight_message_arguments(None, out, failure)
        });
        unheld("the message", |out, failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_message_check(None, b"en".as_ptr(), 2, out, failure) }
        });
        unheld("the message", |out, failure| {
            lunarlight_message_compare(None, lent, out, failure)
        });
        unheld("the source", |out, failure| {
            lunarlight_message_compare(lent, None, out, failure)
        });
        let mut task = Out::uninit();
        unheld("the message", |out, failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_message_format(None, b"{}".as_ptr(), 2, out, Some(&mut task), failure)
            }
        });
        unheld("the rules handle", |out, failure| {
            // SAFETY: the number is lent for the call.
            unsafe { lunarlight_plural_rules_category(None, b"1".as_ptr(), 1, out, failure) }
        });
        unheld("the rules handle", |out, failure| {
            lunarlight_plural_rules_categories(None, out, failure)
        });
        unheld("the rules handle", |out, failure| {
            lunarlight_plural_rules_samples(None, out, failure)
        });
        unheld("the forms handle", |out, failure| {
            lunarlight_plural_forms_nplurals(None, out, failure)
        });
        unheld("the forms handle", |out, failure| {
            // SAFETY: the count is lent for the call.
            unsafe { lunarlight_plural_forms_evaluate(None, b"1".as_ptr(), 1, out, failure) }
        });
        unheld("the forms handle", |out, failure| {
            // SAFETY: the count is lent for the call.
            unsafe { lunarlight_plural_forms_form(None, b"1".as_ptr(), 1, out, failure) }
        });
        unheld("the forms handle", |out, failure| {
            // SAFETY: the locale is lent for the call.
            unsafe { lunarlight_plural_forms_categories(None, b"en".as_ptr(), 2, out, failure) }
        });
        unheld("the forms handle", |out, failure| {
            lunarlight_plural_forms_written(None, out, failure)
        });

        lunarlight_message_free(None);
        lunarlight_plural_rules_free(None);
        lunarlight_plural_forms_free(None);
    }
}

#[cfg(feature = "redact")]
#[test]
fn a_redactor_s_calls_refuse_a_null_and_free_one() {
    use lunarlight_c::redact::{
        lunarlight_alike_difference, lunarlight_alike_free, lunarlight_alike_new,
        lunarlight_redact_refused, lunarlight_redact_spelled, lunarlight_redact_spellings,
        lunarlight_redact_standard, lunarlight_redactor_free, lunarlight_redactor_new,
        lunarlight_redactor_stream, lunarlight_redactor_taken, lunarlight_redactor_text,
        lunarlight_redactor_texts, lunarlight_redactor_value, lunarlight_stream_finish,
        lunarlight_stream_free, lunarlight_stream_push, lunarlight_stream_report,
    };

    use super::surface::redact::Redactor;

    let redactor = Redactor::new("{}", &[]).unwrap();
    let lent = redactor.0.lent();

    unplaced(|failure| lunarlight_redact_standard(None, failure));
    unplaced(|failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_redactor_new(b"{}".as_ptr(), 2, NO_SECRETS, None, failure) }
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
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_redact_spelled(b"url".as_ptr(), 3, b"a".as_ptr(), 1, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_redact_spellings(b"a".as_ptr(), 1, false, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_redact_refused(b"leak".as_ptr(), 4, b"{}".as_ptr(), 2, None, failure) }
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
fn a_stream_lent_nowhere_to_answer_keeps_what_it_was_handed() {
    use lunarlight_c::redact::{lunarlight_stream_finish, lunarlight_stream_push};

    use super::surface::redact::Redactor;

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

#[cfg(feature = "redact")]
mod learned {
    use lunarlight_c::redact::learned::{
        lunarlight_gate_check, lunarlight_gate_finds, lunarlight_gate_free, lunarlight_gate_new,
        lunarlight_gate_redacted, lunarlight_learned_crowded, lunarlight_learned_crowded_past,
        lunarlight_learned_free, lunarlight_learned_gate, lunarlight_learned_keep,
        lunarlight_learned_keep_until, lunarlight_learned_many, lunarlight_learned_margin,
        lunarlight_learned_new, lunarlight_learned_redactor, lunarlight_learned_retained,
        lunarlight_learned_sent, lunarlight_learned_spelled, lunarlight_learned_told,
        lunarlight_told_free, lunarlight_told_new, lunarlight_told_now, lunarlight_told_set,
    };

    use super::super::surface::redact::{Gate, Learned, Redactor, Told};
    use super::super::surface::secret::Secret;
    use super::super::surface::{Out, checked};
    use super::{NO_SECRETS, NOTHING, unheld, unplaced};

    #[test]
    fn every_call_refuses_an_answer_with_nowhere_to_go() {
        let (learned, told) = (Learned::new("{}", 4, &[]).unwrap(), Told::new());
        let held = learned.0.lent();

        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_new(NO_SECRETS, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_finds(None, NOTHING, 0, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_check(None, NOTHING, 0, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_redacted(None, None, NOTHING, 0, None, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the rules are lent for the call.
            unsafe { lunarlight_learned_new(b"{}".as_ptr(), 2, 4, NO_SECRETS, None, failure) }
        });
        unplaced(|failure| lunarlight_learned_told(held, told.0.lent(), None, failure));
        unplaced(|failure| lunarlight_learned_margin(held, 1.0, None, failure));
        unplaced(|failure| lunarlight_learned_retained(held, 1.0, None, failure));
        unplaced(|failure| lunarlight_learned_crowded_past(held, 1, None, failure));
        unplaced(|failure| lunarlight_learned_spelled(held, None, failure));
        unplaced(|failure| lunarlight_learned_many(held, None, failure));
        let mut count = Out::uninit();
        unplaced(|failure| lunarlight_learned_crowded(held, None, Some(&mut count), failure));
        let mut crowded = Out::uninit();
        unplaced(|failure| lunarlight_learned_crowded(held, Some(&mut crowded), None, failure));
        unplaced(|failure| lunarlight_learned_redactor(held, None, failure));
        unplaced(|failure| lunarlight_learned_gate(held, None, failure));
        unplaced(|failure| lunarlight_told_new(None, failure));
        unplaced(|failure| lunarlight_told_now(told.0.lent(), None, failure));
    }

    #[test]
    fn every_call_refuses_a_null_handle_and_frees_one() {
        let (gate, redactor) = (Gate::new(&[]).unwrap(), Redactor::new("{}", &[]).unwrap());
        let (learned, told) = (Learned::new("{}", 4, &[]).unwrap(), Told::new());
        let secret = Secret::new(b"hunter2", None);
        let held = learned.0.lent();

        unheld("the gate", |out, failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_finds(None, NOTHING, 0, out, failure) }
        });
        unheld("the gate", |out, failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_check(None, NOTHING, 0, out, failure) }
        });
        unheld("the gate", |out, failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_redacted(None, redactor.0.lent(), NOTHING, 0, out, failure) }
        });
        unheld("the redactor", |out, failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_gate_redacted(gate.0.lent(), None, NOTHING, 0, out, failure) }
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_told(None, told.0.lent(), out, failure)
        });
        unheld("the clock", |out, failure| {
            lunarlight_learned_told(held, None, out, failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_margin(None, 1.0, out, failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_retained(None, 1.0, out, failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_crowded_past(None, 1, out, failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_spelled(None, out, failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_many(None, out, failure)
        });
        let mut count = Out::uninit();
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_crowded(None, out, Some(&mut count), failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_redactor(None, out, failure)
        });
        unheld("the learned handle", |out, failure| {
            lunarlight_learned_gate(None, out, failure)
        });
        unheld("the clock", |out, failure| {
            lunarlight_told_now(None, out, failure)
        });
        for (what, kept) in [
            (
                "the learned handle",
                checked(|failure| lunarlight_learned_keep(None, secret.0.lent(), failure)),
            ),
            (
                "the secret",
                checked(|failure| lunarlight_learned_keep(held, None, failure)),
            ),
            (
                "the learned handle",
                checked(|failure| {
                    lunarlight_learned_keep_until(None, secret.0.lent(), 1.0, failure)
                }),
            ),
            (
                "the secret",
                checked(|failure| lunarlight_learned_keep_until(held, None, 1.0, failure)),
            ),
            (
                "the learned handle",
                checked(|failure| {
                    // SAFETY: nothing is lent.
                    unsafe { lunarlight_learned_sent(None, NOTHING, 0, NO_SECRETS, failure) }
                }),
            ),
            (
                "the clock",
                checked(|failure| lunarlight_told_set(None, 1.0, failure)),
            ),
        ] {
            assert_eq!(kept.unwrap_err().message, format!("{what} is null"));
        }

        lunarlight_gate_free(None);
        lunarlight_learned_free(None);
        lunarlight_told_free(None);
    }
}

#[cfg(feature = "doctor")]
#[test]
fn a_report_refuses_a_null_and_frees_one() {
    use lunarlight_c::doctor::{
        lunarlight_report_code_quality, lunarlight_report_exit_code, lunarlight_report_free,
        lunarlight_report_github, lunarlight_report_json, lunarlight_report_markdown,
        lunarlight_report_new, lunarlight_report_sarif, lunarlight_report_status,
        lunarlight_report_text,
    };

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_new(NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| lunarlight_report_status(None, None, failure));
    unplaced(|failure| lunarlight_report_exit_code(None, 1, 2, None, failure));
    unplaced(|failure| lunarlight_report_text(None, None, failure));
    unplaced(|failure| lunarlight_report_json(None, None, failure));
    unplaced(|failure| lunarlight_report_github(None, None, failure));
    unplaced(|failure| lunarlight_report_markdown(None, 80, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_sarif(None, NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_code_quality(None, NOTHING, 0, None, failure) }
    });

    unheld("the report", |out, failure| {
        lunarlight_report_status(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_exit_code(None, 1, 2, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_text(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_json(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_github(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_markdown(None, 80, out, failure)
    });
    unheld("the report", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_sarif(None, NOTHING, 0, NOTHING, 0, out, failure) }
    });
    unheld("the report", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_code_quality(None, NOTHING, 0, out, failure) }
    });

    lunarlight_report_free(None);
}

#[cfg(feature = "egress")]
#[test]
fn a_policy_refuses_a_null_and_frees_one() {
    use lunarlight_c::egress::{
        lunarlight_egress_dialing, lunarlight_egress_free, lunarlight_egress_new,
        lunarlight_egress_opening,
    };

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_egress_new(NOTHING, 0, None, failure) }
    });
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_egress_dialing(None, NOTHING, 0, None, Some(&mut task), failure) }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_egress_dialing(None, NOTHING, 0, Some(&mut out), None, failure) }
    });
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_opening(None, NOTHING, 0, NO_SECRETS, None, Some(&mut task), failure)
        }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_opening(None, NOTHING, 0, NO_SECRETS, Some(&mut out), None, failure)
        }
    });

    let mut task = Out::uninit();
    unheld("the policy", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_egress_dialing(None, NOTHING, 0, out, Some(&mut task), failure) }
    });
    let mut task = Out::uninit();
    unheld("the policy", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_opening(None, NOTHING, 0, NO_SECRETS, out, Some(&mut task), failure)
        }
    });

    lunarlight_egress_free(None);
}

#[cfg(feature = "cassette")]
#[test]
fn a_cassette_refuses_a_null_and_frees_one() {
    use lunarlight_c::cassette::{
        lunarlight_cassette_exchanges, lunarlight_cassette_free, lunarlight_cassette_read,
        lunarlight_cassette_scrubbed, lunarlight_cassette_written, lunarlight_recorder_cassette,
        lunarlight_recorder_free, lunarlight_recorder_new, lunarlight_recorder_send,
        lunarlight_replay_finish, lunarlight_replay_free, lunarlight_replay_new,
        lunarlight_replay_send,
    };

    use super::surface::checked;

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_cassette_read(NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_cassette_exchanges(None, None, failure));
    unplaced(|failure| lunarlight_cassette_written(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_cassette_scrubbed(None, NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_replay_new(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_replay_send(None, NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_recorder_new(NOTHING, 0, NO_SECRETS, None, None, failure) }
    });
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_recorder_send(None, NOTHING, 0, NO_SECRETS, None, Some(&mut task), failure)
        }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_recorder_send(None, NOTHING, 0, NO_SECRETS, Some(&mut out), None, failure)
        }
    });
    unplaced(|failure| lunarlight_recorder_cassette(None, None, failure));

    unheld("the cassette", |out, failure| {
        lunarlight_cassette_exchanges(None, out, failure)
    });
    unheld("the cassette", |out, failure| {
        lunarlight_cassette_written(None, out, failure)
    });
    unheld("the cassette", |out, failure| {
        // SAFETY: the scrub is lent for the call.
        unsafe { lunarlight_cassette_scrubbed(None, b"{}".as_ptr(), 2, NO_SECRETS, out, failure) }
    });
    unheld("the cassette", |out, failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_replay_new(None, b"{}".as_ptr(), 2, out, failure) }
    });
    unheld("the replay", |out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_replay_send(None, b"{}".as_ptr(), 2, NO_SECRETS, out, failure) }
    });
    let unfinished = checked(|failure| lunarlight_replay_finish(None, failure));
    assert_eq!(unfinished.unwrap_err().message, "the replay is null");
    unheld("the clock", |out, failure| {
        // SAFETY: the recording is lent for the call.
        unsafe { lunarlight_recorder_new(b"{}".as_ptr(), 2, NO_SECRETS, None, out, failure) }
    });
    let mut task = Out::uninit();
    unheld("the recorder", |out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_recorder_send(
                None,
                b"{}".as_ptr(),
                2,
                NO_SECRETS,
                out,
                Some(&mut task),
                failure,
            )
        }
    });
    unheld("the recorder", |out, failure| {
        lunarlight_recorder_cassette(None, out, failure)
    });

    lunarlight_cassette_free(None);
    lunarlight_replay_free(None);
    lunarlight_recorder_free(None);
}

#[cfg(feature = "webhook")]
#[test]
fn a_delivery_refuses_a_null_and_frees_one() {
    use lunarlight_c::webhook::{
        lunarlight_verified_free, lunarlight_verified_once, lunarlight_verified_proven,
        lunarlight_verified_release, lunarlight_webhook_refused, lunarlight_webhook_timing,
        lunarlight_webhook_vendors, lunarlight_webhook_verify, lunarlight_webhook_verify_token,
    };

    unplaced(|failure| lunarlight_webhook_vendors(None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_webhook_verify(NOTHING, 0, NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_webhook_verify_token(NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| lunarlight_verified_proven(None, None, failure));
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_verified_once(None, NOTHING, 0, None, Some(&mut task), failure) }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_verified_once(None, NOTHING, 0, Some(&mut out), None, failure) }
    });
    let mut task = Out::uninit();
    unplaced(|failure| lunarlight_verified_release(None, None, Some(&mut task), failure));
    let mut out = Out::uninit();
    unplaced(|failure| lunarlight_verified_release(None, Some(&mut out), None, failure));
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_webhook_refused(b"missing".as_ptr(), 7, b"{}".as_ptr(), 2, None, failure)
        }
    });
    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_webhook_timing(b"soon".as_ptr(), 4, None, failure) }
    });

    unheld("the delivery", |out, failure| {
        lunarlight_verified_proven(None, out, failure)
    });
    let mut task = Out::uninit();
    unheld("the delivery", |out, failure| {
        // SAFETY: the instant is lent for the call.
        unsafe { lunarlight_verified_once(None, b"x".as_ptr(), 1, out, Some(&mut task), failure) }
    });
    let mut task = Out::uninit();
    unheld("the delivery", |out, failure| {
        lunarlight_verified_release(None, out, Some(&mut task), failure)
    });

    lunarlight_verified_free(None);
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn an_id_token_refuses_a_null_and_frees_one() {
    use lunarlight_c::webhook::id_token::{
        lunarlight_id_token_claim, lunarlight_id_token_free, lunarlight_id_token_said,
        lunarlight_id_token_verified, lunarlight_webhook_bot_framework_endorsement,
        lunarlight_webhook_check_bot_framework, lunarlight_webhook_check_id_token,
        lunarlight_webhook_is_token_algorithm, lunarlight_webhook_screen_id_token,
    };

    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_webhook_is_token_algorithm(b"RS256".as_ptr(), 5, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_webhook_check_id_token(NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_webhook_screen_id_token(NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_webhook_check_bot_framework(NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_webhook_bot_framework_endorsement(NOTHING, 0, NOTHING, 0, None, failure)
        }
    });
    unplaced(|failure| lunarlight_id_token_said(None, None, failure));
    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_id_token_claim(None, b"sub".as_ptr(), 3, None, failure) }
    });
    unplaced(|failure| lunarlight_id_token_verified(None, None, failure));

    unheld("the token", |out, failure| {
        lunarlight_id_token_said(None, out, failure)
    });
    unheld("the token", |out, failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_id_token_claim(None, b"sub".as_ptr(), 3, out, failure) }
    });
    unheld("the token", |out, failure| {
        lunarlight_id_token_verified(None, out, failure)
    });

    lunarlight_id_token_free(None);
}

#[cfg(feature = "webhook-sign")]
#[test]
fn signing_refuses_an_answer_with_nowhere_to_go() {
    use lunarlight_c::webhook::sign::{
        lunarlight_webhook_refused_to_sign, lunarlight_webhook_sign,
    };

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_webhook_sign(NOTHING, 0, NOTHING, 0, NO_SECRETS, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the kind is lent for the call.
        unsafe { lunarlight_webhook_refused_to_sign(b"unsupported".as_ptr(), 11, None, failure) }
    });
}
