//! A message's and the plural rules' calls lent a null.

use lunarlight_c::messageformat::pseudo::{
    lunarlight_messageformat_pseudo, lunarlight_messageformat_pseudo_keeping,
    lunarlight_messageformat_pseudo_laravel, lunarlight_messageformat_pseudo_laravel_keeping,
    lunarlight_messageformat_pseudo_write_keeping,
};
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
use super::super::unheld;
use super::{NOTHING, unplaced};

#[test]
fn the_text_calls_refuse_an_answer_with_nowhere_to_go() {
    unplaced(|failure| {
        // SAFETY: the number is lent for the call.
        unsafe { lunarlight_messageformat_number(b"1".as_ptr(), 1, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the kind is lent for the call.
        unsafe { lunarlight_messageformat_is_function_error(b"x".as_ptr(), 1, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: all three are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo(
                b"hi".as_ptr(),
                2,
                b"mf2".as_ptr(),
                3,
                b"{}".as_ptr(),
                2,
                None,
                failure,
            )
        }
    });
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_laravel(
                b"hi".as_ptr(),
                2,
                b"{}".as_ptr(),
                2,
                None,
                failure,
            )
        }
    });
    unplaced(|failure| {
        // SAFETY: all three are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_keeping(
                b"hi".as_ptr(),
                2,
                b"[]".as_ptr(),
                2,
                b"{}".as_ptr(),
                2,
                None,
                failure,
            )
        }
    });
    unplaced(|failure| {
        // SAFETY: all four are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_write_keeping(
                b"hi".as_ptr(),
                2,
                b"mf2".as_ptr(),
                3,
                b"[]".as_ptr(),
                2,
                b"{}".as_ptr(),
                2,
                None,
                failure,
            )
        }
    });
    unplaced(|failure| {
        // SAFETY: all three are lent for the call.
        unsafe {
            lunarlight_messageformat_pseudo_laravel_keeping(
                b"hi".as_ptr(),
                2,
                b"[]".as_ptr(),
                2,
                b"{}".as_ptr(),
                2,
                None,
                failure,
            )
        }
    });
}

#[test]
fn every_call_refuses_an_answer_with_nowhere_to_go() {
    let message = Message::parse("hi", "mf2").unwrap();
    let lent = message.0.lent();

    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_message_parse(b"hi".as_ptr(), 2, b"mf2".as_ptr(), 3, None, failure) }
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
        unsafe { lunarlight_message_format(lent, b"{}".as_ptr(), 2, Some(&mut out), None, failure) }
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
        unsafe { lunarlight_message_format(None, b"{}".as_ptr(), 2, out, Some(&mut task), failure) }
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
