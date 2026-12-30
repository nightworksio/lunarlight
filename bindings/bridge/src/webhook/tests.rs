use super::*;
use crate::testing::{asked, done};

const NOW: &str = "2026-01-01T00:00:00Z";

/// The key every delivery here is verified with, lent at place 0.
fn key() -> Secret {
    Secret::new(b"key", None)
}

/// `request` verified with [`key`].
fn verified(request: &str, body: &[u8]) -> Result<Verified, Failure> {
    verify(request, body, &[&key()])
}

fn request(fields: &Value) -> String {
    let mut request = json!({ "headers": [], "keys": [{ "secret": 0 }], "now": NOW });
    for (name, value) in fields.as_object().unwrap() {
        request[name] = value.clone();
    }
    request.to_string()
}

fn kind(fields: &Value, body: &[u8]) -> &'static str {
    verified(&request(fields), body).unwrap_err().kind
}

#[test]
fn the_catalogue_is_named() {
    let names: Vec<String> = serde_json::from_str(&vendors()).unwrap();
    assert_eq!(names.len(), catalogue::ALL.len());
    assert!(names.contains(&"stripe".to_owned()));
}

#[test]
fn a_vendor_or_a_scheme_is_named_and_never_both_or_neither() {
    let stamped = json!({ "kind": "stamped", "header": "x" });
    assert_eq!(kind(&json!({ "vendor": "github" }), b""), "missing");
    assert_eq!(kind(&json!({ "scheme": stamped }), b""), "missing");
    assert_eq!(kind(&json!({ "vendor": "acme" }), b""), "request");
    assert_eq!(kind(&json!({}), b""), "request");
    assert_eq!(
        kind(&json!({ "vendor": "github", "scheme": stamped }), b""),
        "request"
    );
    assert_eq!(
        kind(&json!({ "vendor": "github", "more": 1 }), b""),
        "request"
    );
}

#[test]
fn a_scheme_of_ones_own_is_read_as_given() {
    let body = |hash: &str, encoding: &str| json!({ "scheme": { "kind": "body", "header": "x-sig", "prefix": "", "hash": hash, "encoding": encoding } });
    // HMAC-SHA256 and HMAC-SHA1 of "a" under "key".
    let sha256 = "780c3db4ce3de5b9e55816fba98f590631d96c075271b26976238d5f4444219b";
    let sha1 = "0db21f05052f323e714ef9bf1f7b000ffe97e8a0";
    for (fields, signature) in [
        (body("sha256", "hex"), sha256.to_owned()),
        (body("sha1", "hex"), sha1.to_owned()),
        (
            body("sha256", "base64"),
            "eAw9tM495bnlWBb7qY9ZBjHZbAdScbJpdiONX0REIZs=".to_owned(),
        ),
        (
            body("sha1", "base64"),
            "DbIfBQUvMj5xTvm/H3sAD/6X6KA=".to_owned(),
        ),
    ] {
        let mut request: Value = serde_json::from_str(&request(&fields)).unwrap();
        request["headers"] = json!([["x-sig", signature]]);
        let verified = verified(&request.to_string(), b"a").unwrap();
        let proven: Value = serde_json::from_str(&verified.proven()).unwrap();
        assert_eq!(
            (&proven["scheme"], &proven["proof"]),
            (&json!("x-sig"), &json!("signed"))
        );
    }
    let token = json!({ "scheme": { "kind": "token", "header": "x-token" } });
    let mut request: Value = serde_json::from_str(&request(&token)).unwrap();
    request["headers"] = json!([["x-token", "key"]]);
    assert_eq!(
        verified(&request.to_string(), b"").unwrap().proven(),
        r#"{"digest":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","id":null,"key":null,"proof":"presented","scheme":"x-token","until":null}"#
    );
    // The token presented in a header is lent as a handle as well.
    request["headers"] = json!([["x-token", [{ "secret": 0 }]]]);
    assert!(verified(&request.to_string(), b"").is_ok());
    request["headers"] = json!([["x-token", [{ "secret": 1 }]]]);
    assert_eq!(
        verified(&request.to_string(), b"").unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_signed_time_says_until_when_it_is_accepted() {
    let until = |fields: &Value, header: [&str; 2]| {
        let mut delivery: Value = serde_json::from_str(&request(fields)).unwrap();
        delivery["headers"] = json!([header]);
        let verified = verified(&delivery.to_string(), b"a").unwrap();
        serde_json::from_str::<Value>(&verified.proven()).unwrap()["until"].clone()
    };
    // HMAC-SHA256 of "1767225600.a" under "key", as Stripe signs it.
    let stamped = [
        "stripe-signature",
        "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f",
    ];
    assert_eq!(
        until(&json!({ "vendor": "stripe" }), stamped),
        "2026-01-01T00:05:00Z"
    );
    let unsigned = json!({ "scheme": { "kind": "body", "header": "x-sig", "prefix": "", "hash": "sha1", "encoding": "hex" } });
    let signed = ["x-sig", "0db21f05052f323e714ef9bf1f7b000ffe97e8a0"];
    assert_eq!(until(&unsigned, signed), Value::Null);
}

#[test]
fn a_stamped_scheme_reads_the_label_it_is_given() {
    // The same signature as Stripe's above, named `sha256`.
    let labelled = |label: Value| {
        let mut request: Value = serde_json::from_str(&request(&json!({
            "scheme": { "kind": "stamped", "header": "x-sig", "label": label }
        })))
        .unwrap();
        request["headers"] = json!([[
            "x-sig",
            "t=1767225600,sha256=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
        ]]);
        verified(&request.to_string(), b"a").map(|verified| verified.proven())
    };
    assert!(labelled(json!("sha256")).is_ok());
    assert_eq!(labelled(json!("v1")).unwrap_err().kind, "malformed");
    assert_eq!(labelled(Value::Null).unwrap_err().kind, "request");
    assert_eq!(labelled(json!("t")).unwrap_err().kind, "malformed");
    assert_eq!(labelled(json!(1)).unwrap_err().kind, "request");
}

#[test]
fn a_key_with_an_id_and_an_address_are_handed_on() {
    let fields = json!({
        "vendor": "twilio",
        "keys": [{ "secret": 0, "id": "one" }],
        "method": "POST",
        "url": "https://example.com/hook",
    });
    assert_eq!(kind(&fields, b""), "missing");
    assert_eq!(kind(&json!({ "vendor": "twilio" }), b""), "unaddressed");
    // A key is a handle, and one the call was not handed is refused.
    let unhanded = request(&json!({ "vendor": "twilio", "keys": [{ "secret": 1 }] }));
    assert_eq!(verified(&unhanded, b"").unwrap_err().kind, "request");
    let written = request(&json!({ "vendor": "twilio", "keys": [{ "secret": "key" }] }));
    assert_eq!(verified(&written, b"").unwrap_err().kind, "request");
}

#[test]
fn a_token_is_read_with_the_issuers_keys() {
    let pushed = |jwks: Value| {
        json!({ "headers": [["authorization", "Bearer a.b.c"]], "jwks": jwks, "audience": "a", "email": "e", "now": NOW })
            .to_string()
    };
    assert_eq!(
        verify_token(&pushed(json!({ "keys": [] })), &[])
            .unwrap_err()
            .kind,
        "malformed"
    );
    assert_eq!(
        verify_token(&pushed(json!([])), &[]).unwrap_err().kind,
        "unusable_key"
    );
    assert_eq!(verify_token("{}", &[]).unwrap_err().kind, "request");
    // A token from an issuer of one's own is read against its names.
    let issued = |issuers: Value| {
        let mut request: Value = serde_json::from_str(&pushed(json!({ "keys": [] }))).unwrap();
        request["issuers"] = issuers;
        verify_token(&request.to_string(), &[]).unwrap_err().kind
    };
    assert_eq!(issued(json!(["https://issuer.example"])), "malformed");
    assert_eq!(issued(json!("one")), "request");
}

#[test]
fn a_refusal_says_what_it_is_about_and_the_issuers_keys_are_checked_alone() {
    let missing = verified(&request(&json!({ "vendor": "github" })), b"").unwrap_err();
    assert_eq!(missing.kind, "missing");
    assert!(missing.detail["what"].is_string());
    let late = refusal(&Refused::Unidentified);
    assert!(late.detail.is_empty());
    assert_eq!(check_jwks(br#"{ "keys": [] }"#), Ok(()));
    assert_eq!(check_jwks(b"[]").unwrap_err().kind, "unusable_key");
}

#[test]
fn an_instant_is_written_in_rfc_3339() {
    assert_eq!(instant(NOW).unwrap().as_second(), 1_767_225_600);
    assert_eq!(instant("yesterday").unwrap_err().kind, "request");
    let unread = verified(
        &request(&json!({ "vendor": "stripe", "now": "yesterday" })),
        b"",
    );
    assert_eq!(unread.unwrap_err().kind, "request");
}

/// A delivery Stripe signed, which is identified and accepted until
/// five minutes past its signed time.
fn stripe() -> Verified {
    let mut request: Value =
        serde_json::from_str(&request(&json!({ "vendor": "stripe" }))).unwrap();
    request["headers"] = json!([[
        "stripe-signature",
        "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
    ]]);
    verified(&request.to_string(), b"a").unwrap()
}

#[test]
fn a_delivery_is_accepted_once_as_the_hosts_store_answers() {
    let verified = stripe();
    let task = asked(verified.once("2026-01-01T00:00:00Z"));
    let question: Value = serde_json::from_str(task.question()).unwrap();
    let id = verified.0.id().unwrap();
    assert_eq!(
        question,
        json!({ "port": "seen", "call": "insert", "id": id, "until": "2026-01-01T00:05:00Z" })
    );
    assert_eq!(done(task.answer(r#"{ "ok": true }"#)), Ok(verified.clone()));
    // Asked to be remembered longer, it is remembered for as long.
    let later = asked(verified.once("2026-01-02T00:00:00Z"));
    assert!(later.question().contains("2026-01-02T00:00:00Z"));
    let replayed = done(later.answer(r#"{ "ok": false }"#)).unwrap_err();
    assert_eq!(replayed.kind, "replayed");
}

#[test]
fn a_delivery_released_is_forgotten_as_the_hosts_store_answers() {
    let accepted = stripe();
    let task = asked(accepted.release());
    let question: Value = serde_json::from_str(task.question()).unwrap();
    let id = accepted.0.id().unwrap();
    assert_eq!(
        question,
        json!({ "port": "seen", "call": "release", "id": id })
    );
    assert_eq!(done(task.answer(r#"{ "ok": null }"#)), Ok(()));
    let task = asked(accepted.release());
    let unkept = done(task.answer(r#"{ "error": "unreachable" }"#)).unwrap_err();
    assert_eq!(unkept.kind, "unkept");
    assert_eq!(unkept.detail["what"], "the store did not answer");
    let task = asked(accepted.release());
    let unread = done(task.answer(r#"{ "ok": true }"#)).unwrap_err();
    assert_eq!(unread.kind, "request");
    // A delivery that names no id asks the store nothing.
    let token = json!({ "scheme": { "kind": "token", "header": "x-token" } });
    let mut request: Value = serde_json::from_str(&request(&token)).unwrap();
    request["headers"] = json!([["x-token", "key"]]);
    let presented = verified(&request.to_string(), b"").unwrap();
    assert_eq!(done(presented.release()), Ok(()));
}

#[test]
fn a_tolerance_and_a_bound_on_the_signatures_are_handed_on() {
    // Stripe's delivery, signed at 2026-01-01T00:00:00Z.
    let at = |now: &str, fields: &Value| {
        let mut request: Value =
            serde_json::from_str(&request(&json!({ "vendor": "stripe", "now": now }))).unwrap();
        for (name, value) in fields.as_object().unwrap() {
            request[name] = value.clone();
        }
        request["headers"] = json!([[
            "stripe-signature",
            "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
        ]]);
        verified(&request.to_string(), b"a").map(|verified| verified.proven())
    };
    let later = "2026-01-01T00:10:00Z";
    assert_eq!(at(later, &json!({})).unwrap_err().kind, "outside_tolerance");
    let proven: Value =
        serde_json::from_str(&at(later, &json!({ "tolerance": 600 })).unwrap()).unwrap();
    assert_eq!(proven["until"], "2026-01-01T00:10:00Z");
    let most = at(later, &json!({ "tolerance": 86_400 })).unwrap();
    assert!(most.contains("2026-01-01T00:20:00Z"), "{most}");
    assert!(at(NOW, &json!({ "most_signatures": 1 })).is_ok());
    assert_eq!(
        at(NOW, &json!({ "tolerance": "long" })).unwrap_err().kind,
        "request"
    );
    // A number is taken whole, and one outside the bounds as the nearer
    // end, however far.
    for (tolerance, until) in [
        (json!(600.9), "2026-01-01T00:10:00Z"),
        (json!(1e30), "2026-01-01T00:20:00Z"),
    ] {
        let proven = at(later, &json!({ "tolerance": tolerance })).unwrap();
        assert!(proven.contains(until), "{tolerance}: {proven}");
    }
    for tolerance in [json!(-1), json!(-0.5), json!(-1e30)] {
        assert!(at(NOW, &json!({ "tolerance": tolerance })).is_ok());
        let second = "2026-01-01T00:00:01Z";
        let refused = at(second, &json!({ "tolerance": tolerance })).unwrap_err();
        assert_eq!(refused.kind, "outside_tolerance", "{tolerance}");
    }
    for most in [json!(-1), json!(-1e30), json!(0.5), json!(1.9), json!(2.5)] {
        assert!(
            at(NOW, &json!({ "most_signatures": most })).is_ok(),
            "{most}"
        );
    }
    assert_eq!(
        at(NOW, &json!({ "most_signatures": "two" }))
            .unwrap_err()
            .kind,
        "request"
    );
    // Two signatures, one more than the bound, are refused unchecked.
    let mut two: Value = serde_json::from_str(&request(
        &json!({ "vendor": "stripe", "most_signatures": 1 }),
    ))
    .unwrap();
    two["headers"] = json!([[
        "stripe-signature",
        "t=1767225600,v1=00,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
    ]]);
    assert_eq!(
        verified(&two.to_string(), b"a").unwrap_err().kind,
        "malformed"
    );
    for most in [json!(-1), json!(1.9), json!(0)] {
        two["most_signatures"] = most.clone();
        let refused = verified(&two.to_string(), b"a").unwrap_err();
        assert_eq!(refused.kind, "malformed", "{most}");
    }
    for most in [json!(2), json!(2.9), json!(1e30)] {
        two["most_signatures"] = most.clone();
        assert!(verified(&two.to_string(), b"a").is_ok(), "{most}");
    }
    // A whole number past every integer is read as one too.
    two["most_signatures"] = json!(2);
    let written = two.to_string().replace(
        r#""most_signatures":2"#,
        r#""most_signatures":1180591620717411303424"#,
    );
    assert!(written.contains("1180591620717411303424"));
    assert!(verified(&written, b"a").is_ok());
}

#[test]
fn the_bounds_are_the_engine_s() {
    assert_eq!(MOST_TOLERANCE, 1200);
    assert_eq!(MOST_SIGNATURES, 16);
}

#[test]
fn a_bound_is_taken_whole_and_outside_its_range_as_the_nearer_end() {
    assert_eq!(counted(f64::MAX), 16);
    assert_eq!(counted(16.5), 16);
    assert_eq!(counted(15.99), 15);
    assert_eq!(counted(0.99), 0);
    assert_eq!(counted(-0.5), 0);
    assert_eq!(lasting(-1e300), SignedDuration::MIN);
    assert_eq!(lasting(1e300), SignedDuration::MAX);
    assert_eq!(lasting(1.5), SignedDuration::from_millis(1500));
    assert_eq!(lasting(f64::NAN), SignedDuration::MAX);
}

#[test]
fn a_store_that_fails_is_never_quoted_and_one_that_cannot_be_read_is_the_hosts_mistake() {
    let task = asked(stripe().once(NOW));
    let unkept = done(task.answer(r#"{ "error": "unreachable" }"#)).unwrap_err();
    assert_eq!(
        (unkept.kind, unkept.message.as_str()),
        (
            "unkept",
            "whether the delivery was accepted before could not be kept: the store did not answer"
        )
    );
    assert_eq!(unkept.detail["what"], "the store did not answer");
    let task = asked(stripe().once(NOW));
    let unread = done(task.answer(r#"{ "ok": "yes" }"#)).unwrap_err();
    assert_eq!(unread.kind, "request");
    assert_eq!(
        done(stripe().once("yesterday")).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_delivery_nothing_identifies_is_refused_before_the_store_is_asked() {
    let token = json!({ "scheme": { "kind": "token", "header": "x-token" } });
    let mut request: Value = serde_json::from_str(&request(&token)).unwrap();
    request["headers"] = json!([["x-token", "key"]]);
    let presented = verified(&request.to_string(), b"").unwrap();
    assert_eq!(done(presented.once(NOW)).unwrap_err().kind, "unidentified");
}

#[test]
fn a_refusal_a_host_makes_is_the_one_the_engine_tells() {
    let what = || "x-signature".to_owned();
    let every = [
        ("missing", Refused::Missing { what: what() }),
        ("repeated", Refused::Repeated { what: what() }),
        ("malformed", Refused::Malformed { what: what() }),
        ("wrong_signature", Refused::WrongSignature),
        (
            "outside_tolerance",
            Refused::OutsideTolerance {
                timing: Timing::NotYet,
            },
        ),
        ("replayed", Refused::Replayed),
        ("unidentified", Refused::Unidentified),
        (
            "unkept",
            Refused::Unkept {
                reason: SeenError::new(what()),
            },
        ),
        ("no_key", Refused::NoKey),
        ("unusable_key", Refused::UnusableKey),
        ("unknown_key", Refused::UnknownKey),
        ("unaddressed", Refused::Unaddressed),
        ("algorithm", Refused::Algorithm),
        ("critical", Refused::Critical),
        ("unfit_key", Refused::UnfitKey),
        ("wrong_issuer", Refused::WrongIssuer),
        ("wrong_audience", Refused::WrongAudience),
        ("wrong_account", Refused::WrongAccount),
        ("wrong_nonce", Refused::WrongNonce),
        ("stale_sign_in", Refused::StaleSignIn),
        ("wrong_claim", Refused::WrongClaim { what: what() }),
    ];
    let about = json!({ "what": what(), "timing": "not_yet" }).to_string();
    for (kind, engine) in every {
        let made = refused(kind, &about).unwrap();
        assert_eq!(made, refusal(&engine), "{kind}");
        assert_eq!(made.kind, kind);
    }
}

#[test]
fn a_refusal_a_host_makes_names_what_it_is_given_and_no_more() {
    let missing = refused("missing", "{}").unwrap();
    assert_eq!(missing.message, "the delivery carries no ");
    assert_eq!(missing.detail["what"], "");
    let expired = refused("outside_tolerance", "{}").unwrap();
    assert_eq!(
        expired,
        refusal(&Refused::OutsideTolerance {
            timing: Timing::Expired
        })
    );
    let unkept = refused("unkept", r#"{ "what": "redis://:hunter2@cache" }"#).unwrap();
    assert!(!unkept.message.contains("hunter2"), "{}", unkept.message);
    assert!(!unkept.detail["what"].to_string().contains("hunter2"));
    for (kind, about) in [
        ("acme", "{}"),
        ("missing", "[]"),
        ("missing", r#"{ "who": "x" }"#),
        ("outside_tolerance", r#"{ "timing": "soon" }"#),
    ] {
        assert_eq!(refused(kind, about).unwrap_err().kind, "request");
    }
}

#[test]
fn a_time_says_what_the_engine_says_of_it() {
    for timing in Timing::ALL {
        assert_eq!(super::timing(timing.name()).unwrap(), timing.to_string());
    }
    assert_eq!(super::timing("soon").unwrap_err().kind, "request");
}

#[test]
fn a_signature_is_checked_with_an_rsa_key_of_the_fewest_bits_a_token_is() {
    // A modulus of 256 bytes whose first is 1 has 2041 bits, the fewest a
    // token is checked with; one of 255 bytes has 2040 at most.
    let modulus = |length: usize, first: u8| {
        let mut modulus = vec![0xff; length];
        modulus[0] = first;
        modulus
    };
    let fewest = lunarlight_crypto::PublicKey::rsa(&modulus(256, 1), &[1, 0, 1]).unwrap();
    assert!(verifier().takes(&fewest));
    let fewer = lunarlight_crypto::PublicKey::rsa(&modulus(255, 0xff), &[1, 0, 1]).unwrap();
    assert!(!verifier().takes(&fewer));
}
