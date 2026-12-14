use std::future::{Future, ready};
use std::sync::Mutex;

use lunarlight_crypto::{PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::{FakeClock, FakeRandom, answered};
use serde_json::json;

use super::*;
use crate::seen::SeenError;

const ISSUER: &str = "https://token.actions.example";
const AUDIENCE: &str = "https://hooks.example";
const NOW: i64 = 1_800_000_000;

/// A key made from a seed for these tests alone, so that a token can be
/// signed here without a private key written down.
struct KeyPair {
    private: PrivateKey,
    public: Vec<u8>,
}

impl KeyPair {
    /// The key whose seed is 32 times `byte`, in the PKCS#8 of RFC 8410.
    fn from_seed(byte: u8) -> Self {
        let mut der = vec![
            0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20,
        ];
        der.extend([byte; 32]);
        let private = PrivateKey::from_pkcs8(Secret::new(der)).unwrap();
        let public = match signer().public_half(&private).unwrap().material() {
            lunarlight_crypto::Material::Ed25519(key) => key.to_vec(),
            _ => unreachable!("the key is an Ed25519 key"),
        };
        Self { private, public }
    }
}

fn signer() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

fn pair() -> KeyPair {
    KeyPair::from_seed(7)
}

fn part(value: &Value) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).unwrap())
}

fn signed_by(pair: &KeyPair, head: &Value, claims: &Value) -> String {
    let signed = format!("{}.{}", part(head), part(claims));
    let signature = signer()
        .signed(
            lunarlight_crypto::Algorithm::Ed25519,
            SigningKey::Private(&pair.private),
            signed.as_bytes(),
        )
        .unwrap();
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
}

fn signed(claims: &Value) -> String {
    signed_by(&pair(), &json!({ "alg": "EdDSA", "kid": "one" }), claims)
}

fn key(pair: &KeyPair) -> Value {
    json!({ "kty": "OKP", "crv": "Ed25519", "x": URL_SAFE_NO_PAD.encode(&pair.public), "kid": "one" })
}

fn keys(listed: &[Value]) -> JwkSet {
    JwkSet::read(json!({ "keys": listed }).to_string().as_bytes()).unwrap()
}

fn claims() -> Value {
    json!({
        "iss": ISSUER,
        "sub": "repo:org/plugin:ref:refs/heads/main",
        "aud": AUDIENCE,
        "exp": NOW + 300,
        "iat": NOW - 10,
        "nbf": NOW - 10,
        "repository": "org/plugin",
        "repository_id": 42,
        "ref_protected": true,
        "steps": ["a"],
        "ratio": 1.5,
    })
}

fn with(changes: &Value) -> Value {
    let mut claims = claims();
    for (name, value) in changes.as_object().unwrap() {
        if value.is_null() {
            claims.as_object_mut().unwrap().remove(name);
        } else {
            claims[name] = value.clone();
        }
    }
    claims
}

fn rules() -> Rules {
    Rules::new(ISSUER, AUDIENCE)
}

fn clock() -> FakeClock {
    FakeClock::at(Timestamp::from_second(NOW).unwrap())
}

/// The pure implementation of the ports, taking RSA keys from the size every
/// implementation takes them.
fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(crate::openid::FEWEST_RSA_BITS)
}

/// `token`, checked against `rules` with `keys`, through [`verifier`], which
/// answers at once.
fn checking(rules: &Rules, token: &str, keys: &JwkSet) -> Result<IdToken, Refused> {
    answered(rules.check(&verifier(), token, keys, &clock())).unwrap()
}

fn checked(rules: &Rules, token: &str) -> Result<IdToken, Refused> {
    checking(rules, token, &keys(&[key(&pair())]))
}

fn refused(rules: &Rules, claims: &Value) -> Option<Refused> {
    checked(rules, &signed(claims)).err()
}

fn malformed() -> Refused {
    Refused::Malformed {
        what: "id_token".to_owned(),
    }
}

#[test]
fn a_token_its_issuer_signed_is_taken_with_what_it_says() {
    let token = signed(&claims());
    let accepted = checked(&rules(), &token).unwrap();
    assert_eq!(accepted.issuer(), ISSUER);
    assert_eq!(
        accepted.subject(),
        Some("repo:org/plugin:ref:refs/heads/main")
    );
    assert_eq!(accepted.claim("repository").as_deref(), Some("org/plugin"));
    assert_eq!(accepted.claim("repository_id").as_deref(), Some("42"));
    assert_eq!(accepted.claim("ref_protected").as_deref(), Some("true"));
    assert_eq!(accepted.claim("steps"), None);
    assert_eq!(accepted.claim("ratio"), None);
    assert_eq!(accepted.claim("absent"), None);
    let verified = accepted.verified();
    assert_eq!(verified.proof(), ProofKind::Presented);
    let signed = token.rsplit_once('.').unwrap().0;
    let digest = lunarlight_crypto::Digest::of(signed).hex();
    assert_eq!(verified.id(), Some(format!("openid:{digest}").as_str()));
    assert_eq!(
        verified.until,
        Some(Timestamp::from_second(NOW + 300 + 60).unwrap())
    );
}

#[test]
fn nothing_the_token_says_of_whom_is_shown() {
    let accepted = checked(&rules(), &signed(&claims())).unwrap();
    let shown = format!("{accepted:?}");
    assert!(shown.contains(ISSUER), "{shown}");
    assert!(shown.contains("[REDACTED]"), "{shown}");
    for said in ["org/plugin", "refs/heads", "repo:"] {
        assert!(!shown.contains(said), "{shown}");
    }
    let rules = rules().nonce(Secret::new("n-0S6_WzA2Mj".to_owned()));
    let shown = format!("{rules:?}");
    assert!(!shown.contains("n-0S6_WzA2Mj"), "{shown}");
}

#[test]
fn a_token_not_in_its_form_is_malformed() {
    let head = part(&json!({ "alg": "EdDSA", "kid": "one" }));
    let body = part(&claims());
    let token = signed(&claims());
    let signature = token.rsplit_once('.').unwrap().1;
    for text in [
        String::new(),
        "plain".to_owned(),
        format!("{head}.{body}"),
        format!("{head}.{body}.{signature}.{signature}"),
        format!("{head}.{body}.{signature}."),
        format!("!!.{body}.{signature}"),
        format!("{head}.!!.{signature}"),
        format!("{}.{body}.{signature}", URL_SAFE_NO_PAD.encode(b"not json")),
        format!("{}.{body}.{signature}", part(&json!(["alg", "EdDSA"]))),
        format!("{head}.{}.{signature}", part(&json!("claims"))),
        format!("{head}.{body}.!!"),
        format!("{head}.{body}.{signature}="),
    ] {
        assert_eq!(checked(&rules(), &text).err(), Some(malformed()), "{text}");
    }
}

#[test]
fn a_token_is_read_up_to_its_most_bytes() {
    // The algorithm is judged before the signature is checked, so a token of
    // any length that names none is refused for that, where it is read.
    let token = |fill: usize, signature: &str| {
        let head = json!({ "alg": "none", "fill": "a".repeat(fill) });
        format!("{}.{}.{signature}", part(&head), part(&json!({})))
    };
    let longest = (MOST * 3 / 4 - 64..MOST)
        .flat_map(|fill| ["", "AA", "AAA"].map(|signature| token(fill, signature)))
        .find(|token| token.len() == MOST)
        .unwrap();
    assert_eq!(checked(&rules(), &longest).err(), Some(Refused::Algorithm));
    let longer = format!("{longest}A");
    assert_eq!(checked(&rules(), &longer).err(), Some(malformed()));
    // A signature longer than any algorithm makes is no signature, told once the key is found.
    let head = json!({ "alg": "EdDSA", "kid": "one" });
    let signed = format!("{}.{}", part(&head), part(&claims()));
    let long = format!("{signed}.{}", URL_SAFE_NO_PAD.encode([7; 1025]));
    assert_eq!(checked(&rules(), &long).err(), Some(malformed()));
}

#[test]
fn a_token_chooses_no_algorithm_that_is_not_accepted() {
    let refused =
        |head: &Value, rules: &Rules| checked(rules, &signed_by(&pair(), head, &claims())).err();
    for head in [
        json!({ "alg": "none", "kid": "one" }),
        json!({ "alg": "HS256", "kid": "one" }),
        json!({ "alg": "ES512", "kid": "one" }),
        json!({ "alg": "eddsa", "kid": "one" }),
        json!({ "kid": "one" }),
        json!({ "alg": 1, "kid": "one" }),
    ] {
        assert_eq!(refused(&head, &rules()), Some(Refused::Algorithm), "{head}");
    }
    // An extension is told for itself, whatever the algorithm.
    for head in [
        json!({ "alg": "EdDSA", "kid": "one", "crit": ["exp"] }),
        json!({ "alg": "none", "kid": "one", "crit": [] }),
    ] {
        assert_eq!(refused(&head, &rules()), Some(Refused::Critical), "{head}");
    }
    // An algorithm that is accepted still needs a key that fits it.
    let head = json!({ "alg": "ES256", "kid": "one" });
    assert_eq!(refused(&head, &rules()), Some(Refused::UnfitKey));
    let head = json!({ "alg": "EdDSA", "kid": "one" });
    let narrowed = rules().algorithms(&[Algorithm::RsaPkcs1Sha256]);
    assert_eq!(refused(&head, &narrowed), Some(Refused::Algorithm));
    assert_eq!(
        refused(&head, &rules().algorithms(&[Algorithm::Ed25519])),
        None
    );
    // A shared secret signs no token, whatever the rules say.
    let shared = json!({ "alg": "HS256", "kid": "one" });
    let anyone = rules().algorithms(&[Algorithm::HmacSha256, Algorithm::Ed25519]);
    assert_eq!(refused(&shared, &anyone), Some(Refused::Algorithm));
    // Rules that name one cannot be read, and let no token through, nor
    // past the screen.
    let head = json!({ "alg": "EdDSA", "kid": "one" });
    assert_eq!(refused(&head, &anyone), Some(Refused::Algorithm));
    let token = signed_by(&pair(), &head, &claims());
    assert_eq!(
        anyone.screen(&token, &clock()).unwrap_err(),
        Refused::Algorithm
    );
    assert!(
        rules()
            .algorithms(&[Algorithm::Ed25519])
            .screen(&token, &clock())
            .is_ok()
    );
}

#[test]
fn every_asymmetric_algorithm_jws_names_is_taken_and_ed25519_by_either_of_its_names() {
    assert_eq!(
        ALGORITHMS.map(Algorithm::jws),
        [
            "RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256", "ES384", "EdDSA"
        ]
        .map(Some)
    );
    // RFC 9864 names the algorithm by its curve.
    let curved = signed_by(
        &pair(),
        &json!({ "alg": "Ed25519", "kid": "one" }),
        &claims(),
    );
    assert!(checked(&rules(), &curved).is_ok());
}

#[test]
fn a_key_is_the_one_the_token_names_or_else_the_only_one() {
    let other = KeyPair::from_seed(8);
    let mut second = key(&other);
    second["kid"] = json!("two");
    let token = signed(&claims());
    let check = |listed: &[Value], token: &str| checking(&rules(), token, &keys(listed)).err();
    assert_eq!(check(&[second.clone(), key(&pair())], &token), None);
    assert_eq!(check(&[second.clone()], &token), Some(Refused::UnknownKey));
    let unnamed = signed_by(&pair(), &json!({ "alg": "EdDSA" }), &claims());
    assert_eq!(check(&[key(&pair())], &unnamed), None);
    assert_eq!(
        check(&[key(&pair()), second.clone()], &unnamed),
        Some(Refused::UnknownKey)
    );
    assert_eq!(check(&[], &unnamed), Some(Refused::UnknownKey));
    // A key is named by text alone, and a token that names one otherwise is
    // not in its form.
    let numbered = signed_by(&pair(), &json!({ "alg": "EdDSA", "kid": 1 }), &claims());
    assert_eq!(check(&[key(&pair())], &numbered), Some(malformed()));
    assert_eq!(check(&[second], &unnamed), Some(Refused::WrongSignature));
}

#[test]
fn a_key_is_of_the_type_the_algorithm_is_checked_with() {
    let token = signed(&claims());
    let check = |changes: &Value| {
        let mut key = key(&pair());
        for (name, value) in changes.as_object().unwrap() {
            key[name] = value.clone();
        }
        checking(&rules(), &token, &keys(&[key])).err()
    };
    for changes in [json!({ "alg": "RS256" }), json!({ "use": "enc" })] {
        assert_eq!(check(&changes), Some(Refused::UnfitKey), "{changes}");
    }
    // A key that is not read is passed over, and a token that names it
    // names one that cannot be used.
    for changes in [
        json!({ "kty": "RSA" }),
        json!({ "kty": "EC" }),
        json!({ "crv": "X25519" }),
        json!({ "crv": "Ed448" }),
    ] {
        assert_eq!(check(&changes), Some(Refused::UnusableKey), "{changes}");
    }
    assert_eq!(check(&json!({ "alg": "EdDSA", "use": "sig" })), None);
    for changes in [
        json!({ "x": "AAAA" }),
        json!({ "x": "!!" }),
        json!({ "x": 1 }),
        json!({ "x": URL_SAFE_NO_PAD.encode([1; 33]) }),
    ] {
        assert_eq!(check(&changes), Some(Refused::UnusableKey), "{changes}");
    }
    let mut unkeyed = key(&pair());
    unkeyed.as_object_mut().unwrap().remove("x");
    assert_eq!(
        checking(&rules(), &token, &keys(&[unkeyed])).err(),
        Some(Refused::UnusableKey)
    );
}

#[test]
fn an_rsa_key_is_read_for_rs256_and_one_too_short_is_refused() {
    let head = json!({ "alg": "RS256", "kid": "one" });
    let token = signed_by(&pair(), &head, &claims());
    let rsa = |n: &[u8]| json!({ "kty": "RSA", "kid": "one", "n": URL_SAFE_NO_PAD.encode(n), "e": "AQAB" });
    let check = |key: Value| checking(&rules(), &token, &keys(&[key])).err();
    assert_eq!(check(rsa(&[0xC5; 255])), Some(Refused::UnusableKey));
    // An Ed25519 signature is no RSA one, whatever the key.
    assert_eq!(check(rsa(&[0xC5; 256])), Some(Refused::WrongSignature));
    assert_eq!(check(key(&pair())), Some(Refused::UnfitKey));
    // A modulus of 256 bytes whose first is 1 has the fewest bits taken.
    let mut fewest = [0xC5; 256];
    fewest[0] = 1;
    assert_eq!(check(rsa(&fewest)), Some(Refused::WrongSignature));
    // A verifier that takes RSA keys from more bits refuses it, and the key
    // is one that cannot be used there.
    let (stricter, keys, clock) = (RustCrypto::verifying(), keys(&[rsa(&fewest)]), clock());
    let refused = answered(rules().check(&stricter, &token, &keys, &clock)).unwrap();
    assert_eq!(refused.err(), Some(Refused::UnusableKey));
}

#[test]
fn the_rules_may_take_rsa_keys_from_more_bits_and_never_from_fewer() {
    let head = json!({ "alg": "RS256", "kid": "one" });
    let token = signed_by(&pair(), &head, &claims());
    let rsa = |n: &[u8]| json!({ "kty": "RSA", "kid": "one", "n": URL_SAFE_NO_PAD.encode(n), "e": "AQAB" });
    let check = |rules: &Rules, key: Value| checking(rules, &token, &keys(&[key])).err();
    let mut fewest = [0xC5; 256];
    fewest[0] = 1;
    let longer = [0xC5; 384];
    let stricter = rules().fewest_rsa_bits(3072);
    // Above the floor every implementation keeps and below the rules', a
    // key is one the rules do not take for this; below the floor, it is
    // one nobody takes.
    assert_eq!(check(&stricter, rsa(&fewest)), Some(Refused::UnfitKey));
    assert_eq!(
        check(&stricter, rsa(&[0xC5; 255])),
        Some(Refused::UnusableKey)
    );
    assert_eq!(
        check(&stricter, rsa(&longer)),
        Some(Refused::WrongSignature)
    );
    // It only rises: asking for fewer bits leaves those already asked for.
    let lowered = rules().fewest_rsa_bits(3072).fewest_rsa_bits(1024);
    assert_eq!(check(&lowered, rsa(&fewest)), Some(Refused::UnfitKey));
    let low = rules().fewest_rsa_bits(1024);
    assert_eq!(check(&low, rsa(&[0xC5; 255])), Some(Refused::UnusableKey));
    assert_eq!(check(&low, rsa(&fewest)), Some(Refused::WrongSignature));
    // An Ed25519 key is no RSA key, and is not measured.
    assert_eq!(refused(&stricter, &claims()), None);
}

#[test]
fn a_screen_refuses_with_no_key_what_the_check_would_refuse() {
    let clock = clock();
    let token = signed(&claims());
    let screening = rules();
    let screened = screening.screen(&token, &clock).unwrap();
    assert_eq!(screened.issuer(), ISSUER);
    assert_eq!(screened.key_id(), Some("one"));
    let accepted = answered(screened.check(&verifier(), &keys(&[key(&pair())]), &clock))
        .unwrap()
        .unwrap();
    assert_eq!(
        accepted.subject(),
        Some("repo:org/plugin:ref:refs/heads/main")
    );
    let shown = format!("{screened:?}");
    assert!(
        shown.contains(ISSUER) && !shown.contains(&token[..20]),
        "{shown}"
    );
    // A token signed by nobody is refused by what it says, before any key.
    let forged = |changes: &Value| {
        let head = json!({ "alg": "EdDSA", "kid": "one" });
        format!("{}.{}.AAAA", part(&head), part(&with(changes)))
    };
    for (changes, expected) in [
        (
            json!({ "iss": "https://other.example" }),
            Refused::WrongIssuer,
        ),
        (
            json!({ "aud": "https://other.example" }),
            Refused::WrongAudience,
        ),
        (
            json!({ "exp": NOW - 600 }),
            Refused::OutsideTolerance {
                timing: Timing::Expired,
            },
        ),
    ] {
        let token = forged(&changes);
        assert_eq!(
            rules().screen(&token, &clock).err(),
            Some(expected),
            "{changes}"
        );
    }
    let unnamed = format!(
        "{}.{}.AAAA",
        part(&json!({ "alg": "EdDSA" })),
        part(&claims())
    );
    assert_eq!(rules().screen(&unnamed, &clock).unwrap().key_id(), None);
    for (head, expected) in [
        (json!({ "alg": "HS256" }), Refused::Algorithm),
        (json!({ "alg": "EdDSA", "crit": [] }), Refused::Critical),
    ] {
        let token = format!("{}.{}.AAAA", part(&head), part(&claims()));
        assert_eq!(
            rules().screen(&token, &clock).err(),
            Some(expected),
            "{head}"
        );
    }
    assert_eq!(rules().screen("a.b", &clock).err(), Some(malformed()));
    // What the screen does not ask, the check does: the nonce, how long ago
    // the user signed in, the claims' patterns, and the signature first.
    let policy = rules()
        .nonce(Secret::new("n".to_owned()))
        .max_age(Duration::from_secs(1))
        .claim("repository", "other/*");
    let token = forged(&json!({}));
    let screened = policy.screen(&token, &clock).unwrap();
    let keys = keys(&[key(&pair())]);
    let answer = answered(screened.check(&verifier(), &keys, &clock)).unwrap();
    assert_eq!(answer.err(), Some(Refused::WrongSignature));
    let signed = signed(&claims());
    let screened = policy.screen(&signed, &clock).unwrap();
    let answer = answered(screened.check(&verifier(), &keys, &clock)).unwrap();
    assert_eq!(answer.err(), Some(Refused::StaleSignIn));
}

#[test]
fn a_signature_that_does_not_hold_is_wrong() {
    let token = signed(&claims());
    let (signed, signature) = token.rsplit_once('.').unwrap();
    let mut bytes = URL_SAFE_NO_PAD.decode(signature).unwrap();
    bytes[0] ^= 1;
    let altered = format!("{signed}.{}", URL_SAFE_NO_PAD.encode(&bytes));
    let short = format!("{signed}.{}", URL_SAFE_NO_PAD.encode(&bytes[..63]));
    let other = format!(
        "{}.{}.{signature}",
        part(&json!({ "alg": "EdDSA", "kid": "one" })),
        part(&with(&json!({ "sub": "someone else" })))
    );
    for text in [altered, short, other, format!("{signed}.")] {
        assert_eq!(
            checked(&rules(), &text).err(),
            Some(Refused::WrongSignature),
            "{text}"
        );
    }
}

#[test]
fn a_token_of_another_issuer_is_refused() {
    for issuer in [json!("https://evil.example"), json!(null), json!(1)] {
        assert_eq!(
            refused(&rules(), &with(&json!({ "iss": issuer }))),
            Some(Refused::WrongIssuer)
        );
    }
    let other = with(&json!({ "iss": "https://other.example" }));
    assert_eq!(
        refused(&rules().with_issuer("https://other.example"), &other),
        None
    );
}

#[test]
fn a_token_about_nobody_is_no_id_token() {
    for subject in [json!(null), json!(""), json!(42)] {
        assert_eq!(
            refused(&rules(), &with(&json!({ "sub": subject }))),
            Some(malformed())
        );
    }
}

#[test]
fn a_token_is_for_audiences_accepted_here_and_no_other() {
    let second = "https://second.example";
    let both = rules().with_audience(second);
    for (rules, changes, accepted) in [
        (rules(), json!({ "aud": [AUDIENCE] }), true),
        (both.clone(), json!({ "aud": second }), true),
        (rules(), json!({ "aud": null }), false),
        (rules(), json!({ "aud": 1 }), false),
        (rules(), json!({ "aud": [] }), false),
        (rules(), json!({ "aud": [AUDIENCE, 1] }), false),
        (rules(), json!({ "aud": "https://other.example" }), false),
        (
            rules(),
            json!({ "aud": [AUDIENCE, second], "azp": AUDIENCE }),
            false,
        ),
        (
            both.clone(),
            json!({ "aud": [AUDIENCE, second], "azp": AUDIENCE }),
            true,
        ),
        (both.clone(), json!({ "aud": [AUDIENCE, second] }), false),
        (rules(), json!({ "azp": AUDIENCE }), true),
        (rules(), json!({ "azp": second }), false),
        (rules(), json!({ "azp": 1 }), false),
        (rules().party("android"), json!({ "azp": "android" }), true),
        (rules().party("android"), json!({ "azp": AUDIENCE }), false),
        (rules().party("android"), json!({}), false),
        (rules().party("android"), json!({ "azp": 1 }), false),
    ] {
        let answer = refused(&rules, &with(&changes));
        let expected = if accepted {
            None
        } else {
            Some(Refused::WrongAudience)
        };
        assert_eq!(answer, expected, "{changes}");
    }
}

#[test]
fn a_token_holds_from_when_it_is_issued_until_it_expires_give_or_take_the_leeway() {
    use Timing::{Backward, Expired, IssuedAhead, NoExpiry, NoIssue, NotWhole, NotYet, TooLong};
    let long = rules().lifetime(Duration::from_secs(3600));
    let exact = rules().leeway(Duration::ZERO);
    for (rules, changes, timing) in [
        (rules(), json!({ "exp": null }), Some(NoExpiry)),
        (rules(), json!({ "iat": null }), Some(NoIssue)),
        (rules(), json!({ "nbf": null }), None),
        (rules(), json!({ "exp": "1800000300" }), Some(NotWhole)),
        (rules(), json!({ "exp": NOW - 60 }), Some(Expired)),
        (rules(), json!({ "exp": NOW - 59, "iat": NOW - 100 }), None),
        (rules(), json!({ "iat": NOW + 61 }), Some(IssuedAhead)),
        (rules(), json!({ "iat": NOW + 60, "nbf": NOW }), None),
        (rules(), json!({ "nbf": NOW + 61 }), Some(NotYet)),
        (rules(), json!({ "nbf": NOW + 60 }), None),
        (rules(), json!({ "nbf": "now" }), Some(NotWhole)),
        (rules(), json!({ "nbf": 1.5 }), Some(NotWhole)),
        (rules(), json!({ "iat": -1 }), Some(NotWhole)),
        (rules(), json!({ "iat": -0.0 }), None),
        (rules(), json!({ "iat": 0, "nbf": 0 }), None),
        (rules(), json!({ "exp": -1 }), Some(NotWhole)),
        (rules(), json!({ "nbf": -1 }), Some(NotWhole)),
        (rules(), json!({ "iat": 1.8e9 }), None),
        (
            rules(),
            json!({ "exp": NOW + 10, "iat": NOW + 11 }),
            Some(Backward),
        ),
        (rules(), json!({ "exp": NOW + 10, "iat": NOW + 10 }), None),
        (
            long.clone(),
            json!({ "iat": NOW - 10, "exp": NOW + 3590 }),
            None,
        ),
        (
            long,
            json!({ "iat": NOW - 10, "exp": NOW + 3591 }),
            Some(TooLong),
        ),
        (exact.clone(), json!({ "exp": NOW }), Some(Expired)),
        (exact.clone(), json!({ "exp": NOW + 1 }), None),
        (exact.clone(), json!({ "iat": NOW + 1 }), Some(IssuedAhead)),
        (exact, json!({ "nbf": NOW + 1 }), Some(NotYet)),
        // What a token lacks or does not write as a time is told before
        // how its times stand.
        (
            rules(),
            json!({ "exp": NOW - 600, "nbf": "x" }),
            Some(NotWhole),
        ),
        (
            rules(),
            json!({ "exp": NOW - 600, "iat": null }),
            Some(NoIssue),
        ),
        (
            rules(),
            json!({ "exp": NOW - 600, "nbf": NOW + 600 }),
            Some(Expired),
        ),
        (
            rules(),
            json!({ "nbf": NOW + 600, "iat": NOW + 600 }),
            Some(NotYet),
        ),
    ] {
        let answer = refused(&rules, &with(&changes));
        let expected = timing.map(|timing| Refused::OutsideTolerance { timing });
        assert_eq!(answer, expected, "{changes}");
    }
}

#[test]
fn a_bearer_token_need_not_say_whom_it_is_about_or_when_it_was_issued() {
    let bearer = Rules::jwt(ISSUER, AUDIENCE);
    let bare = with(&json!({ "sub": null, "iat": null, "nbf": null }));
    let accepted = checked(&bearer, &signed(&bare)).unwrap();
    assert_eq!(accepted.subject(), None);
    assert_eq!(accepted.issuer(), ISSUER);
    assert_eq!(refused(&rules(), &bare), Some(malformed()));
    for (changes, expected) in [
        (json!({ "sub": "" }), Some(malformed())),
        (json!({ "sub": 7 }), Some(malformed())),
        (json!({ "sub": "svc" }), None),
        (
            json!({ "iat": "then" }),
            Some(Refused::OutsideTolerance {
                timing: Timing::NotWhole,
            }),
        ),
        (
            json!({ "iat": NOW + 61 }),
            Some(Refused::OutsideTolerance {
                timing: Timing::IssuedAhead,
            }),
        ),
        (
            json!({ "exp": null }),
            Some(Refused::OutsideTolerance {
                timing: Timing::NoExpiry,
            }),
        ),
    ] {
        let mut claims = bare.clone();
        for (name, value) in changes.as_object().unwrap() {
            if value.is_null() {
                claims.as_object_mut().unwrap().remove(name);
            } else {
                claims[name] = value.clone();
            }
        }
        assert_eq!(refused(&bearer, &claims), expected, "{changes}");
    }
    // A lifetime is counted from `iat`, so it is asked for once one is
    // stated.
    let bounded = Rules::jwt(ISSUER, AUDIENCE).lifetime(Duration::from_secs(3600));
    assert_eq!(
        refused(&bounded, &bare),
        Some(Refused::OutsideTolerance {
            timing: Timing::NoIssue
        })
    );
    let issued = with(&json!({ "sub": null }));
    assert_eq!(refused(&bounded, &issued), None);
}

#[test]
fn a_token_accepted_past_the_last_instant_is_accepted_as_long_as_there_is_time() {
    let far = with(&json!({ "exp": (1_i64 << 53) - 1 }));
    let accepted = checked(&rules(), &signed(&far)).unwrap();
    assert_eq!(accepted.verified().until, Some(Timestamp::MAX));
    let leeway = rules().leeway(Duration::from_secs(u64::MAX));
    let late = with(&json!({ "exp": NOW - 1_000_000, "iat": NOW - 2_000_000 }));
    assert_eq!(refused(&leeway, &late), None);
}

#[test]
fn a_sign_in_is_accepted_for_as_long_as_its_max_age_and_the_leeway() {
    let recent = rules().max_age(Duration::from_secs(600));
    for (changes, accepted) in [
        (json!({}), false),
        (json!({ "auth_time": "then" }), false),
        (json!({ "auth_time": NOW - 660 }), true),
        (json!({ "auth_time": NOW - 661 }), false),
        (json!({ "auth_time": NOW }), true),
    ] {
        let answer = refused(&recent, &with(&changes));
        let expected = if accepted {
            None
        } else {
            Some(Refused::StaleSignIn)
        };
        assert_eq!(answer, expected, "{changes}");
    }
    assert_eq!(refused(&rules(), &with(&json!({ "auth_time": 0 }))), None);
}

#[test]
fn a_nonce_that_is_asked_for_has_to_be_the_one() {
    let asked = rules().nonce(Secret::new("n-0S6_WzA2Mj".to_owned()));
    for (nonce, accepted) in [
        (json!("n-0S6_WzA2Mj"), true),
        (json!("n-0S6_WzA2Mk"), false),
        (json!("n-0S6_WzA2Mj2"), false),
        (json!(""), false),
        (json!(1), false),
        (json!(null), false),
    ] {
        let answer = refused(&asked, &with(&json!({ "nonce": nonce })));
        let expected = if accepted {
            None
        } else {
            Some(Refused::WrongNonce)
        };
        assert_eq!(answer, expected, "{nonce}");
    }
    assert_eq!(refused(&rules(), &with(&json!({ "nonce": "any" }))), None);
}

#[test]
fn a_nonce_is_compared_by_its_value_whatever_it_is_named() {
    let named = rules().nonce(Secret::named("SIGN_IN_NONCE", "n-0S6_WzA2Mj".to_owned()));
    let carried = |nonce: &str| refused(&named, &with(&json!({ "nonce": nonce })));
    assert_eq!(carried("n-0S6_WzA2Mj"), None);
    assert_eq!(carried("n-0S6_WzA2Mk"), Some(Refused::WrongNonce));
}

#[test]
fn a_claim_has_to_match_its_pattern_and_the_first_that_does_not_is_named() {
    let wrong = |name: &str| {
        Some(Refused::WrongClaim {
            what: name.to_owned(),
        })
    };
    for (rules, expected) in [
        (rules().claim("repository", "org/*"), None),
        (rules().claim("repository", "org"), wrong("repository")),
        (rules().claim("repository", "other/*"), wrong("repository")),
        (rules().claim("repository_id", "4?"), None),
        (rules().claim("ref_protected", "true"), None),
        (
            rules().claim("ref_protected", "false"),
            wrong("ref_protected"),
        ),
        (rules().claim("steps", "*"), wrong("steps")),
        (rules().claim("ratio", "*"), wrong("ratio")),
        (rules().claim("absent", "*"), wrong("absent")),
        (
            rules()
                .claim("repository", "org/*")
                .claim("ref_protected", "true"),
            None,
        ),
        (
            rules()
                .claim("zz", "x")
                .claim("repository", "x")
                .claim("aa", "x"),
            wrong("aa"),
        ),
    ] {
        let answer = refused(&rules, &claims());
        assert_eq!(answer, expected, "{rules:?}");
        if let Some(refusal) = answer {
            let said = refusal.to_string();
            assert!(
                !said.contains("org/plugin") && !said.contains("42"),
                "{said}"
            );
        }
    }
}

#[test]
fn what_the_token_says_is_held_to_the_rules_in_their_order() {
    let all = rules()
        .max_age(Duration::from_secs(1))
        .nonce(Secret::new("n".to_owned()))
        .claim("repository", "x");
    let every = with(&json!({ "iss": "x", "sub": "", "aud": "x", "exp": 0 }));
    for (fixed, expected) in [
        (json!({}), Refused::WrongIssuer),
        (json!({ "iss": ISSUER }), malformed()),
        (json!({ "iss": ISSUER, "sub": "s" }), Refused::WrongAudience),
        (
            json!({ "iss": ISSUER, "sub": "s", "aud": AUDIENCE }),
            Refused::OutsideTolerance {
                timing: Timing::Expired,
            },
        ),
        (
            json!({ "iss": ISSUER, "sub": "s", "aud": AUDIENCE, "exp": NOW + 300 }),
            Refused::StaleSignIn,
        ),
        (
            json!({ "iss": ISSUER, "sub": "s", "aud": AUDIENCE, "exp": NOW + 300, "auth_time": NOW }),
            Refused::WrongNonce,
        ),
        (
            json!({ "iss": ISSUER, "sub": "s", "aud": AUDIENCE, "exp": NOW + 300, "auth_time": NOW, "nonce": "n" }),
            Refused::WrongClaim {
                what: "repository".to_owned(),
            },
        ),
    ] {
        let mut claims = every.clone();
        for (name, value) in fixed.as_object().unwrap() {
            claims[name] = value.clone();
        }
        assert_eq!(refused(&all, &claims), Some(expected), "{fixed}");
    }
}

/// A store that remembers every id it is told, for as long as the test.
#[derive(Default)]
struct Remembered(Mutex<Vec<String>>);

impl Seen for Remembered {
    fn insert(
        &self,
        id: &str,
        _until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        let mut held = self.0.lock().unwrap();
        let new = !held.iter().any(|known| known == id);
        held.push(id.to_owned());
        ready(Ok(new))
    }
}

#[test]
fn a_token_taken_once_is_refused_the_second_time() {
    let seen = Remembered::default();
    let now = Timestamp::from_second(NOW).unwrap();
    let token = signed(&claims());
    let accepted = checked(&rules(), &token).unwrap();
    let once = answered(accepted.clone().once(&seen, now))
        .unwrap()
        .unwrap();
    assert_eq!(once.subject(), accepted.subject());
    assert!(once.subject().is_some());
    assert_eq!(once.verified(), accepted.verified());
    let again = checked(&rules(), &token).unwrap();
    assert_eq!(
        answered(again.once(&seen, now)).unwrap().err(),
        Some(Refused::Replayed)
    );
}

#[test]
fn a_hash_a_token_carries_is_the_left_half_by_the_hash_of_its_algorithm() {
    // The access token and the code of `OpenID` Connect Core 1.0, A.3 and
    // A.4, whose hashes it prints for RS256.
    let access = Secret::new("jHkWEdUXMU1BwAsC4vtUsZwnNvTIxEl0z9K3vx5KF0Y".to_owned());
    let code = Secret::new("Qcb0Orv1zh30vL1MPRsbm-diHiMwcLyZvn1arpZv-Jxf_11jnpEX3Tgfvk".to_owned());
    let half = |algorithm, issued| half_hash(algorithm, issued).expose().clone();
    for algorithm in [
        Algorithm::RsaPkcs1Sha256,
        Algorithm::RsaPssSha256,
        Algorithm::EcdsaP256Sha256,
    ] {
        assert_eq!(half(algorithm, &access), "77QmUPtjPfzWtF2AnpK9RQ");
        assert_eq!(half(algorithm, &code), "LDktKdoQak3Pk0cnXxCltA");
    }
    for algorithm in [
        Algorithm::RsaPkcs1Sha384,
        Algorithm::RsaPssSha384,
        Algorithm::EcdsaP384Sha384,
    ] {
        assert_eq!(half(algorithm, &access), "jtAeDp945y1dDqU3nkIVGNZP1HjH_MFs");
    }
    for algorithm in [
        Algorithm::RsaPkcs1Sha512,
        Algorithm::RsaPssSha512,
        Algorithm::Ed25519,
    ] {
        assert_eq!(
            half(algorithm, &access),
            "q7nS86GgvvFaZkzALLWqJYaJIKw2wCDAVfCAsm5CrBM"
        );
    }
}

#[test]
fn an_access_token_and_a_code_are_held_to_the_hashes_a_token_carries() {
    let named = |text: &str| Secret::new(text.to_owned());
    let issued = rules()
        .access_token(named("an-invented-access-token"))
        .code(named("an-invented-code"));
    let half = |text: &str| half_hash(Algorithm::Ed25519, &named(text)).expose().clone();
    let carried = with(&json!({
        "at_hash": half("an-invented-access-token"),
        "c_hash": half("an-invented-code"),
    }));
    assert!(checked(&issued, &signed(&carried)).is_ok());
    // Neither is asked of a token that carries none, and neither can be
    // checked where the caller has nothing to check it with.
    assert!(checked(&issued, &signed(&claims())).is_ok());
    assert!(checked(&rules(), &signed(&carried)).is_ok());
    let sha256 = half_hash(Algorithm::RsaPkcs1Sha256, &named("an-invented-code"));
    for (name, value) in [
        ("at_hash", json!(half("another-access-token"))),
        ("at_hash", json!(42)),
        ("c_hash", json!(half("an-invented-cod"))),
        ("c_hash", json!(sha256.expose())),
        ("c_hash", json!(format!("{}=", half("an-invented-code")))),
    ] {
        let wrong = Some(Refused::WrongClaim {
            what: name.to_owned(),
        });
        assert_eq!(
            refused(&issued, &with(&json!({ name: value }))),
            wrong,
            "{name}"
        );
    }
}

#[test]
fn a_token_held_to_its_hashes_carries_the_hash_of_what_is_named() {
    let named = |text: &str| Secret::new(text.to_owned());
    let half = |text: &str| half_hash(Algorithm::Ed25519, &named(text)).expose().clone();
    let access = rules()
        .access_token(named("an-invented-access-token"))
        .require_hashes();
    let code = rules().code(named("an-invented-code")).require_hashes();
    let both = access.clone().code(named("an-invented-code"));
    let at_hash = json!({ "at_hash": half("an-invented-access-token") });
    let c_hash = json!({ "c_hash": half("an-invented-code") });
    let wrong = |name: &str| {
        Some(Refused::WrongClaim {
            what: name.to_owned(),
        })
    };
    assert!(checked(&access, &signed(&with(&at_hash))).is_ok());
    assert!(checked(&code, &signed(&with(&c_hash))).is_ok());
    assert_eq!(refused(&access, &claims()), wrong("at_hash"));
    assert_eq!(refused(&access, &with(&c_hash)), wrong("at_hash"));
    assert_eq!(refused(&code, &claims()), wrong("c_hash"));
    assert_eq!(refused(&code, &with(&at_hash)), wrong("c_hash"));
    assert_eq!(refused(&both, &with(&at_hash)), wrong("c_hash"));
    assert_eq!(refused(&both, &with(&c_hash)), wrong("at_hash"));
    // A hash of what is not named is not asked, and nothing is asked where
    // nothing is named.
    let carried = with(&json!({
        "at_hash": half("an-invented-access-token"),
        "c_hash": half("an-invented-code"),
    }));
    assert!(checked(&both, &signed(&carried)).is_ok());
    assert!(checked(&rules().require_hashes(), &signed(&carried)).is_ok());
    assert!(checked(&rules().require_hashes(), &signed(&claims())).is_ok());
}
