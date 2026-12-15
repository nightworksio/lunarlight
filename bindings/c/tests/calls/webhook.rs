//! `webhook`: what the vectors do not ask of a delivery, its once-only
//! task and its release, an ID token, the Bot Framework's endorsements and
//! signing, answered as the bridge answers it.

use std::ptr;

use lunarlight_bridge::secret::Secret as Held;
use lunarlight_bridge::webhook as bridge;
use lunarlight_c::secret::LunarlightSecrets;
#[cfg(feature = "webhook-id-token")]
use lunarlight_c::webhook::id_token::{
    lunarlight_id_token_claim, lunarlight_id_token_said, lunarlight_id_token_verified,
    lunarlight_webhook_bot_framework_cloud, lunarlight_webhook_bot_framework_endorsement,
    lunarlight_webhook_check_bot_framework, lunarlight_webhook_is_token_algorithm,
};
#[cfg(feature = "webhook-sign")]
use lunarlight_c::webhook::sign::lunarlight_webhook_refused_to_sign;
use lunarlight_c::webhook::{
    lunarlight_verified_free, lunarlight_verified_once, lunarlight_verified_proven,
    lunarlight_verified_release, lunarlight_webhook_check_jwks, lunarlight_webhook_refused,
    lunarlight_webhook_timing, lunarlight_webhook_verify,
};
use serde_json::json;

use super::surface::secret::Secret;
use super::surface::webhook::{vendors, verify, verify_token};
use super::surface::{self, Out, Step, called, checked};
use super::{NOT_UTF8, NOWHERE, answered, declined, nowhere, said};

/// No secrets at all.
const NONE: LunarlightSecrets = LunarlightSecrets {
    ptr: ptr::null(),
    len: 0,
};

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
    let bearer = json!({
        "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
        "jwks": { "keys": [] },
        "audience": "a",
        "email": "e",
        "now": "2026-01-01T00:00:00Z",
    })
    .to_string();
    let (token, held) = (Secret::new(b"a.b.c", None), Held::new(b"a.b.c", None));
    for request in [pushed.as_str(), bearer.as_str(), "{}"] {
        assert_eq!(
            declined(verify_token(request, &[&token])),
            declined(bridge::verify_token(request, &[&held]))
        );
    }
    let unhanded = declined(verify_token(&bearer, &[]));
    assert_eq!(unhanded, declined(bridge::verify_token(&bearer, &[])));
    assert_eq!(unhanded.kind, "request");
    let request = json!({ "vendor": "github", "keys": [{ "secret": 0 }] }).to_string();
    let (key, held) = (Secret::new(b"key", None), Held::new(b"key", None));
    assert_eq!(
        declined(verify(&request, b"", &[&key])),
        declined(bridge::verify(&request, b"", &[&held]))
    );
    let unhanded = declined(verify(&request, b"", &[]));
    assert_eq!(unhanded, declined(bridge::verify(&request, b"", &[])));
    assert_eq!(unhanded.kind, "request");
    let lost = called(|out, failure| {
        // SAFETY: the request is lent for the call; the body and the
        // secrets are none.
        unsafe {
            lunarlight_webhook_verify(NOT_UTF8.as_ptr(), 2, ptr::null(), 0, NONE, out, failure)
        }
    });
    assert_eq!(said(&declined(lost)), ("request", "the text is not UTF-8"));
}

#[test]
fn a_delivery_accepted_once_answers_what_it_proves_and_stays_the_host_s() {
    let text = include_str!("../../../../vectors/webhook/standard-webhooks/seen-before.json");
    let vector: serde_json::Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let input = &vector["input"];
    let key = input["keys"][0]["secret"].as_str().unwrap();
    let request = json!({
        "vendor": input["vendor"],
        "headers": input["headers"],
        "keys": [{ "secret": 0 }],
        "now": input["now"],
    });
    let body = input["body"].as_str().unwrap();
    let key = Secret::new(key.as_bytes(), None);
    let verified = verify(&request.to_string(), body.as_bytes(), &[&key]).unwrap();
    let Step::Asks(task) = verified.once("2027-01-15T08:05:00Z") else {
        panic!("a delivery is accepted once by the host's store");
    };
    let Step::Done(accepted) = task.answer(r#"{ "ok": true }"#) else {
        panic!("the store is asked once");
    };
    let accepted = accepted.unwrap();
    assert_eq!(accepted.proven(), verified.proven());
    drop(verified);
    let proven: serde_json::Value = serde_json::from_str(&accepted.proven()).unwrap();
    assert_eq!(proven["proof"], "signed");
    assert_eq!(proven["scheme"], "standard_webhooks");
}

/// The delivery of the vector at `text`, verified through the C ABI and
/// through the bridge.
fn delivered(text: &str) -> (super::surface::webhook::Verified, bridge::Verified) {
    let vector: serde_json::Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let input = &vector["input"];
    let key = input["keys"][0]["secret"].as_str().unwrap();
    let request = json!({
        "vendor": input["vendor"],
        "headers": input["headers"],
        "keys": [{ "secret": 0 }],
        "now": input["now"],
    })
    .to_string();
    let body = input["body"].as_str().unwrap().as_bytes();
    let (lent, held) = (
        Secret::new(key.as_bytes(), None),
        Held::new(key.as_bytes(), None),
    );
    (
        verify(&request, body, &[&lent]).unwrap(),
        bridge::verify(&request, body, &[&held]).unwrap(),
    )
}

#[test]
fn a_delivery_is_released_as_the_bridge_releases_it() {
    let text = include_str!("../../../../vectors/webhook/standard-webhooks/seen-before.json");
    let (verified, bridged) = delivered(text);
    for answer in [
        r#"{ "ok": null }"#,
        r#"{ "error": "unkept" }"#,
        r#"{ "ok": 1 }"#,
    ] {
        let (Step::Asks(task), lunarlight_bridge::Step::Asks(bridged_task)) =
            (verified.release(), bridged.release())
        else {
            panic!("a delivery with an id is released by the host's store");
        };
        assert_eq!(task.question(), bridged_task.question());
        let question: serde_json::Value = serde_json::from_str(task.question()).unwrap();
        assert_eq!(
            (&question["port"], &question["call"]),
            (&json!("seen"), &json!("release"))
        );
        let (Step::Done(released), lunarlight_bridge::Step::Done(bridged_released)) =
            (task.answer(answer), bridged_task.answer(answer))
        else {
            panic!("the store is asked once");
        };
        assert_eq!(released, bridged_released, "{answer}");
    }
    let text = include_str!("../../../../vectors/webhook/gitlab-token/accepted.json");
    let (unnamed, _) = delivered(text);
    let Step::Done(released) = unnamed.release() else {
        panic!("a delivery that names no id asks nothing");
    };
    assert_eq!(released, Ok(()));
    let mut task = Out::uninit();
    let none =
        called(|out, failure| lunarlight_verified_release(None, out, Some(&mut task), failure));
    assert_eq!(said(&declined(none)), ("request", "the delivery is null"));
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
fn a_delivery_that_is_not_there_is_refused() {
    let proven = called(|out, failure| lunarlight_verified_proven(None, out, failure));
    assert_eq!(said(&declined(proven)), ("request", "the delivery is null"));
    let mut task = Out::uninit();
    let once = called(|out, failure| {
        // SAFETY: the instant is lent for the call.
        unsafe { lunarlight_verified_once(None, b"x".as_ptr(), 1, out, Some(&mut task), failure) }
    });
    assert_eq!(said(&declined(once)), ("request", "the delivery is null"));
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
    let presented = request["token"].as_str().unwrap().as_bytes().to_vec();
    request["token"] = json!(0);
    let request = request.to_string();
    let (lent, held) = (Secret::new(&presented, None), Held::new(&presented, None));
    let token = check_id_token(&request, &[&lent]).unwrap();
    let bridged = bridge::check_id_token(&request, &[&held]).unwrap();
    let unhanded = check_id_token(&request, &[]).map(drop).unwrap_err();
    let bridged_unhanded = bridge::check_id_token(&request, &[]).map(drop).unwrap_err();
    assert_eq!(unhanded, bridged_unhanded);
    assert_eq!(unhanded.kind, "request");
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
    let token = check_bot_framework(&request, &[]).unwrap();
    let bridged = bridge::check_bot_framework(&request, &[]).unwrap();
    let mut lent_framed = framed.clone();
    let mut bearer = String::new();
    for header in lent_framed["headers"].as_array_mut().into_iter().flatten() {
        if header[0]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case("authorization"))
        {
            bearer = header[1].as_str().unwrap().to_owned();
            header[1] = json!([{ "secret": 0 }]);
        }
    }
    let lent = Secret::new(bearer.as_bytes(), None);
    let handed = check_bot_framework(&lent_framed.to_string(), &[&lent]).unwrap();
    assert_eq!(token.verified().proven(), handed.verified().proven());
    let said_now = called(|out, failure| lunarlight_id_token_said(token.0.lent(), out, failure));
    assert_eq!(surface::text(said_now.unwrap()), bridged.said());
    let name = "serviceurl";
    let claim = called(|out, failure| {
        // SAFETY: the name is lent for the call.
        unsafe {
            lunarlight_id_token_claim(token.0.lent(), name.as_ptr(), name.len(), out, failure)
        }
    });
    assert_eq!(surface::text_or_none(claim.unwrap()), bridged.claim(name));
    assert_eq!(token.verified().proven(), bridged.verified().proven());
    framed["channel"] = json!("webchat");
    let refused = check_bot_framework(&framed.to_string(), &[])
        .map(|_| ())
        .unwrap_err();
    assert_eq!(refused.kind, "unknown_key");
    let lost = nowhere(|failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_webhook_check_bot_framework(
                request.as_ptr(),
                request.len(),
                NONE,
                None,
                failure,
            )
        }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn the_bot_framework_s_endorsements_are_the_bridge_s() {
    use super::surface::webhook::bot_framework_endorsement;

    let text = include_str!(
        "../../../../vectors/webhook/bot-framework/endorsement-names-the-keys-passed-over-once.json"
    );
    let vector: serde_json::Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let jwks = vector["input"]["endorsement"]["jwks"].to_string();
    for (jwks, channel) in [
        (jwks.as_bytes(), "msteams"),
        (jwks.as_bytes(), "webchat"),
        (jwks.as_bytes(), "nowhere"),
        (&b"[]"[..], "msteams"),
        (NOT_UTF8, "msteams"),
    ] {
        assert_eq!(
            bot_framework_endorsement(jwks, channel),
            bridge::bot_framework_endorsement(jwks, channel),
            "{channel}"
        );
    }
    let lost = called(|out, failure| {
        // SAFETY: the key set is lent for the call; the channel is not
        // UTF-8.
        unsafe {
            lunarlight_webhook_bot_framework_endorsement(
                b"{}".as_ptr(),
                2,
                NOT_UTF8.as_ptr(),
                NOT_UTF8.len(),
                out,
                failure,
            )
        }
    });
    assert_eq!(said(&declined(lost)), ("request", "the text is not UTF-8"));
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn the_bot_framework_s_clouds_are_the_bridge_s() {
    let cloud = |name: &[u8]| {
        checked(|failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_webhook_bot_framework_cloud(name.as_ptr(), name.len(), failure) }
        })
    };
    for name in ["public", "us_government", "china", "", "Public"] {
        assert_eq!(
            cloud(name.as_bytes()),
            bridge::bot_framework_cloud(name),
            "{name}"
        );
    }
    assert_eq!(
        said(&cloud(NOT_UTF8).unwrap_err()),
        ("request", "the text is not UTF-8")
    );
}
