//! A locale's calls lent a null.

use lunarlight_c::locale::{
    lunarlight_accept_language_free, lunarlight_accept_language_lookup,
    lunarlight_accept_language_ranges, lunarlight_accept_language_read,
    lunarlight_accept_language_refused, lunarlight_locale_fallbacks, lunarlight_locale_filter,
    lunarlight_locale_is_iso_639_1, lunarlight_locale_lookup, lunarlight_locale_read_any_spelled,
    lunarlight_locale_read_spelled, lunarlight_locale_refused, lunarlight_locale_shortened,
    lunarlight_locale_write_spelled, lunarlight_range_free, lunarlight_range_matches,
    lunarlight_range_of, lunarlight_range_parse, lunarlight_range_text,
    lunarlight_tag_address_marks, lunarlight_tag_addressing, lunarlight_tag_canonical,
    lunarlight_tag_direction, lunarlight_tag_english_name, lunarlight_tag_free,
    lunarlight_tag_maximize, lunarlight_tag_minimize, lunarlight_tag_named,
    lunarlight_tag_own_name, lunarlight_tag_parse, lunarlight_tag_parts, lunarlight_tag_text,
    lunarlight_tag_validate,
};

use super::super::surface::locale::{Range, Tag};
use super::super::surface::{Out, checked};
use super::super::unheld;
use super::{NOTHING, unplaced};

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
    unplaced(|failure| lunarlight_tag_addressing(tagged, None, failure));
    unplaced(|failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_tag_address_marks(tagged, b"du".as_ptr(), 2, None, failure) }
    });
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
            lunarlight_locale_read_spelled(b"bcp47".as_ptr(), 5, b"nl".as_ptr(), 2, None, failure)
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
            lunarlight_locale_read_any_spelled(b"nl".as_ptr(), 2, Some(&mut read), None, failure)
        }
    });
    unplaced(|failure| {
        // SAFETY: the spelling is lent for the call.
        unsafe { lunarlight_locale_write_spelled(b"bcp47".as_ptr(), 5, tagged, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_locale_refused(b"tag".as_ptr(), 3, b"{}".as_ptr(), 2, None, failure) }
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
    unheld("the tag", |out, failure| {
        lunarlight_tag_addressing(None, out, failure)
    });
    unheld("the tag", |out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_tag_address_marks(None, b"du".as_ptr(), 2, out, failure) }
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
