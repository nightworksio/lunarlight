//! A delivery's, an ID token's and signing's calls lent a null.

use super::super::surface::Out;
use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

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
