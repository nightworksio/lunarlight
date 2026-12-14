use http::StatusCode;
use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_moth::App;
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use lunarlight_token::{Mint, Signing};

use super::*;
use crate::testing::{Ports, headers, run};

/// The key every token here is signed with.
fn key() -> SharedKey {
    SharedKey::new(Secret::named("API_KEY", vec![7; 32])).unwrap()
}

fn bearers() -> Bearers {
    Bearers::new(Keys::new().hmac("api-1", key()).unwrap(), "api")
}

fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(9))
}

/// A token of `purpose` for `subject`, lasting an hour from the clock's
/// time, signed under `id`.
fn minted(ports: &Ports, id: &str, purpose: &str, subject: &str) -> String {
    let signing = Signing::hmac(id, key()).unwrap();
    let mint = Mint::new(purpose, Duration::from_secs(3600)).subject(subject);
    let minted = run(signing.mint(&crypto(), &ports.random, &ports.clock, &mint)).unwrap();
    minted.token().expose().to_owned()
}

fn checked(ports: &Ports, authorization: &str) -> Result<Bearer, AuthRefusal> {
    let headers = headers(&[("authorization", authorization)]);
    run(bearers().check(&crypto(), &ports.clock, &headers))
}

#[test]
fn a_token_made_for_the_purpose_is_taken() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let bearer = checked(&ports, &format!("Bearer {token}")).unwrap();
    assert_eq!(bearer.subject(), Some("account-7"));
    assert_eq!(bearer.claims().purpose(), "api");
    // The scheme is matched whatever its case.
    assert_eq!(checked(&ports, &format!("bearer {token}")), Ok(bearer));
}

#[test]
fn a_request_with_no_bearer_token_is_asked_for_one() {
    let ports = Ports::seeded(1);
    let none = run(bearers().check(&crypto(), &ports.clock, &HeaderMap::new()));
    assert_eq!(none, Err(AuthRefusal::NoBearer));
    assert_eq!(
        checked(&ports, "Basic YWxhZGRpbjpvcGVuc2VzYW1l"),
        Err(AuthRefusal::NoBearer)
    );
}

#[test]
fn a_token_that_is_refused_is_refused_by_its_kind() {
    let ports = Ports::seeded(1);
    let refused = |reason| Err(AuthRefusal::Bearer { reason });
    let other_purpose = minted(&ports, "api-1", "magic-link", "account-7");
    let other_purpose = format!("Bearer {other_purpose}");
    assert_eq!(checked(&ports, &other_purpose), refused(Kind::WrongPurpose));
    let other_key = minted(&ports, "api-2", "api", "account-7");
    assert_eq!(
        checked(&ports, &format!("Bearer {other_key}")),
        refused(Kind::UnknownKey)
    );
    assert_eq!(checked(&ports, "Bearer abc"), refused(Kind::Malformed));
    let token = minted(&ports, "api-1", "api", "account-7");
    let tampered = format!("Bearer {token}x");
    assert!(checked(&ports, &tampered).is_err());
    ports.later(LEEWAY.as_secs().saturating_add(3600));
    assert_eq!(
        checked(&ports, &format!("Bearer {token}")),
        refused(Kind::Expired)
    );
}

#[test]
fn an_authorization_that_cannot_be_read_or_is_there_twice_is_malformed() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let malformed = Err(AuthRefusal::Bearer {
        reason: Kind::Malformed,
    });
    let bearer = format!("Bearer {token}");
    let twice = headers(&[
        ("authorization", bearer.as_str()),
        ("authorization", bearer.as_str()),
    ]);
    assert_eq!(
        run(bearers().check(&crypto(), &ports.clock, &twice)),
        malformed
    );
    assert_eq!(
        checked(&ports, "Bearer"),
        malformed,
        "the scheme with no token"
    );
    assert_eq!(checked(&ports, "Bearer realm=\"api\""), malformed);
    assert_eq!(checked(&ports, "Bearer a b"), malformed);
}

#[test]
fn the_leeway_is_the_applications_to_set() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let bearer = format!("Bearer {token}");
    let headers = headers(&[("authorization", bearer.as_str())]);
    ports.later(3600);
    let strict = bearers().leeway(Duration::ZERO);
    assert_eq!(
        run(strict.check(&crypto(), &ports.clock, &headers)),
        Err(AuthRefusal::Bearer {
            reason: Kind::Expired
        })
    );
    assert!(run(bearers().check(&crypto(), &ports.clock, &headers)).is_ok());
}

#[test]
fn a_purpose_no_token_carries_is_the_applications_fault() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let bearer = format!("Bearer {token}");
    let headers = headers(&[("authorization", bearer.as_str())]);
    let keys = Keys::new().hmac("api-1", key()).unwrap();
    assert_eq!(
        run(Bearers::new(keys, "").check(&crypto(), &ports.clock, &headers)),
        Err(AuthRefusal::Setting {
            what: "bearer token's keys"
        })
    );
}

#[test]
fn a_handler_takes_the_bearer_a_request_was_admitted_with() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let app = App::new(())
        .get("/me", |bearer: Bearer| async move {
            bearer.subject().unwrap_or_default().to_owned()
        })
        .unwrap();
    let asked = |authorization: Option<&str>| {
        let mut request = http::Request::get("https://api.notes.example/me")
            .body(Vec::<u8>::new())
            .unwrap();
        if let Some(authorization) = authorization {
            *request.headers_mut() = headers(&[("authorization", authorization)]);
        }
        run(bearers().admit(&crypto(), &ports.clock, &mut request));
        run(app.answer(request))
    };
    let bearer = format!("Bearer {token}");
    let admitted = asked(Some(bearer.as_str()));
    assert_eq!(admitted.status(), StatusCode::OK);
    assert_eq!(admitted.body(), b"account-7");
    let none = asked(None);
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(none.headers()[http::header::WWW_AUTHENTICATE], "Bearer");
    let refused = asked(Some("Bearer abc"));
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        refused.headers()[http::header::WWW_AUTHENTICATE],
        "Bearer error=\"invalid_token\""
    );
}
