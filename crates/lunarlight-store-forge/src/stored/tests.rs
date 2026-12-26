use lunarlight_testkit::FakeRandom;

use super::*;

const STAMP: &str = "000102030405060708090a0b0c0d0e0f";

#[test]
fn a_stamp_is_drawn_for_each_write_and_written_before_the_value() {
    let random = FakeRandom::of((0..32).collect::<Vec<u8>>());
    assert_eq!(drawn(&random).unwrap(), STAMP);
    assert_eq!(drawn(&random).unwrap(), "101112131415161718191a1b1c1d1e1f");
    let refused = drawn(&random).unwrap_err();
    assert_eq!(refused.failed(), lunarlight_store::FailedKind::Unavailable);
    let file = written(STAMP, b"\0\xff\nvalue");
    assert_eq!(file, [STAMP.as_bytes(), b"\n\0\xff\nvalue"].concat());
    let read = read(file).unwrap();
    assert_eq!(read.value, b"\0\xff\nvalue");
    assert_eq!(read.versionstamp, Versionstamp(STAMP.to_owned()));
}

#[test]
fn an_empty_value_is_a_stamp_and_its_line() {
    let read = read(written(STAMP, b"")).unwrap();
    assert_eq!(read.value, b"");
    assert_eq!(read.versionstamp.0, STAMP);
}

#[test]
fn a_file_without_a_stamp_is_refused() {
    for file in [
        &b""[..],
        STAMP.as_bytes(),
        &[STAMP.as_bytes(), b" value"].concat(),
        b"000102030405060708090a0b0c0d0e0F\n",
        b"000102030405060708090a0b0c0d0e0g\n",
        b"000102030405060708090a0b0c0d0e\n\n",
        b"/00102030405060708090a0b0c0d0e0f\n",
        b":00102030405060708090a0b0c0d0e0f\n",
        b"`00102030405060708090a0b0c0d0e0f\n",
    ] {
        let refused = read(file.to_vec()).unwrap_err();
        assert_eq!(refused.failed(), lunarlight_store::FailedKind::Foreign);
        assert_eq!(refused, foreign());
        assert!(refused.reason().contains("no write stamp"));
    }
}
