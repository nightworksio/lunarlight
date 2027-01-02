//! A delivery signed as every inbox checks one, by the draft or by RFC
//! 9421.

use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_testkit::exchange::header;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};

use super::*;
use crate::testing::{ed25519, rsa};

const KEY: &str = "https://social.example/users/ana#main-key";

fn now() -> Timestamp {
    "2027-01-15T08:00:00Z".parse().unwrap()
}

fn signed(request: Request, key_id: &str, key: &PrivateKey) -> Result<Request, Error> {
    answered(sign(
        request,
        key_id,
        &RustCrypto::new(FakeRandom::seeded(7)),
        key,
        &StoppedClock::at(now()),
    ))
    .unwrap()
}

#[test]
fn a_delivery_is_a_post_of_activity_json_to_an_inbox_on_https() {
    let request = delivery(
        "https://inbox.example/inbox",
        b"{}",
        Ids::new(),
        "tester/1.0",
    )
    .unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), "https://inbox.example/inbox");
    assert_eq!(request.body, b"{}");
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert_eq!(
        header(&request, "content-type").as_deref(),
        Some(ACTIVITY_JSON)
    );
    assert_eq!(
        header(&request, "user-agent").as_deref(),
        Some("tester/1.0")
    );
    for refused in [
        "http://inbox.example/inbox",
        "https://inbox.example:8443/inbox",
        "https://10.0.0.1/inbox",
        "inbox",
    ] {
        assert_eq!(
            delivery(refused, b"{}", Ids::new(), "a").map_err(|e| e.kind()),
            Err("bad_id"),
            "{refused}"
        );
    }
    assert!(
        delivery(
            "http://localhost:3000/inbox",
            b"{}",
            Ids::new().with_http().with_ports(),
            "a"
        )
        .is_ok()
    );
}

#[test]
fn a_delivery_signs_its_target_host_date_digest_and_type_and_names_its_key() {
    let request = delivery("https://inbox.example/inbox", b"{}", Ids::new(), "a").unwrap();
    let signed = signed(request, KEY, rsa().private().unwrap()).unwrap();
    assert_eq!(
        header(&signed, "date").as_deref(),
        Some("Fri, 15 Jan 2027 08:00:00 GMT")
    );
    assert_eq!(
        header(&signed, "digest").as_deref(),
        Some("SHA-256=RBNvo1WzZ4oRRq0W9+hknpT7T8If536DEMBg9hyq/4o=")
    );
    let signature = header(&signed, "signature").unwrap();
    assert!(
        signature.starts_with(
            r#"keyId="https://social.example/users/ana#main-key",algorithm="rsa-sha256",headers="(request-target) host date digest content-type",signature=""#
        ),
        "{signature}"
    );
    assert_eq!(header(&signed, "host"), None);
}

#[test]
fn a_fetch_is_signed_over_its_target_host_and_date_and_another_key_names_hs2019() {
    let request = Request::new(Method::Get, "https://social.example:8443/users/bo".into());
    let signed = signed(request, KEY, ed25519().private().unwrap()).unwrap();
    let signature = header(&signed, "signature").unwrap();
    assert!(
        signature.starts_with(&format!(
            r#"keyId="{KEY}",algorithm="hs2019",headers="(request-target) host date",signature=""#
        )),
        "{signature}"
    );
    assert_eq!(header(&signed, "digest"), None);
}

#[test]
fn a_delivery_that_cannot_be_signed_is_refused() {
    let request = || delivery("https://inbox.example/inbox", b"{}", Ids::new(), "a").unwrap();
    assert_eq!(
        signed(
            request(),
            "https://social.example/\"#k",
            rsa().private().unwrap()
        )
        .map_err(|e| e.kind()),
        Err("key_id")
    );
    let nowhere = Request::new(Method::Post, "mailto:ana@social.example".into());
    assert_eq!(
        signed(nowhere, KEY, rsa().private().unwrap()).map_err(|e| e.kind()),
        Err("bad_id")
    );
    // A URL of a scheme that is not special may have an empty host, which names no one to sign for.
    let hostless = Request::new(Method::Post, "foo:///inbox".into());
    assert_eq!(
        signed(hostless, KEY, rsa().private().unwrap()).map_err(|e| e.kind()),
        Err("bad_id")
    );
    let broken = Request::new(Method::Post, "not a url".into());
    assert_eq!(
        signed(broken, KEY, rsa().private().unwrap()).map_err(|e| e.kind()),
        Err("bad_id")
    );
    assert_eq!(
        named(KeyKind::Shared).map_err(|e| e.kind()),
        Err("algorithm")
    );
    assert_eq!(
        named(KeyKind::Ec(Curve::P384)),
        Ok((Algorithm::EcdsaP384Sha384, AlgorithmName::Hs2019))
    );
    assert_eq!(
        named(KeyKind::Ec(Curve::P256)),
        Ok((Algorithm::EcdsaP256Sha256, AlgorithmName::Hs2019))
    );
}

fn signed_by_message(request: Request, key_id: &str, key: &PrivateKey) -> Result<Request, Error> {
    answered(sign_message(
        request,
        key_id,
        &RustCrypto::new(FakeRandom::seeded(7)),
        key,
        &StoppedClock::at(now()),
    ))
    .unwrap()
}

#[test]
fn a_delivery_signed_by_rfc_9421_covers_its_method_target_digest_and_type() {
    let request = delivery("https://inbox.example/inbox", b"{}", Ids::new(), "a").unwrap();
    let signed = signed_by_message(request, KEY, ed25519().private().unwrap()).unwrap();
    assert_eq!(
        header(&signed, "content-digest").as_deref(),
        Some("sha-256=:RBNvo1WzZ4oRRq0W9+hknpT7T8If536DEMBg9hyq/4o=:")
    );
    assert_eq!(
        header(&signed, "signature-input").as_deref(),
        Some(
            r#"sig1=("@method" "@target-uri" "content-digest" "content-type");created=1800000000;keyid="https://social.example/users/ana#main-key""#
        )
    );
    let signature = header(&signed, "signature").unwrap();
    assert!(signature.starts_with("sig1=:"), "{signature}");
    // The signature is a secret, and what it covers is not.
    let held: Vec<&str> = signed
        .headers
        .iter()
        .filter(|(_, value)| value.to_string() != value.expose().as_str())
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(held, ["Signature"]);
    for unsent in ["date", "digest", "host"] {
        assert_eq!(header(&signed, unsent), None, "{unsent}");
    }
}

#[test]
fn a_fetch_signed_by_rfc_9421_covers_its_method_and_target() {
    let request = Request::new(Method::Get, "https://social.example:8443/users/bo".into());
    let signed = signed_by_message(request, KEY, rsa().private().unwrap()).unwrap();
    assert_eq!(
        header(&signed, "signature-input").as_deref(),
        Some(&*format!(
            r#"sig1=("@method" "@target-uri");created=1800000000;keyid="{KEY}""#
        ))
    );
    assert_eq!(header(&signed, "content-digest"), None);
    // A body with no type is signed over its digest alone.
    let untyped = Request::new(Method::Post, "https://inbox.example/inbox".into()).body(b"{}");
    let signed = signed_by_message(untyped, KEY, rsa().private().unwrap()).unwrap();
    assert_eq!(
        header(&signed, "signature-input").as_deref(),
        Some(&*format!(
            r#"sig1=("@method" "@target-uri" "content-digest");created=1800000000;keyid="{KEY}""#
        ))
    );
}

#[test]
fn a_delivery_that_cannot_be_signed_by_rfc_9421_is_refused() {
    let request = || delivery("https://inbox.example/inbox", b"{}", Ids::new(), "a").unwrap();
    let key = ed25519();
    let key = key.private().unwrap();
    // A quote is written in a structured field's string; a character past
    // printable ASCII is not.
    assert!(signed_by_message(request(), "https://social.example/\"#k", key).is_ok());
    assert_eq!(
        signed_by_message(request(), "https://social.example/é", key).map_err(|e| e.kind()),
        Err("unwritable")
    );
    for nowhere in ["mailto:ana@social.example", "foo:///inbox", "not a url"] {
        let request = Request::new(Method::Post, nowhere.into());
        assert_eq!(
            signed_by_message(request, KEY, key).map_err(|e| e.kind()),
            Err("bad_id"),
            "{nowhere}"
        );
    }
}

#[test]
fn an_inbox_s_answer_says_whether_to_deliver_again() {
    let answer = |status: u16, headers: Headers| outcome(&Response::new(status, headers, ""));
    assert_eq!(answer(202, Headers::new()), Outcome::Delivered);
    assert_eq!(answer(200, Headers::new()), Outcome::Delivered);
    assert_eq!(answer(410, Headers::new()), Outcome::Gone);
    for status in [408, 425, 500, 503] {
        assert_eq!(
            answer(status, Headers::new()),
            Outcome::Later { retry_after: None },
            "{status}"
        );
    }
    assert_eq!(
        answer(429, Headers::received([("Retry-After", "30")])),
        Outcome::Later {
            retry_after: Some(Duration::from_secs(30))
        }
    );
    for status in [400, 401, 403, 404, 422, 302] {
        assert_eq!(
            answer(status, Headers::new()),
            Outcome::Refused { status },
            "{status}"
        );
    }
}

#[test]
fn an_outcome_is_named_as_in_every_language() {
    let named = [
        Outcome::Delivered,
        Outcome::Gone,
        Outcome::Later { retry_after: None },
        Outcome::Refused { status: 400 },
    ]
    .map(Outcome::name);
    assert_eq!(named, ["delivered", "gone", "later", "refused"]);
}
