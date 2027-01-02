//! An ID token's calls lent a null.

use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

#[test]
fn an_id_token_refuses_a_null_and_frees_one() {
    use lunarlight_c::openid::{
        lunarlight_id_token_claim, lunarlight_id_token_free, lunarlight_id_token_id,
        lunarlight_id_token_said, lunarlight_id_token_until, lunarlight_openid_check,
        lunarlight_openid_is_algorithm, lunarlight_openid_refused, lunarlight_openid_screen,
        lunarlight_openid_timing,
    };

    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_openid_is_algorithm(b"RS256".as_ptr(), 5, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_openid_check(NOTHING, 0, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_openid_screen(NOTHING, 0, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_openid_refused(NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_openid_timing(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_id_token_said(None, None, failure));
    unplaced(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_id_token_claim(None, b"sub".as_ptr(), 3, None, failure) }
    });
    unplaced(|failure| lunarlight_id_token_id(None, None, failure));
    unplaced(|failure| lunarlight_id_token_until(None, None, failure));

    unheld("the token", |out, failure| {
        lunarlight_id_token_said(None, out, failure)
    });
    unheld("the token", |out, failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_id_token_claim(None, b"sub".as_ptr(), 3, out, failure) }
    });
    unheld("the token", |out, failure| {
        lunarlight_id_token_id(None, out, failure)
    });
    unheld("the token", |out, failure| {
        lunarlight_id_token_until(None, out, failure)
    });

    lunarlight_id_token_free(None);
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn an_id_token_taken_once_refuses_a_null() {
    use lunarlight_c::openid::lunarlight_id_token_verified;

    unplaced(|failure| lunarlight_id_token_verified(None, None, failure));
    unheld("the token", |out, failure| {
        lunarlight_id_token_verified(None, out, failure)
    });
}
