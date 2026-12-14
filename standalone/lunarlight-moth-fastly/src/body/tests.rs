use http::HeaderValue;
use http::header::CONTENT_LENGTH;

use super::*;
use crate::testing::Broken;

/// Headers that announce a body of `length`, as it is written.
fn announcing(length: &'static str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_LENGTH, HeaderValue::from_static(length));
    headers
}

#[test]
fn a_body_is_read_whole_where_the_application_has_no_limit() {
    let none = HeaderMap::new();
    assert_eq!(read(&b"hello"[..], &none, None).unwrap(), b"hello");
    assert_eq!(read(&b""[..], &none, None).unwrap(), b"");
    // An announcement is no reason to read less, where nothing is too long.
    assert_eq!(
        read(&b"hello"[..], &announcing("1"), None).unwrap(),
        b"hello"
    );
    assert_eq!(
        read(&b"hello"[..], &announcing("99"), None).unwrap(),
        b"hello"
    );
}

#[test]
fn a_body_is_read_to_one_byte_past_the_limit() {
    let none = HeaderMap::new();
    assert_eq!(read(&b""[..], &none, Some(4)).unwrap(), b"");
    assert_eq!(read(&b"abc"[..], &none, Some(4)).unwrap(), b"abc");
    assert_eq!(read(&b"abcd"[..], &none, Some(4)).unwrap(), b"abcd");
    assert_eq!(read(&b"abcde"[..], &none, Some(4)).unwrap(), b"abcde");
    assert_eq!(read(&b"abcdefgh"[..], &none, Some(4)).unwrap(), b"abcde");
    assert_eq!(read(&b"abc"[..], &none, Some(0)).unwrap(), b"a");
}

#[test]
fn a_body_announced_longer_than_the_limit_is_not_read() {
    assert_eq!(read(Broken, &announcing("5"), Some(4)).unwrap(), b"");
    assert_eq!(read(Broken, &announcing("1"), Some(0)).unwrap(), b"");
    assert_eq!(
        read(Broken, &announcing("18446744073709551615"), Some(4)).unwrap(),
        b""
    );
}

#[test]
fn a_body_announced_within_the_limit_is_read_and_measured_as_it_is() {
    assert_eq!(
        read(&b"abcd"[..], &announcing("4"), Some(4)).unwrap(),
        b"abcd"
    );
    assert_eq!(read(&b"ab"[..], &announcing("2"), Some(4)).unwrap(), b"ab");
    // The announcement is the client's word alone.
    assert_eq!(
        read(&b"abcdefgh"[..], &announcing("4"), Some(4)).unwrap(),
        b"abcde"
    );
    assert_eq!(
        read(&b"abcdefgh"[..], &announcing("0"), Some(4)).unwrap(),
        b"abcde"
    );
}

#[test]
fn an_announcement_that_cannot_be_read_announces_nothing() {
    for written in ["five", "-1", "4 ", "0x9", "", "99999999999999999999999"] {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_LENGTH, HeaderValue::from_str(written).unwrap());
        assert_eq!(
            read(&b"abcdefgh"[..], &headers, Some(4)).unwrap(),
            b"abcde",
            "{written:?}"
        );
    }
    // Bytes past ASCII are no number either.
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_LENGTH, HeaderValue::from_bytes(b"\xff9").unwrap());
    assert_eq!(read(&b"abcdefgh"[..], &headers, Some(4)).unwrap(), b"abcde");
}

#[test]
fn a_limit_past_every_body_reads_it_whole() {
    let mut headers = announcing("3");
    assert_eq!(
        read(&b"abc"[..], &headers, Some(usize::MAX)).unwrap(),
        b"abc"
    );
    // The most a `usize` holds, on every target, is no more than the limit.
    let most = HeaderValue::from_str(&usize::MAX.to_string()).unwrap();
    headers.insert(CONTENT_LENGTH, most);
    assert_eq!(
        read(&b"abc"[..], &headers, Some(usize::MAX)).unwrap(),
        b"abc"
    );
    assert_eq!(
        read(&b"abc"[..], &HeaderMap::new(), Some(usize::MAX)).unwrap(),
        b"abc"
    );
}

#[test]
fn a_body_that_breaks_off_is_an_error() {
    let none = HeaderMap::new();
    let broken = |body: &'static [u8]| body.chain(Broken);
    for most in [None, Some(4), Some(100)] {
        let error = read(broken(b"ab"), &none, most).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
        assert!(read(Broken, &none, most).is_err());
    }
    // What is past the byte after the limit is never asked for.
    assert_eq!(read(broken(b"abcdef"), &none, Some(4)).unwrap(), b"abcde");
}
