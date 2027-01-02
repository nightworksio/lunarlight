//! `openid`: what the vectors do not ask of an ID token, what it says, its
//! claims, its id and until when, its screen, the algorithms and the
//! refusals a host makes, answered as the bridge answers it.

use lunarlight_bridge::openid as bridge;
use lunarlight_bridge::secret::Secret as Held;
#[cfg(feature = "webhook-id-token")]
use lunarlight_c::openid::lunarlight_id_token_verified;
use lunarlight_c::openid::{
    lunarlight_id_token_claim, lunarlight_id_token_said, lunarlight_id_token_until,
    lunarlight_openid_is_algorithm, lunarlight_openid_refused, lunarlight_openid_timing,
};
use serde_json::{Value, json};

use super::surface::openid::{check, screen};
use super::surface::secret::Secret;
use super::surface::{self, called};
use super::{NOWHERE, answered, declined, nowhere, said};

/// The request of the vector of a token signed with Ed25519, its token
/// lent at place 0, and the token's text.
fn presented() -> (Value, Vec<u8>) {
    let text = include_str!("../../../../vectors/openid/check/accepted-with-ed25519.json");
    let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let mut request = vector["input"].clone();
    let token = request["token"].as_str().unwrap().as_bytes().to_vec();
    request["token"] = json!(0);
    // 2027-01-15T08:00:00Z, which the vector writes as text.
    request["now"] = json!({ "milliseconds": 1_800_000_000_000_i64 });
    (request, token)
}

#[test]
fn the_algorithms_and_the_times_are_the_bridge_s() {
    for name in ["EdDSA", "none"] {
        let is = called(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_openid_is_algorithm(name.as_ptr(), name.len(), out, failure) }
        });
        assert_eq!(is, Ok(bridge::is_algorithm(name)));
    }
    for name in ["not_yet", "expired", "soon"] {
        let timing = answered(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_openid_timing(name.as_ptr(), name.len(), out, failure) }
        });
        assert_eq!(timing, bridge::timing(name));
    }
}

#[test]
fn an_id_token_is_asked_what_it_says_as_the_bridge_s_is() {
    let (request, presented) = presented();
    let request = request.to_string();
    let (lent, held) = (Secret::new(&presented, None), Held::new(&presented, None));
    let token = check(&request, &[&lent]).unwrap();
    let bridged = bridge::check(&request, &[&held]).unwrap();
    let unhanded = check(&request, &[]).map(drop).unwrap_err();
    let bridged_unhanded = bridge::check(&request, &[]).map(drop).unwrap_err();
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
    assert_eq!(token.id(), bridged.id());
    let until = called(|out, failure| lunarlight_id_token_until(token.0.lent(), out, failure));
    assert_eq!(until, Ok(bridged.until().milliseconds()));
    let none = called(|out, failure| lunarlight_id_token_until(None, out, failure));
    assert_eq!(said(&declined(none)), ("request", "the token is null"));
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn an_id_token_taken_once_is_the_bridge_s_delivery() {
    let (request, presented) = presented();
    let request = request.to_string();
    let (lent, held) = (Secret::new(&presented, None), Held::new(&presented, None));
    let token = check(&request, &[&lent]).unwrap();
    let bridged = bridge::check(&request, &[&held]).unwrap();
    assert_eq!(token.verified().proven(), bridged.verified().proven());
    let none = called(|out, failure| lunarlight_id_token_verified(None, out, failure));
    assert_eq!(said(&declined(none)), ("request", "the token is null"));
}

#[test]
fn a_token_is_screened_as_the_bridge_screens_it() {
    let (mut request, presented) = presented();
    request.as_object_mut().unwrap().remove("jwks");
    let request = request.to_string();
    let (lent, held) = (Secret::new(&presented, None), Held::new(&presented, None));
    assert_eq!(
        screen(&request, &[&lent]),
        bridge::screen(&request, &[&held])
    );
    assert_eq!(screen(&request, &[]), bridge::screen(&request, &[]));
}

#[test]
fn a_refusal_a_host_makes_is_the_engine_s() {
    for (kind, about) in [
        ("wrong_claim", r#"{ "what": "hd" }"#),
        ("outside_tolerance", r#"{ "timing": "not_yet" }"#),
        ("replayed", "{}"),
    ] {
        let made = called(|out, failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_openid_refused(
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
            lunarlight_openid_refused(b"critical".as_ptr(), 8, b"{}".as_ptr(), 2, None, failure)
        }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
}
