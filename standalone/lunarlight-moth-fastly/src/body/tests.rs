use http::header::CONTENT_LENGTH;
use http::{HeaderMap, HeaderValue};
use lunarlight_moth::{AnswerStream, App, Connection};
use lunarlight_port::poll_once;

use super::*;
use crate::testing::{Broken, yielded};

/// The body of a request with `headers` read from `body`, of which the
/// application reads `most` bytes, where it has a limit.
fn read(body: &mut dyn Read, headers: &HeaderMap, most: Option<usize>) -> io::Result<Vec<u8>> {
    super::read(body, Taken::new(most, headers))
}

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
        let error = read(&mut Broken, &none, most).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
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

/// The next piece of `asked`, which waits for nothing.
fn next(asked: &mut Asked) -> Option<Result<Vec<u8>, Unread>> {
    let mut context = Context::from_waker(std::task::Waker::noop());
    match asked.poll_piece(&mut context) {
        Poll::Ready(piece) => piece,
        Poll::Pending => panic!("a read waits in the host"),
    }
}

#[test]
fn a_body_is_read_a_part_at_a_time_as_it_is_asked_for() {
    let mut asked = Asked(Box::new(std::io::repeat(7).take(8195)));
    assert_eq!(next(&mut asked), Some(Ok(vec![7; MOST_PART])));
    assert_eq!(next(&mut asked), Some(Ok(vec![7; 3])));
    assert_eq!(next(&mut asked), None);
    let mut broken = Asked(Box::new(Broken));
    assert_eq!(next(&mut broken), Some(Err(Unread::Broken)));
    let interrupted = Failing::new(io::ErrorKind::Interrupted, b"abc");
    let mut interrupted = Asked(Box::new(interrupted));
    assert_eq!(next(&mut interrupted), Some(Ok(b"abc".to_vec())));
    assert_eq!(next(&mut interrupted), None);
}

#[test]
fn a_body_whose_time_ran_out_is_late_and_one_that_failed_otherwise_broken() {
    let mut asked = Asked(Box::new(Failing::new(io::ErrorKind::TimedOut, b"abc")));
    assert_eq!(next(&mut asked), Some(Err(Unread::Late)));
    let whole = |kind| {
        let given = Given(Box::new(Failing::new(kind, b"abc")));
        poll_once(given.whole(Taken::new(None, &HeaderMap::new())))
    };
    assert_eq!(
        whole(io::ErrorKind::TimedOut),
        Poll::Ready(Err(Unread::Late))
    );
    let broken = whole(io::ErrorKind::ConnectionReset);
    assert_eq!(broken, Poll::Ready(Err(Unread::Broken)));
}

#[test]
fn a_body_given_whole_is_read_as_far_as_the_application_reads_one() {
    let given = Given(Box::new(&b"abcdefgh"[..]));
    let read = poll_once(given.whole(Taken::new(Some(4), &HeaderMap::new())));
    assert_eq!(read, Poll::Ready(Ok(b"abcde".to_vec())));
    let given = Given(Box::new(std::io::repeat(7).take(3)));
    assert_eq!(next(&mut given.pieces()), Some(Ok(vec![7; 3])));
}

/// The body a handler writes, which `ends` it or lets it break off.
fn written(ends: bool) -> Pieces {
    let handler = move |answer: AnswerStream| async move {
        answer.produced(1, move |mut writer| async move {
            for piece in ["ab", "cd"] {
                yielded().await;
                writer.send(piece).await?;
            }
            if ends { writer.end() } else { Ok(()) }
        })
    };
    let app = App::new(()).get("/", handler).unwrap();
    let request = http::Request::get("/").body(Vec::new()).unwrap();
    let Poll::Ready(mut response) = poll_once(app.answer(request)) else {
        panic!("the handler answers at once");
    };
    match Connection::taken(&mut response) {
        Some(Connection::Body(pieces)) => pieces,
        other => panic!("a body written piece by piece, and not {other:?}"),
    }
}

/// A client that went.
struct Gone;

impl Write for Gone {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn an_answer_is_written_whole_or_said_to_have_broken_off() {
    let mut client = Vec::new();
    assert!(wrote(written(true), &mut client));
    assert_eq!(client, b"abcd");
    let mut client = Vec::new();
    assert!(!wrote(written(false), &mut client));
    assert_eq!(client, b"abcd");
    assert!(!wrote(written(true), &mut Gone));
}
