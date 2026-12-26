use lunarlight_testkit::FakeRandom;

use super::*;
use crate::MOST_SUBJECT_BYTES;
use crate::testing::{key, shared};

/// The codes the tests mint, under the tests' key.
fn codes() -> Codes {
    Codes::new(key()).unwrap()
}

/// The eight bytes that are read as `number`.
fn drawn(number: u64) -> [u8; DRAWN_BYTES] {
    number.to_be_bytes()
}

#[test]
fn a_code_is_the_remainder_of_a_draw_with_its_leading_zeros() {
    let minted = codes()
        .mint(
            &FakeRandom::of(drawn(1_000_042)),
            "sign-in",
            "ada@example.test",
        )
        .unwrap();
    assert_eq!(minted.code().expose(), "000042");
    let ten = codes().digits(10).unwrap();
    assert_eq!(ten.length(), 10);
    let minted = ten
        .mint(&FakeRandom::of(drawn(12_345_678_901)), "sign-in", "a")
        .unwrap();
    assert_eq!(minted.code().expose(), "2345678901");
}

#[test]
fn a_draw_in_the_last_run_of_the_remainders_is_put_back() {
    let random = FakeRandom::of([drawn(u64::MAX), drawn(7)].concat());
    let minted = codes().mint(&random, "sign-in", "a").unwrap();
    assert_eq!(minted.code().expose(), "000007");
    // The last whole run ends just below this, so it is put back too.
    let last = u64::MAX - u64::MAX % 1_000_000;
    let random = FakeRandom::of([drawn(last), drawn(last - 1)].concat());
    let minted = codes().mint(&random, "sign-in", "a").unwrap();
    assert_eq!(minted.code().expose(), "999999");
    let repeated = FakeRandom::of(drawn(u64::MAX).repeat(MOST_DRAWS));
    assert_eq!(
        codes().mint(&repeated, "sign-in", "a").unwrap_err().kind(),
        "unrandom"
    );
    let short = FakeRandom::of([0; DRAWN_BYTES - 1]);
    assert_eq!(
        codes().mint(&short, "sign-in", "a").unwrap_err().kind(),
        "unrandom"
    );
}

#[test]
fn the_code_holds_for_its_purpose_and_subject_alone() {
    let codes = codes();
    let minted = codes
        .mint(&FakeRandom::seeded(4), "sign-in", "ada@example.test")
        .unwrap();
    let (code, kept) = (minted.code().expose(), minted.kept());
    assert_eq!(code.len(), DIGITS);
    assert_eq!(codes.kept("sign-in", "ada@example.test", code), Ok(*kept));
    assert_eq!(
        codes.holds(kept, "sign-in", "ada@example.test", code),
        Ok(true)
    );
    for (purpose, subject) in [
        ("invite", "ada@example.test"),
        ("sign-in", "bob@example.test"),
    ] {
        assert_eq!(codes.holds(kept, purpose, subject, code), Ok(false));
    }
    let other = Codes::new(shared(8, 32)).unwrap();
    assert_eq!(
        other.holds(kept, "sign-in", "ada@example.test", code),
        Ok(false)
    );
}

#[test]
fn a_presented_code_of_another_form_holds_nothing() {
    let codes = codes();
    let kept = codes.kept("sign-in", "a", "123456").unwrap();
    for presented in ["12345", "1234567", "12345a", " 23456", "１２３４５６", ""] {
        assert_eq!(codes.holds(&kept, "sign-in", "a", presented), Ok(false));
    }
    assert_eq!(
        codes.kept("sign-in", "a", "12345").unwrap_err().kind(),
        "bad_code"
    );
}

#[test]
fn the_callers_own_mistakes_are_refused_by_name() {
    assert_eq!(Codes::new(shared(7, 31)).unwrap_err().kind(), "weak_key");
    for digits in [0, 5, 11] {
        assert_eq!(codes().digits(digits).unwrap_err().kind(), "bad_digits");
    }
    let codes = codes();
    let random = FakeRandom::seeded(1);
    let long = "a".repeat(MOST_SUBJECT_BYTES + 1);
    for (purpose, subject, kind) in [
        ("", "a", "bad_purpose"),
        ("sign in", "a", "bad_purpose"),
        ("sign-in", "", "bad_subject"),
        ("sign-in", long.as_str(), "bad_subject"),
    ] {
        assert_eq!(
            codes.mint(&random, purpose, subject).unwrap_err().kind(),
            kind
        );
        assert_eq!(
            codes.kept(purpose, subject, "123456").unwrap_err().kind(),
            kind
        );
        let kept = KeptCode([0; DIGEST_LENGTH]);
        assert_eq!(
            codes
                .holds(&kept, purpose, subject, "123456")
                .unwrap_err()
                .kind(),
            kind
        );
    }
}

#[test]
fn a_kept_code_is_written_one_way_and_read_back_so() {
    let kept = codes().kept("sign-in", "a", "123456").unwrap();
    let written = kept.to_string();
    assert!(written.starts_with(KEPT_PREFIX));
    assert_eq!(written.len(), KEPT_PREFIX.len() + 64);
    assert_eq!(KeptCode::read(&written), Ok(kept));
    assert_ne!(codes().kept("sign-in", "a", "654321").unwrap(), kept);
    assert_eq!(format!("{kept:?}"), format!("KeptCode({written})"));
    for unread in [
        written.to_uppercase(),
        written.replace(KEPT_PREFIX, "sha256:"),
        written[..written.len() - 1].to_owned(),
        format!("{written}0"),
    ] {
        assert_eq!(KeptCode::read(&unread).unwrap_err().kind(), "bad_kept");
    }
}

#[test]
fn neither_a_code_nor_its_key_prints() {
    let codes = codes();
    let minted = codes
        .mint(&FakeRandom::of(drawn(42)), "sign-in", "a")
        .unwrap();
    assert_eq!(format!("{:?}", minted.code()), "Code([REDACTED])");
    assert_eq!(minted.code().to_string(), "[REDACTED]");
    assert_eq!(
        format!("{minted:?}"),
        format!(
            "MintedCode {{ code: Code([REDACTED]), kept: {:?} }}",
            minted.kept()
        )
    );
    assert_eq!(format!("{codes:?}"), "Codes { digits: 6, .. }");
}

#[test]
fn a_kept_code_of_zeros_holds_no_code() {
    // A tag that fell back to zeros would hold whatever was typed against
    // it: the HMAC is checked as such, and no zeros stand in for it.
    let zeros = KeptCode::read(&format!("{KEPT_PREFIX}{}", "0".repeat(64))).unwrap();
    for presented in ["000000", "123456", "999999"] {
        assert_eq!(codes().holds(&zeros, "sign-in", "a", presented), Ok(false));
    }
}
