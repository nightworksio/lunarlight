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
    assert_eq!(read(&mut &b"hello"[..], &none, None).unwrap(), b"hello");
    assert_eq!(read(&mut &b""[..], &none, None).unwrap(), b"");
    // An announcement is no reason to read less, where nothing is too long.
    assert_eq!(
        read(&mut &b"hello"[..], &announcing("1"), None).unwrap(),
        b"hello"
    );
    assert_eq!(
        read(&mut &b"hello"[..], &announcing("99"), None).unwrap(),
        b"hello"
    );
}

#[test]
fn a_body_is_read_to_one_byte_past_the_limit() {
    let none = HeaderMap::new();
    assert_eq!(read(&mut &b""[..], &none, Some(4)).unwrap(), b"");
    assert_eq!(read(&mut &b"abc"[..], &none, Some(4)).unwrap(), b"abc");
    assert_eq!(read(&mut &b"abcd"[..], &none, Some(4)).unwrap(), b"abcd");
    assert_eq!(read(&mut &b"abcde"[..], &none, Some(4)).unwrap(), b"abcde");
    assert_eq!(
        read(&mut &b"abcdefgh"[..], &none, Some(4)).unwrap(),
        b"abcde"
    );
    assert_eq!(read(&mut &b"abc"[..], &none, Some(0)).unwrap(), b"a");
}

#[test]
fn a_body_announced_longer_than_the_limit_is_not_read() {
    assert_eq!(read(&mut Broken, &announcing("5"), Some(4)).unwrap(), b"");
    assert_eq!(read(&mut Broken, &announcing("1"), Some(0)).unwrap(), b"");
    assert_eq!(
        read(&mut Broken, &announcing("18446744073709551615"), Some(4)).unwrap(),
        b""
    );
}

#[test]
fn a_body_announced_within_the_limit_is_read_and_measured_as_it_is() {
    assert_eq!(
        read(&mut &b"abcd"[..], &announcing("4"), Some(4)).unwrap(),
        b"abcd"
    );
    assert_eq!(
        read(&mut &b"ab"[..], &announcing("2"), Some(4)).unwrap(),
        b"ab"
    );
    // The announcement is the client's word alone.
    assert_eq!(
        read(&mut &b"abcdefgh"[..], &announcing("4"), Some(4)).unwrap(),
        b"abcde"
    );
    assert_eq!(
        read(&mut &b"abcdefgh"[..], &announcing("0"), Some(4)).unwrap(),
        b"abcde"
    );
}

#[test]
fn an_announcement_that_cannot_be_read_announces_nothing() {
    for written in ["five", "-1", "4 ", "0x9", "", "99999999999999999999999"] {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_LENGTH, HeaderValue::from_str(written).unwrap());
        assert_eq!(
            read(&mut &b"abcdefgh"[..], &headers, Some(4)).unwrap(),
            b"abcde",
            "{written:?}"
        );
    }
    // Bytes past ASCII are no number either.
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_LENGTH, HeaderValue::from_bytes(b"\xff9").unwrap());
    assert_eq!(
        read(&mut &b"abcdefgh"[..], &headers, Some(4)).unwrap(),
        b"abcde"
    );
}

#[test]
fn a_limit_past_every_body_reads_it_whole() {
    let mut headers = announcing("3");
    assert_eq!(
        read(&mut &b"abc"[..], &headers, Some(usize::MAX)).unwrap(),
        b"abc"
    );
    // The most a `usize` holds, on every target, is no more than the limit.
    let most = HeaderValue::from_str(&usize::MAX.to_string()).unwrap();
    headers.insert(CONTENT_LENGTH, most);
    assert_eq!(
        read(&mut &b"abc"[..], &headers, Some(usize::MAX)).unwrap(),
        b"abc"
    );
    assert_eq!(
        read(&mut &b"abc"[..], &HeaderMap::new(), Some(usize::MAX)).unwrap(),
        b"abc"
    );
}

#[test]
fn a_body_that_breaks_off_is_an_error() {
    let none = HeaderMap::new();
    let broken = |body: &'static [u8]| body.chain(Broken);
    for most in [None, Some(4), Some(100)] {
        let error = read(&mut broken(b"ab"), &none, most).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
        assert!(read(&mut Broken, &none, most).is_err());
    }
    // What is past the byte after the limit is never asked for.
    assert_eq!(
        read(&mut broken(b"abcdef"), &none, Some(4)).unwrap(),
        b"abcde"
    );
}

/// A body that fails as `kind` says before each part it hands over: as a
/// read that a signal cut short does where `kind` is `Interrupted`, and
/// otherwise as one that broke off and would read on if it were asked again.
struct Failing<'b> {
    kind: io::ErrorKind,
    body: &'b [u8],
    failed: bool,
}

impl<'b> Failing<'b> {
    const fn new(kind: io::ErrorKind, body: &'b [u8]) -> Self {
        Self {
            kind,
            body,
            failed: false,
        }
    }
}

impl Read for Failing<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.failed = !self.failed;
        if self.failed {
            return Err(io::Error::from(self.kind));
        }
        self.body.read(into)
    }
}

#[test]
fn a_read_that_was_interrupted_is_asked_again() {
    let none = HeaderMap::new();
    for most in [None, Some(4)] {
        let mut body = Failing::new(io::ErrorKind::Interrupted, b"abc");
        assert_eq!(read(&mut body, &none, most).unwrap(), b"abc");
        // Any other failure ends the read, though the body would go on.
        let mut body = Failing::new(io::ErrorKind::ConnectionReset, b"abc");
        let error = read(&mut body, &none, most).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
    }
}
