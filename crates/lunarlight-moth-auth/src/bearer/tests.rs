use http::StatusCode;
use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_moth::App;

use crate::AppAuth;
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
        .bearers(bearers(), crypto(), ports.clock.clone())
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
        run(app.answer(request))
    };
    let bearer = format!("Bearer {token}");
    let admitted = asked(Some(bearer.as_str()));
    assert_eq!(admitted.status(), StatusCode::OK);
    assert_eq!(admitted.body(), b"account-7");
    let none = asked(None);
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(none.headers()[http::header::WWW_AUTHENTICATE], "Bearer");
    let invalid = "Bearer error=\"invalid_token\"";
    let refused = asked(Some("Bearer abc"));
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refused.headers()[http::header::WWW_AUTHENTICATE], invalid);
    let other_key = minted(&ports, "api-2", "api", "account-7");
    let wrong = asked(Some(format!("Bearer {other_key}").as_str()));
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.headers()[http::header::WWW_AUTHENTICATE], invalid);
    ports.later(LEEWAY.as_secs().saturating_add(3600));
    let expired = asked(Some(bearer.as_str()));
    assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(expired.headers()[http::header::WWW_AUTHENTICATE], invalid);
}

#[test]
fn a_bearer_of_an_application_that_admits_none_is_its_setting_s_fault() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let app = App::new(()).get("/me", |_: Bearer| async {}).unwrap();
    let request = http::Request::get("https://api.notes.example/me")
        .header("authorization", format!("Bearer {token}"))
        .body(Vec::<u8>::new())
        .unwrap();
    let answered = run(app.answer(request));
    assert_eq!(answered.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        !answered
            .headers()
            .contains_key(http::header::WWW_AUTHENTICATE)
    );
    assert_eq!(
        Bearer::admitted(&http::Extensions::new()),
        Err(AuthRefusal::Setting {
            what: "admission of bearer tokens"
        })
    );
}

#[test]
fn a_bearer_is_read_from_the_extensions_of_a_request_admitted_past_the_router() {
    let ports = Ports::seeded(1);
    let token = minted(&ports, "api-1", "api", "account-7");
    let (mut head, ()) = http::Request::get("https://api.notes.example/socket")
        .header("authorization", format!("Bearer {token}"))
        .body(())
        .unwrap()
        .into_parts();
    run(bearers().admit(&crypto(), &ports.clock, &mut head));
    let bearer = Bearer::admitted(&head.extensions).unwrap();
    assert_eq!(bearer.subject(), Some("account-7"));
    let (mut bare, ()) = http::Request::get("https://api.notes.example/socket")
        .body(())
        .unwrap()
        .into_parts();
    run(bearers().admit(&crypto(), &ports.clock, &mut bare));
    assert_eq!(
        Bearer::admitted(&bare.extensions),
        Err(AuthRefusal::NoBearer)
    );
}
