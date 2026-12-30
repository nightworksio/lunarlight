use lunarlight_crypto::CryptoError;
use lunarlight_testkit::{FakeCrypto, FakeRandom, StoppedClock, answered};

use super::*;
use crate::testing::{
    CLAIMS, HEADER, NONCE, NOW, clock, crypto, ed25519_private, key, minted, put,
};

/// The HMAC of the invite [`NOW`] for a day under the shared key of the
/// tests as `k1`, worked out by Python's `hmac`.
const TAG: &str = "iN3Iqw7K7MjEejvP1kpA5AgCoJucOl8ZxMYySmBsm4M";

/// The signature of the same under RFC 8037's Ed25519 key as `e1`, made by
/// OpenSSL.
const SIGNATURE: &str =
    "-YWul9jy4zM7-veCy9VMxU8TTgBhltkgbu7PsG5wV4sOBlBab6d6cek0ndYEapp5PMlUISVSSOqogdJY7clLDQ";

const DAY: Duration = Duration::from_hours(24);

fn hmac() -> Signing {
    Signing::hmac("k1", key()).unwrap()
}

fn kind(made: Result<Minted, Error>) -> &'static str {
    made.err().map_or("made", |error| error.kind())
}

#[test]
fn a_token_is_its_claims_and_the_hmac_of_them() {
    let minted = minted(&hmac(), &Mint::new("invite", DAY)).unwrap();
    let invite = put(HEADER, CLAIMS, TAG);
    assert_eq!(minted.token().expose(), &invite);
    assert_eq!(
        minted.hash().to_string(),
        "sha256:168c70bfb9f32354f80a489f117cd260f639f88de594a7fabd39ae08bdb3fab9"
    );
    assert_eq!(minted.issued(), Timestamp::from_second(NOW).unwrap());
    assert_eq!(
        minted.expires(),
        Timestamp::from_second(NOW + 86_400).unwrap()
    );
    assert_eq!(minted.clone().into_token().expose(), &invite);
}

#[test]
fn a_token_signed_with_ed25519_is_its_claims_and_the_signature_of_them() {
    let signing = Signing::ed25519("e1", ed25519_private()).unwrap();
    let minted = minted(&signing, &Mint::new("invite", DAY)).unwrap();
    let header = r#"{"alg":"EdDSA","typ":"invite+jwt","kid":"e1"}"#;
    assert_eq!(minted.token().expose(), &put(header, CLAIMS, SIGNATURE));
}

#[test]
fn a_token_says_who_made_it_about_what_and_for_whom() {
    let mint = Mint::new("invite", DAY)
        .audience("notes")
        .subject("project-7")
        .issuer("https://id.example");
    let minted = minted(&hmac(), &mint).unwrap();
    let claims = CLAIMS.replacen(
        '{',
        r#"{"iss":"https://id.example","sub":"project-7","aud":"notes","#,
        1,
    );
    let tag = "JxNAgBBugynGgD2H25o4iuOilu-bxpRVoBEuRx33e-g";
    assert_eq!(minted.token().expose(), &put(HEADER, &claims, tag));
}

#[test]
fn a_token_is_issued_at_the_whole_second_the_clock_reads() {
    let clock = StoppedClock::at(Timestamp::new(NOW, 999_999_999).unwrap());
    let minted = answered(hmac().mint(
        &crypto(),
        &FakeRandom::of(NONCE),
        &clock,
        &Mint::new("invite", DAY),
    ))
    .unwrap()
    .unwrap();
    assert_eq!(minted.token().expose(), &put(HEADER, CLAIMS, TAG));
}

#[test]
fn a_token_lasts_its_whole_seconds_from_one_to_400_days() {
    let lasts = |lasts| kind(minted(&hmac(), &Mint::new("invite", lasts)));
    assert_eq!(lasts(Duration::from_millis(999)), "bad_lasts");
    assert_eq!(lasts(Duration::ZERO), "bad_lasts");
    assert_eq!(lasts(Duration::from_secs(1)), "made");
    assert_eq!(lasts(MOST_LIFE), "made");
    assert_eq!(lasts(MOST_LIFE + Duration::from_secs(1)), "bad_lasts");
    let rounded = minted(&hmac(), &Mint::new("invite", Duration::from_millis(1_999))).unwrap();
    assert_eq!(rounded.expires(), Timestamp::from_second(NOW + 1).unwrap());
}

#[test]
fn what_a_token_carries_is_checked_before_anything_is_drawn_or_signed() {
    for purpose in ["", "in vite", "invite.", "at", &"p".repeat(65)] {
        assert_eq!(
            kind(minted(&hmac(), &Mint::new(purpose, DAY))),
            "bad_purpose"
        );
    }
    assert_eq!(
        kind(minted(&hmac(), &Mint::new(&"p".repeat(64), DAY))),
        "made"
    );
    let subject = |subject: &str| kind(minted(&hmac(), &Mint::new("invite", DAY).subject(subject)));
    assert_eq!(subject(""), "bad_subject");
    assert_eq!(subject(&"s".repeat(128)), "made");
    assert_eq!(subject(&"s".repeat(129)), "bad_subject");
    let party = |text: &str| {
        let mint = Mint::new("invite", DAY);
        [mint.issuer(text), mint.audience(text)].map(|mint| kind(minted(&hmac(), &mint)))
    };
    assert_eq!(party(""), ["bad_issuer", "bad_audience"]);
    assert_eq!(party(&"p".repeat(128)), ["made", "made"]);
    assert_eq!(party(&"p".repeat(129)), ["bad_issuer", "bad_audience"]);
    // The purpose first, then how long it lasts, then the subject, the
    // issuer and the audience.
    let mint = Mint::new("p", DAY).issuer("").audience("");
    assert_eq!(kind(minted(&hmac(), &mint.subject(""))), "bad_subject");
    assert_eq!(kind(minted(&hmac(), &mint)), "bad_issuer");
    assert_eq!(
        kind(minted(&hmac(), &Mint::new("", Duration::ZERO).subject(""))),
        "bad_purpose"
    );
    assert_eq!(
        kind(minted(&hmac(), &Mint::new("p", Duration::ZERO).subject(""))),
        "bad_lasts"
    );
}

#[test]
fn no_token_is_written_at_a_time_its_form_has_no_room_for() {
    let at = |second: i64, lasts: u64| {
        kind(
            answered(hmac().mint(
                &crypto(),
                &FakeRandom::of(NONCE),
                &StoppedClock::at(Timestamp::from_second(second).unwrap()),
                &Mint::new("invite", Duration::from_secs(lasts)),
            ))
            .unwrap(),
        )
    };
    assert_eq!(at(-1, 1), "bad_time");
    assert_eq!(at(0, 1), "made");
    assert_eq!(at(MOST_SECOND - 1, 1), "made");
    assert_eq!(at(MOST_SECOND, 1), "bad_time");
    let before = StoppedClock::at(Timestamp::new(-1, 500_000_000).unwrap());
    let made = answered(hmac().mint(
        &crypto(),
        &FakeRandom::of(NONCE),
        &before,
        &Mint::new("i", DAY),
    ));
    assert_eq!(kind(made.unwrap()), "bad_time");
}

#[test]
fn no_token_is_made_without_random_bytes_or_a_signature() {
    let unrandom = answered(hmac().mint(
        &crypto(),
        &FakeRandom::of([0; 15]),
        &clock(NOW),
        &Mint::new("invite", DAY),
    ))
    .unwrap();
    assert_eq!(kind(unrandom), "unrandom");

    let signer = FakeCrypto::new();
    signer.fail_next(CryptoError::Refused { name: None });
    let unsigned = answered(hmac().mint(
        &signer,
        &FakeRandom::of(NONCE),
        &clock(NOW),
        &Mint::new("invite", DAY),
    ))
    .unwrap()
    .unwrap_err();
    assert_eq!(unsigned.kind(), "crypto");
    assert_eq!(unsigned.cause(), Some(&CryptoError::Refused { name: None }));
}

#[test]
fn a_minted_token_prints_its_hash_and_times_and_never_itself() {
    let minted = minted(&hmac(), &Mint::new("invite", DAY)).unwrap();
    let printed = format!("{minted:?}");
    assert!(!printed.contains("eyJ"), "{printed}");
    assert!(printed.contains("Token([REDACTED])"), "{printed}");
    assert!(printed.contains("sha256:168c70bf"), "{printed}");
    assert_eq!(
        format!("{:?}", Mint::new("invite", DAY).subject("s")),
        "Mint { purpose: \"invite\", lasts: 86400s, subject: Some(\"s\"), issuer: None, audience: None }"
    );
}
