use super::*;
use crate::testing::{checked, instant, screened};

const NOW: &str = "2027-01-15T08:00:00Z";

/// The request of the vector `text` of `check/`, its seams removed and its
/// `now` the instant a host hands over.
fn presented(text: &str) -> Value {
    let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let mut request = vector["input"].clone();
    request["now"] = instant(request["now"].as_str().unwrap());
    request
}

/// A token of the vectors, signed with Ed25519 by a key made for them
/// alone, and its issuer's keys.
fn vector() -> Value {
    presented(include_str!(
        "../../../../vectors/openid/check/accepted-with-ed25519.json"
    ))
}

fn request(changes: &Value) -> Value {
    let mut request = vector();
    request["now"] = instant(NOW);
    for (name, value) in changes.as_object().unwrap() {
        request[name] = value.clone();
    }
    request
}

fn kind(changes: &Value) -> &'static str {
    checked(&request(changes)).unwrap_err().kind
}

#[test]
fn a_token_is_checked_and_what_it_says_is_written() {
    let token = checked(&request(&json!({}))).unwrap();
    let said: Value = serde_json::from_str(&token.said()).unwrap();
    assert_eq!(
        said,
        json!({
            "issuer": "https://token.actions.example",
            "subject": "repo:org/plugin:ref:refs/heads/main",
        })
    );
    assert_eq!(token.claim("repository").as_deref(), Some("org/plugin"));
    assert_eq!(token.claim("repository_id").as_deref(), Some("42"));
    assert_eq!(token.claim("absent"), None);
    assert_eq!(
        token.id(),
        "openid:77ab68480ce6190f65d4e5714515cd6e57822e537f22cf1daaa2927af0380458"
    );
    // Its expiry, 08:05, with the minute of leeway.
    assert_eq!(
        token.until().timestamp(),
        "2027-01-15T08:06:00Z".parse().unwrap()
    );
    let strict = checked(&request(&json!({ "leeway": 0 }))).unwrap();
    assert_eq!(
        strict.until().timestamp(),
        "2027-01-15T08:05:00Z".parse().unwrap()
    );
}

#[cfg(feature = "webhook-id-token")]
#[test]
fn a_token_taken_once_is_a_delivery_presented_under_openid() {
    let token = checked(&request(&json!({}))).unwrap();
    let proven: Value = serde_json::from_str(&token.verified().proven()).unwrap();
    assert_eq!(
        proven,
        json!({
            "scheme": "openid",
            "proof": "presented",
            "id": token.id(),
            "until": { "milliseconds": token.until().milliseconds() },
            "key": null,
            "digest": null,
        })
    );
}

#[test]
fn every_rule_is_handed_on() {
    let fine = json!({
        "issuers": ["https://other.example", "https://token.actions.example"],
        "audiences": ["https://other.example", "https://hooks.example"],
        "algorithms": ["EdDSA"],
        "leeway": 0,
        "lifetime": 310,
        "fewest_rsa_bits": 4096,
        "claims": { "repository": "org/*" },
    });
    assert!(checked(&request(&fine)).is_ok());
    for (changes, refused) in [
        (
            json!({ "issuers": ["https://other.example"] }),
            "wrong_issuer",
        ),
        (
            json!({ "audiences": ["https://other.example"] }),
            "wrong_audience",
        ),
        (json!({ "party": "client" }), "wrong_audience"),
        (json!({ "nonce": "n" }), "wrong_nonce"),
        (
            json!({ "access_token": "a", "require_hashes": true }),
            "wrong_claim",
        ),
        (
            json!({ "code": "c", "require_hashes": true }),
            "wrong_claim",
        ),
        (json!({ "algorithms": ["RS256"] }), "algorithm"),
        (json!({ "lifetime": 309 }), "outside_tolerance"),
        (json!({ "max_age": 600 }), "stale_sign_in"),
        (
            json!({ "claims": { "repository": "other/*" } }),
            "wrong_claim",
        ),
        (
            json!({ "now": instant("2027-01-15T08:06:00Z") }),
            "outside_tolerance",
        ),
        (
            json!({ "now": instant("2027-01-15T08:05:00Z"), "leeway": 0 }),
            "outside_tolerance",
        ),
        (json!({ "jwks": [] }), "unusable_key"),
        (json!({ "jwks": null }), "unusable_key"),
        (json!({ "token": "a.b" }), "malformed"),
    ] {
        assert_eq!(kind(&changes), refused, "{changes}");
    }
    let early = json!({ "now": instant("2027-01-15T08:05:59Z") });
    assert!(checked(&request(&early)).is_ok());
    // Without the rule, a token need carry neither hash.
    let issued = json!({ "access_token": "a", "code": "c", "require_hashes": false });
    assert!(checked(&request(&issued)).is_ok());
}

#[test]
fn a_refusal_names_what_it_is_about_and_which_time() {
    let malformed = checked(&request(&json!({ "token": "a.b" }))).unwrap_err();
    assert_eq!(malformed.detail["what"], "id_token");
    assert_eq!(malformed.message, "the id_token is not in its form");
    let claimed = checked(&request(&json!({ "claims": { "repository": "x" } }))).unwrap_err();
    assert_eq!(claimed.detail["what"], "repository");
    let late = checked(&request(&json!({ "now": instant("2027-01-15T08:06:00Z") }))).unwrap_err();
    assert_eq!(late.detail["timing"], "expired");
    assert_eq!(
        late.message,
        "the token's time is not accepted: it has expired"
    );
    let forged = checked(&request(&json!({ "token": forged() }))).unwrap_err();
    assert!(forged.detail.is_empty(), "{forged}");
    assert_eq!(forged.message, "no key verifies the token");
}

#[test]
fn a_request_that_cannot_be_read_names_what_it_lacks() {
    for changes in [
        json!({ "issuers": [] }),
        json!({ "audiences": [] }),
        json!({ "algorithms": ["none"] }),
        json!({ "leeway": -1 }),
        json!({ "more": 1 }),
        json!({ "profile": "saml" }),
        json!({ "fewest_rsa_bits": -1 }),
        json!({ "require_hashes": "yes" }),
        json!({ "now": NOW }),
        json!({ "now": 1_800_000_000 }),
    ] {
        assert_eq!(kind(&changes), "request", "{changes}");
    }
    let failure = checked(&request(&json!({ "algorithms": ["HS256"] }))).unwrap_err();
    assert!(failure.message.contains("HS256"), "{failure}");
    // A credential is a handle the call is handed, and never text.
    let written = request(&json!({})).to_string();
    assert_eq!(check(&written, &[]).unwrap_err().kind, "request");
    let token = Secret::new(forged().as_bytes(), None);
    let mut unhanded = request(&json!({ "nonce": 1 }));
    unhanded["token"] = json!(0);
    let refused = check(&unhanded.to_string(), &[&token]).unwrap_err();
    assert_eq!(refused.kind, "request");
}

#[test]
fn a_token_is_screened_with_no_key_and_told_which_keys_check_it() {
    let mut keyless = request(&json!({}));
    let keys = keyless["jwks"].take();
    keyless.as_object_mut().unwrap().remove("jwks");
    let answer: Value = serde_json::from_str(&screened(&keyless).unwrap()).unwrap();
    assert_eq!(
        answer,
        json!({ "issuer": "https://token.actions.example", "key_id": "ed-one" })
    );
    // A token signed by another key passes the screen, which proves
    // nothing, and the rules it asks refuse it before any key is read.
    keyless["token"] = json!(forged());
    assert!(screened(&keyless).is_ok());
    keyless["issuers"] = json!(["https://other.example"]);
    let refused = screened(&keyless).unwrap_err();
    assert_eq!(refused.kind, "wrong_issuer");
    // Keys are read where the token is checked, and a screen given them
    // is asked what it does not do.
    keyless["jwks"] = keys;
    assert_eq!(screened(&keyless).unwrap_err().kind, "request");
    keyless["jwks"] = Value::Null;
    assert_eq!(screened(&keyless).unwrap_err().kind, "wrong_issuer");
    assert_eq!(screen("{}", &[]).unwrap_err().kind, "request");
}

#[test]
fn a_floor_of_rsa_bits_past_what_a_machine_counts_in_refuses_every_rsa_key() {
    let mut presented = presented(include_str!(
        "../../../../vectors/openid/check/rsa-of-the-size-the-rules-take.json"
    ));
    assert!(checked(&presented).is_ok());
    for bits in [1_u64 << 32, (1 << 53) - 1, u64::MAX] {
        presented["fewest_rsa_bits"] = json!(bits);
        let refused = checked(&presented).unwrap_err();
        assert_eq!(refused.kind, "unfit_key", "{bits}");
    }
}

#[test]
fn a_token_is_checked_with_an_rsa_key_of_the_fewest_bits_the_engine_takes() {
    // A modulus of 256 bytes whose first is 1 has 2041 bits; one of 255
    // bytes has 2040 at most.
    let mut modulus = [0xff; 256];
    modulus[0] = 1;
    let fewest = lunarlight_crypto::PublicKey::rsa(&modulus, &[1, 0, 1]).unwrap();
    assert!(verifier().takes(&fewest));
    let fewer = lunarlight_crypto::PublicKey::rsa(&[0xff; 255], &[1, 0, 1]).unwrap();
    assert!(!verifier().takes(&fewer));
}

#[test]
fn the_algorithms_a_token_is_checked_with_are_told() {
    for name in [
        "RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256", "ES384", "EdDSA", "Ed25519",
    ] {
        assert!(is_algorithm(name), "{name}");
    }
    for name in ["HS256", "ES512", "RS1", "none"] {
        assert!(!is_algorithm(name), "{name}");
    }
}

/// A token of the vectors signed by a key that is not the issuer's.
fn forged() -> String {
    let vector = presented(include_str!(
        "../../../../vectors/openid/check/signed-by-another-key.json"
    ));
    vector["token"].as_str().unwrap().to_owned()
}

#[test]
fn the_token_is_quoted_nowhere() {
    let forged = forged();
    let failure = checked(&request(&json!({ "token": forged }))).unwrap_err();
    assert_eq!(failure.kind, "wrong_signature");
    let signature = forged.rsplit_once('.').unwrap().1;
    assert!(!failure.message.contains(signature), "{failure}");
    let shown = format!("{:?}", checked(&request(&json!({}))).unwrap());
    assert!(!shown.contains("org/plugin"), "{shown}");
}

/// A token of the vectors that names no `sub` and no `iat`, and the rules
/// it is held to.
fn bare() -> Value {
    presented(include_str!(
        "../../../../vectors/openid/check/jwt-without-a-subject-or-an-issue.json"
    ))
}

#[test]
fn a_bearer_token_names_whom_it_is_about_where_it_does() {
    let token = checked(&bare()).unwrap();
    let said: Value = serde_json::from_str(&token.said()).unwrap();
    assert_eq!(said["subject"], Value::Null);
    let mut held = bare();
    held["profile"] = json!("id_token");
    assert_eq!(checked(&held).unwrap_err().kind, "malformed");
}

#[test]
fn a_time_that_is_not_accepted_says_which() {
    let mut held = bare();
    held["lifetime"] = json!(3600);
    let failure = checked(&held).unwrap_err();
    assert_eq!(failure.kind, "outside_tolerance");
    assert_eq!(failure.detail["timing"], "no_issue");
}

#[test]
fn a_refusal_a_host_makes_is_the_engine_s_own() {
    let made = refused("wrong_claim", r#"{"what":"hd"}"#).unwrap();
    assert_eq!(made.kind, "wrong_claim");
    assert_eq!(made.detail["what"], "hd");
    assert_eq!(
        made.message,
        "the token carries no accepted value of the claim hd"
    );
    let made = refused("malformed", r#"{"what":"id_token"}"#).unwrap();
    assert_eq!(made.message, "the id_token is not in its form");
    let late = refused("outside_tolerance", r#"{"timing":"not_yet"}"#).unwrap();
    assert_eq!(late.detail["timing"], "not_yet");
    assert_eq!(
        late.message,
        "the token's time is not accepted: it is not valid yet"
    );
    let untimed = refused("outside_tolerance", "{}").unwrap();
    assert_eq!(untimed.detail["timing"], "expired");
    for (kind, said) in [
        ("wrong_signature", "no key verifies the token"),
        (
            "unusable_key",
            "a key is not written the way the issuer's keys are written",
        ),
        (
            "unknown_key",
            "the token names a key that is not known here",
        ),
        (
            "algorithm",
            "the token is signed with an algorithm that is not accepted",
        ),
        (
            "critical",
            "the token marks a member of its header as critical, an extension that is not understood",
        ),
        (
            "unfit_key",
            "the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take",
        ),
        ("wrong_issuer", "the token was issued by someone else"),
        ("wrong_audience", "the token was issued for someone else"),
        ("wrong_nonce", "the token was issued for another sign-in"),
        (
            "stale_sign_in",
            "the token says the user signed in longer ago than is accepted",
        ),
    ] {
        let made = refused(kind, "{}").unwrap();
        assert_eq!((made.kind, made.message.as_str()), (kind, said));
        assert!(made.detail.is_empty(), "{kind}");
    }
    for (kind, about) in [
        ("replayed", "{}"),
        ("missing", "{}"),
        ("wrong_claim", "1"),
        ("wrong_claim", r#"{"more":1}"#),
        ("outside_tolerance", r#"{"timing":"later"}"#),
    ] {
        assert_eq!(refused(kind, about).unwrap_err().kind, "request", "{kind}");
    }
}

#[test]
fn a_time_is_said_by_its_name() {
    assert_eq!(timing("not_yet").unwrap(), "is not valid yet");
    assert_eq!(timing("expired").unwrap(), "has expired");
    assert_eq!(timing("later").unwrap_err().kind, "request");
}

#[test]
fn a_token_is_held_to_an_instant_and_to_no_bare_count() {
    crate::testing::instants_alone(|now| checked(&request(&json!({ "now": now }))));
    // A screen takes no keys, and one handed some is refused whatever it is
    // asked at.
    let mut keyless = request(&json!({}));
    keyless.as_object_mut().unwrap().remove("jwks");
    crate::testing::instants_alone(|now| {
        let mut asked = keyless.clone();
        asked["now"] = now.clone();
        screened(&asked)
    });
}
