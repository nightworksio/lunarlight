use lunarlight_crypto::CryptoError;
use lunarlight_testkit::{FakeCrypto, StoppedClock, answered};

use super::*;
use crate::testing::{
    CLAIMS, HEADER, NOW, clock, crypto, ed25519_private, invite, key, keys, minted, put, read_at,
    refused, shared, signed,
};
use crate::{Mint, Signing};

const DAY: i64 = 86_400;

fn read(token: &str, second: i64) -> Result<Claims, &'static str> {
    read_at(&keys(), token, second, &Expect::new("invite")).map_err(|error| error.kind())
}

#[test]
fn a_token_that_holds_is_read_as_its_claims() {
    let token = invite();
    let claims = read(&token, NOW).unwrap();
    assert_eq!(claims.key_id(), "k1");
    assert_eq!(claims.purpose(), "invite");
    assert_eq!(claims.issued(), Timestamp::from_second(NOW).unwrap());
    assert_eq!(claims.expires(), Timestamp::from_second(NOW + DAY).unwrap());
    assert_eq!((claims.subject(), claims.issuer()), (None, None));
    assert_eq!(claims.hash(), &Hash::of(&token));
    assert_eq!(claims.spend().hash(), &Hash::of(&token));
    assert_eq!(
        claims.spend().until(),
        Timestamp::from_second(NOW + DAY + 60).unwrap()
    );
}

#[test]
fn a_token_signed_with_ed25519_is_read_under_its_public_half() {
    let signing = Signing::ed25519("e1", ed25519_private()).unwrap();
    let minted = minted(
        &signing,
        &Mint::new("invite", Duration::from_secs(60)).subject("a"),
    )
    .unwrap();
    let claims = read(minted.token().expose(), NOW).unwrap();
    assert_eq!((claims.key_id(), claims.subject()), ("e1", Some("a")));
}

#[test]
fn a_token_under_a_key_not_held_is_refused_whatever_else_it_says() {
    let signing = Signing::hmac("k2", key()).unwrap();
    let token = minted(&signing, &Mint::new("other", Duration::from_secs(1))).unwrap();
    assert_eq!(refused(token.token().expose()), "unknown_key");
}

#[test]
fn a_changed_or_forged_token_is_refused_for_its_signature_alone() {
    let token = invite();
    // Another key under the same id.
    let stranger = Signing::hmac("k1", shared(8, 32)).unwrap();
    let forged = minted(&stranger, &Mint::new("invite", Duration::from_hours(24))).unwrap();
    assert_eq!(refused(forged.token().expose()), "bad_signature");
    // Another purpose, a time long past, and no claims at all, under a
    // signature that is not theirs: none is believed, so none is said.
    let (signed, signature) = token.rsplit_once('.').unwrap();
    let changed = put(&HEADER.replace("invite", "other"), CLAIMS, signature);
    assert_eq!(refused(&changed), "bad_signature");
    let stale = put(
        HEADER,
        &CLAIMS.replace("1800086400", "1800000001"),
        signature,
    );
    assert_eq!(read(&stale, NOW + DAY), Err("bad_signature"));
    assert_eq!(refused(&put(HEADER, "[]", signature)), "bad_signature");
    // A signature changed, or cut to a length no HMAC has.
    let flipped = if signature.starts_with('A') { "B" } else { "A" };
    assert_eq!(
        refused(&format!("{signed}.{flipped}{}", &signature[1..])),
        "bad_signature"
    );
    assert_eq!(
        refused(&format!("{signed}.{}", &signature[..42])),
        "malformed"
    );
    assert_eq!(
        refused(&format!("{signed}.{}", &signature[..40])),
        "bad_signature"
    );
    assert_eq!(refused(&format!("{signed}.")), "bad_signature");
    let ed25519 = r#"{"alg":"EdDSA","typ":"invite+jwt","kid":"e1"}"#;
    assert_eq!(refused(&put(ed25519, CLAIMS, signature)), "bad_signature");
}

/// The algorithm is the key's, and a token that names another is refused
/// before its signature is looked at: here each is signed, or has none.
#[test]
fn a_token_never_chooses_how_it_is_checked() {
    for (alg, kid) in [
        (r#""none""#, "k1"),
        (r#""None""#, "k1"),
        (r#""HS384""#, "k1"),
        (r#""EdDSA""#, "k1"),
        (r#""hs256""#, "k1"),
        ("7", "k1"),
        (r#""HS256""#, "e1"),
        (r#""ES256""#, "e1"),
    ] {
        let header = format!(r#"{{"alg":{alg},"typ":"invite+jwt","kid":"{kid}"}}"#);
        assert_eq!(refused(&signed(&header, CLAIMS)), "wrong_algorithm");
        assert_eq!(refused(&put(&header, CLAIMS, "")), "wrong_algorithm");
    }
    let unnamed = HEADER.replace(r#""alg":"HS256","#, "");
    assert_eq!(refused(&signed(&unnamed, CLAIMS)), "wrong_algorithm");
    let critical = HEADER.replace('{', r#"{"crit":["b64"],"#);
    assert_eq!(refused(&signed(&critical, CLAIMS)), "wrong_algorithm");
}

/// The id picks a key that is held. One that is not is asked for nowhere,
/// whatever else the header offers in its place.
#[test]
fn a_key_is_one_that_is_held_and_never_one_the_token_brings() {
    let anonymous = HEADER.replace(r#","kid":"k1""#, "");
    assert_eq!(refused(&signed(&anonymous, CLAIMS)), "unknown_key");
    let brought = r#","jku":"https://example.test/keys","jwk":{"kty":"oct","k":"AA"}}"#;
    let elsewhere = HEADER.replace("k1", "k9").replace('}', brought);
    assert_eq!(refused(&signed(&elsewhere, CLAIMS)), "unknown_key");
    let held = signed(&HEADER.replace('}', brought), CLAIMS);
    assert_eq!(read(&held, NOW).unwrap().key_id(), "k1");
    let odd = HEADER.replace(r#""k1""#, "1");
    assert_eq!(refused(&signed(&odd, CLAIMS)), "malformed");
}

#[test]
fn a_text_that_is_no_token_or_claims_none_of_a_token_is_malformed() {
    for text in ["", "nonsense", "a.b", "e30.e30.e30.e30", "{}.{}.AA"] {
        assert_eq!(refused(text), "malformed", "{text}");
    }
    for claims in ["", "[]", "7", "{", "{}", &CLAIMS.replace("jti", "id")] {
        assert_eq!(refused(&signed(HEADER, claims)), "malformed", "{claims}");
    }
    // The bound is asked before anything is decoded.
    let padded = |more: usize| {
        let claims = CLAIMS.replacen('{', &format!(r#"{{"x":"{}","#, "x".repeat(more)), 1);
        signed(HEADER, &claims)
    };
    let most = (2_900..3_000)
        .map(padded)
        .find(|token| token.len() == MOST_TOKEN_BYTES)
        .unwrap();
    assert!(read(&most, NOW).is_ok());
    assert_eq!(read(&format!("{most}A"), NOW), Err("malformed"));
}

#[test]
fn a_token_for_one_purpose_never_opens_another() {
    let token = invite();
    let claims = read_at(&keys(), &token, NOW, &Expect::new("magic-link"));
    assert_eq!(claims.unwrap_err().kind(), "wrong_purpose");
    let claims = read_at(&keys(), &token, NOW, &Expect::new("Invite"));
    assert_eq!(claims.unwrap_err().kind(), "wrong_purpose");
    // Another JWT the same key signs says so before its claims are read.
    for typ in [
        r#""JWT""#,
        r#""at+jwt""#,
        r#""invite""#,
        r#""application/invite+jwt""#,
        "7",
    ] {
        let header = HEADER.replace(r#""invite+jwt""#, typ);
        assert_eq!(refused(&signed(&header, "[]")), "wrong_purpose", "{typ}");
    }
    let untyped = HEADER.replace(r#""typ":"invite+jwt","#, "");
    assert_eq!(refused(&signed(&untyped, CLAIMS)), "wrong_purpose");
}

#[test]
fn what_is_expected_is_what_a_token_carries() {
    let reading = |expect: Expect<'_>| {
        let read = read_at(&keys(), "nonsense", NOW, &expect);
        read.unwrap_err().kind()
    };
    let long = "p".repeat(129);
    assert_eq!(reading(Expect::new("in vite").issuer("")), "bad_purpose");
    let invite = Expect::new("invite");
    for text in ["", long.as_str()] {
        assert_eq!(reading(invite.issuer(text).audience(text)), "bad_issuer");
        assert_eq!(reading(invite.audience(text)), "bad_audience");
    }
    let longest = "p".repeat(128);
    assert_eq!(
        reading(invite.issuer(&longest).audience(&longest)),
        "malformed"
    );
}

#[test]
fn a_token_is_held_to_the_issuer_and_the_audience_that_are_named() {
    let signing = Signing::hmac("k1", key()).unwrap();
    let day = Mint::new("invite", Duration::from_hours(24));
    let of = |mint: Mint<'_>| minted(&signing, &mint).unwrap().into_token();
    let reading = |token: &str, expect: Expect<'_>| {
        read_at(&keys(), token, NOW, &expect)
            .map(|claims| claims.issuer().map(str::to_owned))
            .map_err(|error| error.kind())
    };
    let expect = Expect::new("invite");
    let (bare, named) = (of(day), of(day.issuer("id").audience("notes")));
    let id = Ok(Some("id".to_owned()));
    let reader = expect.audience("notes");
    assert_eq!(reading(named.expose(), reader.issuer("id")), id);
    assert_eq!(reading(named.expose(), reader), id);
    assert_eq!(reading(bare.expose(), expect), Ok(None));
    assert_eq!(
        reading(named.expose(), reader.issuer("other")),
        Err("wrong_issuer")
    );
    assert_eq!(
        reading(bare.expose(), expect.issuer("id")),
        Err("wrong_issuer")
    );
    assert_eq!(reading(bare.expose(), reader), Err("wrong_audience"));
    // One that says whom it is for is for no reader that does not say who
    // it is.
    assert_eq!(reading(named.expose(), expect), Err("wrong_audience"));
    // The issuer first, then the audience, and then the time.
    assert_eq!(
        reading(named.expose(), expect.issuer("other").audience("other")),
        Err("wrong_issuer")
    );
    let late = read_at(&keys(), named.expose(), NOW + 2 * DAY, &expect);
    assert_eq!(late.unwrap_err().kind(), "wrong_audience");
}

#[test]
fn a_token_that_begins_later_is_not_valid_until_then() {
    let later = CLAIMS.replacen('{', r#"{"nbf":1800003600,"#, 1);
    let token = signed(HEADER, &later);
    assert_eq!(read(&token, NOW + 3_539).map(|_| ()), Err("not_yet_valid"));
    assert_eq!(read(&token, NOW + 3_540).map(|_| ()), Ok(()));
}

#[test]
fn a_token_is_valid_from_its_issue_to_its_expiry_each_within_the_leeway() {
    let token = invite();
    assert_eq!(read(&token, NOW - 60).map(|_| ()), Ok(()));
    assert_eq!(read(&token, NOW - 61).map(|_| ()), Err("not_yet_valid"));
    assert_eq!(read(&token, NOW + DAY + 59).map(|_| ()), Ok(()));
    assert_eq!(read(&token, NOW + DAY + 60).map(|_| ()), Err("expired"));
}

#[test]
fn the_leeway_is_the_callers_to_state() {
    let token = invite();
    let exact = Expect::new("invite").leeway(Duration::ZERO);
    let at = |second| {
        read_at(&keys(), &token, second, &exact)
            .map(|_| ())
            .map_err(|error| error.kind())
    };
    assert_eq!(at(NOW), Ok(()));
    assert_eq!(at(NOW - 1), Err("not_yet_valid"));
    assert_eq!(at(NOW + DAY - 1), Ok(()));
    assert_eq!(at(NOW + DAY), Err("expired"));
    // A part of a second is not counted.
    let late = StoppedClock::at(Timestamp::new(NOW + DAY - 1, 999_999_999).unwrap());
    let claims = answered(keys().read(&crypto(), &late, &token, &exact)).unwrap();
    assert!(claims.is_ok());
    let wide = Expect::new("invite").leeway(Duration::from_millis(1_999));
    let claims = read_at(&keys(), &token, NOW - 1, &wide).unwrap();
    assert_eq!(
        claims.spend().until(),
        Timestamp::from_second(NOW + DAY + 1).unwrap()
    );
    // A leeway past the longest life counts as that.
    let most = MOST_LIFE.as_secs().cast_signed();
    let endless = Expect::new("invite").leeway(Duration::MAX);
    let claims = read_at(&keys(), &token, NOW - most, &endless).unwrap();
    assert_eq!(
        claims.spend().until(),
        Timestamp::from_second(NOW + DAY + most).unwrap()
    );
    let claims = read_at(&keys(), &token, NOW - most - 1, &endless);
    assert_eq!(claims.unwrap_err().kind(), "not_yet_valid");
}

#[test]
fn a_token_spent_once_is_refused_the_second_time() {
    let claims = read(&invite(), NOW).unwrap();
    assert_eq!(claims.clone().once(true), Ok(claims.clone()));
    assert_eq!(claims.once(false).unwrap_err().kind(), "already_used");
}

#[test]
fn a_verifier_that_cannot_check_is_no_refusal_of_the_token() {
    let verifier = FakeCrypto::new();
    verifier.fail_next(CryptoError::Refused { name: None });
    let failed = answered(keys().read(&verifier, &clock(NOW), &invite(), &Expect::new("invite")))
        .unwrap()
        .unwrap_err();
    assert_eq!(failed.kind(), "crypto");
    assert!(!failed.reason().refused());
}

#[test]
fn claims_print_what_they_say_and_never_the_token() {
    let token = invite();
    let claims = read(&token, NOW).unwrap();
    let printed = format!("{claims:?}");
    assert!(!printed.contains(&token), "{printed}");
    assert!(printed.contains("purpose: \"invite\""), "{printed}");
    assert!(printed.contains(&Hash::of(&token).to_string()), "{printed}");
    assert_eq!(
        format!("{:?}", Expect::new("invite")),
        "Expect { purpose: \"invite\", leeway: 60s, issuer: None, audience: None }"
    );
}
