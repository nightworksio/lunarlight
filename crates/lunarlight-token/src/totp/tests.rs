use jiff::Timestamp;
use lunarlight_testkit::{FakeRandom, StoppedClock};

use super::*;

/// The secret of RFC 6238's appendix B for SHA-1: the ASCII of
/// "12345678901234567890".
const RFC: &[u8] = b"12345678901234567890";

/// RFC 6238's secret, its codes of eight digits as the RFC prints them.
fn rfc() -> Totp {
    Totp::new(Secret::new(RFC.to_vec()))
        .unwrap()
        .digits(8)
        .unwrap()
}

fn at(second: i64) -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(second).unwrap())
}

#[test]
fn the_codes_are_rfc_6238s() {
    for (second, code) in [
        (59, "94287082"),
        (1_111_111_109, "07081804"),
        (1_111_111_111, "14050471"),
        (1_234_567_890, "89005924"),
        (2_000_000_000, "69279037"),
        (20_000_000_000, "65353130"),
    ] {
        let step = Totp::step_of(Timestamp::from_second(second).unwrap()).unwrap();
        assert_eq!(rfc().code(step).unwrap().expose(), code, "{second}");
        // Six digits are the last six of the eight.
        let six = Totp::new(Secret::new(RFC.to_vec())).unwrap();
        assert_eq!(six.code(step).unwrap().expose(), &code[2..], "{second}");
        assert_eq!(rfc().check_ok(&at(second), code, None), Some(step));
    }
}

#[test]
fn a_code_holds_a_step_either_side_and_no_further() {
    let totp = rfc();
    let now = 1_111_111_111 / 30;
    for (step, holds) in [
        (now - 2, false),
        (now - 1, true),
        (now, true),
        (now + 1, true),
        (now + 2, false),
    ] {
        let code = totp.code(step).unwrap();
        let held = totp.check_ok(&at(1_111_111_111), code.expose(), None);
        assert_eq!(held, holds.then_some(step), "{step}");
    }
}

#[test]
fn a_code_is_taken_once() {
    let totp = rfc();
    let clock = at(59);
    assert_eq!(totp.check_ok(&clock, "94287082", Some(0)), Some(1));
    assert_eq!(totp.check_ok(&clock, "94287082", Some(1)), None);
    assert_eq!(totp.check_ok(&clock, "94287082", Some(2)), None);
    // The step before still holds where it is past `after`.
    let before = totp.code(0).unwrap();
    assert_eq!(totp.check_ok(&clock, before.expose(), None), Some(0));
    assert_eq!(totp.check_ok(&clock, before.expose(), Some(0)), None);
}

#[test]
fn what_is_not_the_digits_holds_nothing() {
    let totp = rfc();
    let clock = at(59);
    for presented in [
        "",
        "9428708",
        "942870820",
        "9428708a",
        " 94287082",
        "９４２８７０８２",
    ] {
        assert_eq!(totp.check_ok(&clock, presented, None), None, "{presented}");
    }
    // Before 1970 there is no step.
    assert_eq!(totp.check_ok(&at(-30), "94287082", None), None);
    assert_eq!(Totp::step_of(Timestamp::from_second(-1).unwrap()), None);
}

#[test]
fn the_secret_is_read_and_written_in_base32() {
    let totp = Totp::from_base32("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
    assert_eq!(totp.base32().expose(), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
    assert_eq!(totp.code(1).unwrap().expose(), "287082");
    for spelling in [
        "gezdgnbvgy3tqojqgezdgnbvgy3tqojq",
        "GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ",
        "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ====",
    ] {
        let read = Totp::from_base32(spelling).unwrap();
        assert_eq!(read.base32().expose(), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
    }
    // Sixteen bytes end on a letter of one bit past them.
    let sixteen = Totp::new(Secret::new(vec![0xff; 16])).unwrap();
    let written = sixteen.base32().expose().to_owned();
    assert_eq!(written, "77777777777777777777777774");
    assert_eq!(
        Totp::from_base32(&written)
            .unwrap()
            .base32()
            .expose()
            .as_str(),
        written
    );
}

#[test]
fn a_secret_that_is_not_base32_of_its_bytes_is_refused() {
    for text in [
        "",
        "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJ1",
        "GEZDGNBVGY3TQOJQ=GEZDGNBVGY3TQOJQ",
        "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQG",
        // Five bits past the last byte, each of them zero: a letter no
        // spelling of the bytes has.
        "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQA",
        "77777777777777777777777777",
        "GEZDGNBVGY3TQOJQGEZDGNBV",
    ] {
        assert_eq!(
            Totp::from_base32(text).unwrap_err().kind(),
            "bad_secret",
            "{text}"
        );
    }
    for bytes in [TOTP_FEWEST_SECRET_BYTES - 1, MOST_TOTP_SECRET_BYTES + 1] {
        assert_eq!(
            Totp::new(Secret::new(vec![1; bytes])).unwrap_err().kind(),
            "bad_secret"
        );
    }
    assert!(Totp::new(Secret::new(vec![1; MOST_TOTP_SECRET_BYTES])).is_ok());
}

#[test]
fn a_drawn_secret_is_twenty_bytes() {
    let totp = Totp::draw(&FakeRandom::of([9; TOTP_SECRET_BYTES])).unwrap();
    assert_eq!(totp.base32().expose().len(), 32);
    assert_eq!(totp.length(), TOTP_DIGITS);
    assert_eq!(
        Totp::draw(&FakeRandom::of([9; TOTP_SECRET_BYTES - 1]))
            .unwrap_err()
            .kind(),
        "unrandom"
    );
}

#[test]
fn the_digits_are_six_to_eight() {
    for digits in [5, 9] {
        assert_eq!(rfc().digits(digits).unwrap_err().kind(), "bad_digits");
    }
    assert_eq!(
        rfc().digits(7).unwrap().code(1).unwrap().expose(),
        "4287082"
    );
}

#[test]
fn an_app_reads_the_secret_from_an_address_that_names_whose_it_is() {
    let six = Totp::new(Secret::new(RFC.to_vec())).unwrap();
    assert_eq!(
        six.uri("Notes", "ada@example.test").unwrap().expose(),
        "otpauth://totp/Notes:ada%40example.test\
         ?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Notes\
         &algorithm=SHA1&digits=6&period=30"
    );
    // The digits are its own, and what would end a part of it is escaped.
    assert_eq!(
        rfc().uri("Big Co & é", "a/b?c#d+e%").unwrap().expose(),
        "otpauth://totp/Big%20Co%20%26%20%C3%A9:a%2Fb%3Fc%23d%2Be%25\
         ?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Big%20Co%20%26%20%C3%A9\
         &algorithm=SHA1&digits=8&period=30"
    );
}

#[test]
fn an_address_names_an_issuer_and_an_account_within_their_bounds() {
    let totp = rfc();
    let most = "a".repeat(MOST_SUBJECT_BYTES);
    assert!(totp.uri(&most, &most).is_ok());
    for bad in ["", "a:b", &"a".repeat(MOST_SUBJECT_BYTES + 1)] {
        for (issuer, account) in [(bad, "ada"), ("Notes", bad)] {
            let refused = totp.uri(issuer, account).unwrap_err();
            assert_eq!(refused.kind(), "bad_label", "{issuer} {account}");
        }
    }
}

#[test]
fn nothing_prints_the_secret() {
    let totp = rfc();
    assert!(!format!("{:?}", totp.uri("Notes", "ada")).contains("GEZD"));
    assert_eq!(format!("{totp:?}"), "Totp { digits: 8, .. }");
    assert!(!format!("{:?}", totp.base32()).contains("GEZD"));
    assert!(!format!("{}", totp.code(1).unwrap()).contains("9428"));
}

impl Totp {
    /// What [`Totp::check`] answers of a step taken that is a step.
    fn check_ok(&self, clock: &StoppedClock, presented: &str, after: Option<u64>) -> Option<u64> {
        self.check(clock, presented, after).unwrap()
    }
}

#[test]
fn a_step_past_the_most_is_refused() {
    let totp = rfc();
    let clock = at(59);
    for step in [MOST_TOTP_STEP + 1, u64::MAX] {
        assert_eq!(
            totp.check(&clock, "94287082", Some(step))
                .unwrap_err()
                .kind(),
            "bad_step"
        );
        assert_eq!(totp.code(step).unwrap_err().kind(), "bad_step");
    }
    assert_eq!(
        totp.check(&clock, "94287082", Some(MOST_TOTP_STEP)),
        Ok(None)
    );
    assert!(totp.code(MOST_TOTP_STEP).is_ok());
}
