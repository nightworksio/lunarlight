//! `webhook`: what the vectors do not ask of a delivery, its once-only
//! task, an ID token and signing, answered as the bridge answers it.

use lunarlight_bridge::webhook as bridge;
#[cfg(feature = "webhook-id-token")]
use lunarlight_c::webhook::id_token::{
    lunarlight_id_token_claim, lunarlight_id_token_said, lunarlight_id_token_verified,
    lunarlight_webhook_check_bot_framework, lunarlight_webhook_is_token_algorithm,
};
#[cfg(feature = "webhook-sign")]
use lunarlight_c::webhook::sign::lunarlight_webhook_refused_to_sign;
use lunarlight_c::webhook::{
    lunarlight_once_task_answer, lunarlight_once_task_free, lunarlight_once_task_question,
    lunarlight_verified_free, lunarlight_verified_once, lunarlight_verified_proven,
    lunarlight_webhook_check_jwks, lunarlight_webhook_refused, lunarlight_webhook_timing,
    lunarlight_webhook_verify,
};
use serde_json::json;

use super::surface::webhook::{vendors, verify, verify_token};
use super::surface::{self, Out, called, checked};
use super::{NOT_UTF8, NOWHERE, answered, declined, nowhere, said};

#[test]
fn the_vendors_and_the_times_are_the_bridge_s() {
    assert_eq!(vendors(), bridge::vendors());
    for name in ["not_yet", "expired", "soon"] {
        let timing = answered(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_webhook_timing(name.as_ptr(), name.len(), out, failure) }
        });
        assert_eq!(timing, bridge::timing(name));
    }
}

#[test]
fn the_issuer_s_keys_are_checked_alone() {
    for jwks in [&br#"{ "keys": [] }"#[..], b"[]", NOT_UTF8] {
        let checked = checked(|failure| {
            // SAFETY: the keys are lent for the call.
            unsafe { lunarlight_webhook_check_jwks(jwks.as_ptr(), jwks.len(), failure) }
        });
        assert_eq!(checked, bridge::check_jwks(jwks));
    }
}

#[test]
fn a_token_and_a_delivery_are_refused_as_the_bridge_refuses_them() {
    let pushed = json!({
        "headers": [["authorization", "Bearer a.b.c"]],
        "jwks": { "keys": [] },
        "audience": "a",
        "email": "e",
        "now": "2026-01-01T00:00:00Z",
    })
    .to_string();
    for request in [pushed.as_str(), "{}"] {
        assert_eq!(
            declined(verify_token(request)),
            declined(bridge::verify_token(request))
        );
    }
    let request = json!({ "vendor": "github", "keys": [{ "secret": "key" }] }).to_string();
    assert_eq!(
        declined(verify(&request, b"")),
        declined(bridge::verify(&request, b""))
    );
    let lost = called(|out, failure| {
        // SAFETY: the request is lent for the call; the body is none.
        unsafe {
            lunarlight_webhook_verify(NOT_UTF8.as_ptr(), 2, std::ptr::null(), 0, out, failure)
        }
    });
    assert_eq!(said(&declined(lost)), ("request", "the text is not UTF-8"));
}

#[test]
fn a_refusal_a_host_makes_is_the_engine_s() {
    for (kind, about) in [
        ("missing", "{}"),
        ("outside_tolerance", "{}"),
        ("unkept", r#"{ "what": "redis://:hunter2@cache" }"#),
        ("acme", "{}"),
    ] {
        let made = called(|out, failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_webhook_refused(
                    kind.as_ptr(),
                    kind.len(),
                    about.as_ptr(),
                    about.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            made.map(surface::failed),
            bridge::refused(kind, about),
            "{kind}"
        );
    }
    let lost = nowhere(|failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_webhook_refused(b"missing".as_ptr(), 7, b"{}".as_ptr(), 2, None, failure)
        }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
}

#[cfg(feature = "webhook-sign")]
#[test]
fn a_refusal_to_sign_a_host_makes_is_the_engine_s() {
    for kind in ["presented", "wrong_key", "acme"] {
        let made = called(|out, failure| {
            // SAFETY: the kind is lent for the call.
            unsafe { lunarlight_webhook_refused_to_sign(kind.as_ptr(), kind.len(), out, failure) }
        });
        assert_eq!(
            made.map(surface::failed),
            bridge::refused_to_sign(kind),
            "{kind}"
        );
    }
}

#[test]
fn a_delivery_or_a_task_that_is_not_there_is_refused() {
    let proven = called(|out, failure| lunarlight_verified_proven(None, out, failure));
    assert_eq!(said(&declined(proven)), ("request", "the delivery is null"));
    let mut task = Out::uninit();
    let once = called(|out, failure| {
        // SAFETY: the instant is lent for the call.
        unsafe { lunarlight_verified_once(None, b"x".as_ptr(), 1, out, Some(&mut task), failure) }
    });
    assert_eq!(said(&declined(once)), ("request", "the delivery is null"));
    let question = called(|out, failure| lunarlight_once_task_question(None, out, failure));
    assert_eq!(said(&declined(question)), ("request", "the task is null"));
    let mut next = Out::uninit();
    let answer = called(|out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe {
            lunarlight_once_task_answer(None, b"{}".as_ptr(), 2, out, Some(&mut next), failure)
        }
    });
    assert_eq!(said(&declined(answer)), ("request", "the task is null"));
    lunarlight_once_task_free(None);
    lunarlight_verified_free(None);
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn an_id_token_is_asked_what_it_says_as_the_bridge_s_is() {
    use super::surface::webhook::check_id_token;

    for name in ["EdDSA", "none"] {
        let is = called(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe {
                lunarlight_webhook_is_token_algorithm(name.as_ptr(), name.len(), out, failure)
            }
        });
        assert_eq!(is, Ok(bridge::is_token_algorithm(name)));
    }
    let text = include_str!("../../../../vectors/webhook/id-token/accepted-with-ed25519.json");
    let vector: serde_json::Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let mut request = vector["input"]["id_token"].clone();
    request["now"] = json!("2027-01-15T08:00:00Z");
    let request = request.to_string();
    let token = check_id_token(&request).unwrap();
    let bridged = bridge::check_id_token(&request).unwrap();
    let said_now = called(|out, failure| lunarlight_id_token_said(token.0.lent(), out, failure));
    assert_eq!(surface::text(said_now.unwrap()), bridged.said());
    for name in ["repository", "nothing"] {
        let claim = called(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe {
                lunarlight_id_token_claim(token.0.lent(), name.as_ptr(), name.len(), out, failure)
            }
        });
        assert_eq!(surface::text_or_none(claim.unwrap()), bridged.claim(name));
    }
    assert_eq!(token.verified().proven(), bridged.verified().proven());
    let none = called(|out, failure| lunarlight_id_token_verified(None, out, failure));
    assert_eq!(said(&declined(none)), ("request", "the token is null"));
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn the_bot_framework_s_token_is_checked_as_the_bridge_checks_it() {
    use super::surface::webhook::check_bot_framework;

    let text = include_str!("../../../../vectors/webhook/bot-framework/accepted.json");
    let vector: serde_json::Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let input = &vector["input"];
    let mut framed = input["bot_framework"].clone();
    framed["headers"] = input["headers"].clone();
    framed["now"] = input["now"].clone();
    let request = framed.to_string();
    let token = check_bot_framework(&request).unwrap();
    let bridged = bridge::check_bot_framework(&request).unwrap();
    let said_now = called(|out, failure| lunarlight_id_token_said(token.0.lent(), out, failure));
    assert_eq!(surface::text(said_now.unwrap()), bridged.said());
    let name = "serviceUrl";
    let claim = called(|out, failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_id_token_claim(token.0.lent(), name.as_ptr(), name.len(), out, failure) }
    });
    assert_eq!(surface::text_or_none(claim.unwrap()), bridged.claim(name));
    assert_eq!(token.verified().proven(), bridged.verified().proven());
    framed["channel"] = json!("webchat");
    let refused = check_bot_framework(&framed.to_string()).map(|_| ()).unwrap_err();
    assert_eq!(refused.kind, "unknown_key");
    let lost = nowhere(|failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_webhook_check_bot_framework(
                request.as_ptr(),
                request.len(),
                None,
                failure,
            )
        }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
}
