use lunarlight_crypto::CryptoError;
use lunarlight_testkit::{FakeClock, FakeCrypto, answered};

use super::*;
use crate::testing::{
    NOW, clock, crypto, ed25519_private, invite, key, keys, minted, read_at, refused, shared,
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
    assert_eq!(claims.subject(), None);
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
    // Another purpose, and a time long past, under a signature that is not
    // theirs: neither is believed, so neither is said.
    let changed = token.replacen(".invite.", ".other.", 1);
    assert_eq!(refused(&changed), "bad_signature");
    let stale = token.replacen(".1800086400.", ".1800000001.", 1);
    assert_eq!(read(&stale, NOW + DAY), Err("bad_signature"));
    // A signature changed, or cut to a length no HMAC has.
    let (signed, signature) = token.rsplit_once('.').unwrap();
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
    // An HMAC presented under an Ed25519 key's id is the wrong length for it.
    assert_eq!(refused(&token.replacen(".k1.", ".e1.", 1)), "bad_signature");
}

#[test]
fn a_token_for_one_purpose_never_opens_another() {
    let token = invite();
    let claims = read_at(&keys(), &token, NOW, &Expect::new("magic-link"));
    assert_eq!(claims.unwrap_err().kind(), "wrong_purpose");
    let claims = read_at(&keys(), &token, NOW, &Expect::new("Invite"));
    assert_eq!(claims.unwrap_err().kind(), "wrong_purpose");
}

#[test]
fn a_purpose_expected_is_a_name_a_token_carries() {
    let claims = read_at(&keys(), "nonsense", NOW, &Expect::new("in vite"));
    assert_eq!(claims.unwrap_err().kind(), "bad_purpose");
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
    let late = FakeClock::at(Timestamp::new(NOW + DAY - 1, 999_999_999).unwrap());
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
fn a_second_is_the_whole_second_an_instant_is_in() {
    assert_eq!(second(Timestamp::new(5, 999_999_999).unwrap()), 5);
    assert_eq!(second(Timestamp::new(0, 0).unwrap()), 0);
    assert_eq!(second(Timestamp::new(-1, 500_000_000).unwrap()), -1);
    assert_eq!(second(Timestamp::new(0, -1).unwrap()), -1);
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
        "Expect { purpose: \"invite\", leeway: 60s }"
    );
}
