use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::FakeRandom;
use lunarlight_token::{Mint, Signing};

use super::*;
use crate::testing::{Ports, headers, key, run};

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

fn checked(ports: &Ports, authorization: &str) -> Result<Bearer, SignInRefusal> {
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
    assert_eq!(none, Err(SignInRefusal::NoBearer));
    assert_eq!(
        checked(&ports, "Basic YWxhZGRpbjpvcGVuc2VzYW1l"),
        Err(SignInRefusal::NoBearer)
    );
}

#[test]
fn a_token_that_is_refused_is_refused_by_its_kind() {
    let ports = Ports::seeded(1);
    let refused = |reason| Err(SignInRefusal::Bearer { reason });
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
    let malformed = Err(SignInRefusal::Bearer {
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
        Err(SignInRefusal::Bearer {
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
        Err(SignInRefusal::Setting {
            what: "bearer token's keys"
        })
    );
}

/// What `bearers` answer a request whose token says that `issuer` made it
/// for `audience`, each where it is given.
fn named(
    bearers: &Bearers,
    issuer: Option<&str>,
    audience: Option<&str>,
) -> Result<(), SignInRefusal> {
    let ports = Ports::seeded(1);
    let signing = Signing::hmac("api-1", key()).unwrap();
    let mut mint = Mint::new("api", Duration::from_hours(1)).subject("account-7");
    if let Some(issuer) = issuer {
        mint = mint.issuer(issuer);
    }
    if let Some(audience) = audience {
        mint = mint.audience(audience);
    }
    let minted = run(signing.mint(&crypto(), &ports.random, &ports.clock, &mint)).unwrap();
    let bearer = format!("Bearer {}", minted.token().expose());
    let headers = headers(&[("authorization", bearer.as_str())]);
    run(bearers.check(&crypto(), &ports.clock, &headers)).map(|_| ())
}

#[test]
fn a_token_is_for_the_audience_the_application_names_and_for_no_other() {
    let wrong = Err(SignInRefusal::Bearer {
        reason: Kind::WrongAudience,
    });
    let (notes, mail) = (Some("https://notes.example"), Some("https://mail.example"));
    let ours = bearers().audience("https://notes.example").unwrap();
    assert_eq!(named(&ours, None, notes), Ok(()));
    assert_eq!(named(&ours, None, mail), wrong);
    assert_eq!(named(&ours, None, None), wrong);
    // An application that names none is nobody's audience.
    assert_eq!(named(&bearers(), None, notes), wrong);
    assert_eq!(named(&bearers(), None, None), Ok(()));
}

#[test]
fn a_token_is_of_the_issuer_the_application_names_and_of_no_other() {
    let wrong = Err(SignInRefusal::Bearer {
        reason: Kind::WrongIssuer,
    });
    let ours = bearers().issuer("https://id.example").unwrap();
    assert_eq!(named(&ours, Some("https://id.example"), None), Ok(()));
    assert_eq!(named(&ours, Some("https://eve.example"), None), wrong);
    assert_eq!(named(&ours, None, None), wrong);
    assert_eq!(named(&bearers(), Some("https://eve.example"), None), Ok(()));
    // Each is asked for beside the other.
    let both = ours.audience("https://notes.example").unwrap();
    let (issuer, audience) = (Some("https://id.example"), Some("https://notes.example"));
    assert_eq!(named(&both, issuer, audience), Ok(()));
    assert!(named(&both, issuer, None).is_err());
    assert!(named(&both, None, audience).is_err());
}

#[test]
fn an_issuer_and_an_audience_no_token_names_are_refused_as_they_are_set() {
    let long = "a".repeat(MOST_SUBJECT_BYTES);
    assert!(bearers().issuer(&long).is_ok());
    assert!(bearers().audience(&long).is_ok());
    for name in [String::new(), format!("{long}a")] {
        let what = "bearer token's issuer";
        let refused = bearers().issuer(&name).unwrap_err();
        assert_eq!(refused, SignInRefusal::Setting { what });
        let what = "bearer token's audience";
        let refused = bearers().audience(&name).unwrap_err();
        assert_eq!(refused, SignInRefusal::Setting { what });
    }
}
