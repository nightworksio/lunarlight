use std::future::Future;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_crypto::{CryptoError, Jwk};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::FakeRandom;
use serde_json::{Value, json};

use super::*;

/// RFC 7515's key of appendix A.1, which signs HS256.
const SHARED: &str = r#"{"kty":"oct","k":"AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow"}"#;

/// RFC 8037's key of appendix A.1, which signs `EdDSA`.
const ED25519: &str = r#"{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}"#;

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}

fn decoded(part: &str) -> Value {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
}

fn client(issued: Timestamp) -> Assertion {
    Assertion::new(
        "app",
        "app",
        "https://server.example.com/token",
        issued,
        Duration::from_secs(300),
    )
    .id("id-1")
}

#[test]
fn a_service_account_asserts_its_claims_for_an_hour() {
    let assertion = Assertion::new(
        "robot@project.iam.example.com",
        "releases@example.org",
        "https://oauth2.example.com/token",
        at(1_000),
        Duration::from_secs(3600),
    )
    .claim("scope", "https://www.example.com/auth/mail.send");
    let input = assertion.signing_input(Algorithm::RsaPkcs1Sha256).unwrap();
    let (header, claims) = input.split_once('.').unwrap();
    assert_eq!(
        header,
        URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#)
    );
    assert_eq!(
        decoded(claims),
        json!({
            "iss": "robot@project.iam.example.com",
            "scope": "https://www.example.com/auth/mail.send",
            "aud": "https://oauth2.example.com/token",
            "exp": 4_600,
            "iat": 1_000,
            "sub": "releases@example.org",
        })
    );
}

#[test]
fn the_claims_are_written_in_one_order_with_no_space() {
    let input = client(at(1_300_819_380))
        .key_id("2026-01")
        .claim("b", "two")
        .claim("a", "one")
        .signing_input(Algorithm::HmacSha256)
        .unwrap();
    let (header, claims) = input.split_once('.').unwrap();
    assert_eq!(
        String::from_utf8(URL_SAFE_NO_PAD.decode(header).unwrap()).unwrap(),
        r#"{"alg":"HS256","typ":"JWT","kid":"2026-01"}"#
    );
    assert_eq!(
        String::from_utf8(URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap(),
        r#"{"iss":"app","sub":"app","aud":"https://server.example.com/token","iat":1300819380,"exp":1300819680,"jti":"id-1","b":"two","a":"one"}"#
    );
}

#[test]
fn a_string_is_escaped_as_json_stringify_escapes_it() {
    let input = client(at(1_300_819_380))
        .claim("s", "a\"b\\c/d\u{8}\t\n\u{c}\r\u{1}\u{1f} é😀\u{7f}")
        .signing_input(Algorithm::HmacSha256)
        .unwrap();
    let (_, claims) = input.split_once('.').unwrap();
    let written = String::from_utf8(URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap();
    assert!(
        written.ends_with(",\"s\":\"a\\\"b\\\\c/d\\b\\t\\n\\f\\r\\u0001\\u001f é😀\u{7f}\"}"),
        "{written}"
    );
}

#[test]
fn a_shared_secret_signs_what_hmac_signs() {
    let key = Jwk::read(SHARED.as_bytes()).unwrap();
    let signed = now(client(at(1_300_819_380)).sign(
        &RustCrypto::new(FakeRandom::seeded(7)),
        Algorithm::HmacSha256,
        key.signing().unwrap(),
    ))
    .unwrap();
    // The signing input, and its HMAC as Python's `hmac` makes it.
    assert_eq!(
        *signed.expose(),
        ["eyJ", "hbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJhcHAiLCJzdWIiOiJhcHAiLCJhdWQiOiJodHRwczovL3NlcnZlci5leGFtcGxlLmNvbS90b2tlbiIsImlhdCI6MTMwMDgxOTM4MCwiZXhwIjoxMzAwODE5NjgwLCJqdGkiOiJpZC0xIn0.KHbzH3ydzQvsD-jw4fFNMp2Dy0DZfKMnNEblkl5j7nI"]
            .concat()
    );
    assert!(!format!("{signed:?}").contains("eyJ"));
}

#[test]
fn a_signer_that_does_not_sign_says_why() {
    let key = Jwk::read(ED25519.as_bytes()).unwrap();
    let error = now(client(at(0)).sign(
        &RustCrypto::new(FakeRandom::seeded(7)),
        Algorithm::HmacSha256,
        key.signing().unwrap(),
    ))
    .unwrap_err();
    assert_eq!(error.reason(), Reason::Unsigned);
    assert!(matches!(error.crypto(), Some(CryptoError::WrongKey { .. })));
    let refused = now(
        Assertion::new("", "app", "aud", at(0), Duration::ZERO).sign(
            &RustCrypto::new(FakeRandom::seeded(7)),
            Algorithm::Ed25519,
            key.signing().unwrap(),
        ),
    )
    .unwrap_err();
    assert_eq!(refused.reason(), Reason::Setting);
}

#[test]
fn an_assertion_that_cannot_be_written_is_refused() {
    let refused = [
        Assertion::new("", "s", "a", at(0), Duration::ZERO),
        Assertion::new("i", "", "a", at(0), Duration::ZERO),
        Assertion::new("i", "s", "", at(0), Duration::ZERO),
        Assertion::new("i", "s", "a", at(0), Duration::ZERO).claim("exp", "1"),
        Assertion::new("i", "s", "a", at(0), Duration::ZERO).claim("jti", "1"),
        Assertion::new("i", "s", "a", at(0), Duration::ZERO)
            .claim("scope", "a")
            .claim("scope", "b"),
        Assertion::new("i", "s", "a", Timestamp::MAX, Duration::from_secs(1)),
        Assertion::new("i", "s", "a", at(0), Duration::from_secs(u64::MAX)),
    ];
    for assertion in refused {
        assert_eq!(
            assertion.signing_input(Algorithm::Ed25519),
            Err(Error::new(Reason::Setting)),
            "{assertion:?}"
        );
    }
    assert!(
        Assertion::new("i", "s", "a", at(0), Duration::ZERO)
            .claim("other", "1")
            .claim("another", "2")
            .signing_input(Algorithm::Ed25519)
            .is_ok()
    );
}

/// An assertion is issued at the whole second its moment is in, rounded
/// down, so that half a second before 1970 is in the last second before it,
/// as every other time written in whole seconds counts it.
#[test]
fn an_assertion_counts_its_seconds_down_before_1970_too() {
    for (second, nanosecond, issued) in [
        (-1, -500_000_000, -2),
        (0, -500_000_000, -1),
        (-1, 0, -1),
        (0, 500_000_000, 0),
    ] {
        let at = Timestamp::new(second, nanosecond).unwrap();
        let input = client(at).signing_input(Algorithm::HmacSha256).unwrap();
        let (_, claims) = input.split_once('.').unwrap();
        let claims = decoded(claims);
        assert_eq!(claims["iat"], json!(issued), "{at}");
        assert_eq!(claims["exp"], json!(issued + 300), "{at}");
    }
}

#[test]
fn the_claims_are_written_in_the_order_a_caller_names() {
    let assertion = Assertion::new(
        "robot@project.iam.example.com",
        "releases@example.org",
        "https://oauth2.example.com/token",
        at(1_000),
        Duration::from_secs(3600),
    )
    .claim("scope", "mail.send");
    let written = |assertion: &Assertion| {
        let input = assertion.signing_input(Algorithm::RsaPkcs1Sha256).unwrap();
        let (_, claims) = input.split_once('.').unwrap();
        String::from_utf8(URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap()
    };
    assert_eq!(
        written(
            &assertion
                .clone()
                .order(&["iss", "scope", "aud", "exp", "iat", "sub"])
        ),
        r#"{"iss":"robot@project.iam.example.com","scope":"mail.send","aud":"https://oauth2.example.com/token","exp":4600,"iat":1000,"sub":"releases@example.org"}"#
    );
    // What the order does not name follows it as it was, and a name it
    // does not write is passed over.
    assert_eq!(
        written(&assertion.clone().order(&["scope", "jti", "exp"])),
        r#"{"scope":"mail.send","exp":4600,"iss":"robot@project.iam.example.com","sub":"releases@example.org","aud":"https://oauth2.example.com/token","iat":1000}"#
    );
    assert_eq!(
        assertion
            .order(&["iss", "sub", "iss"])
            .signing_input(Algorithm::RsaPkcs1Sha256),
        Err(Error::new(Reason::Setting))
    );
}
