use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Waker;
use std::time::Duration;

use http::HeaderValue;
use http::header::CONTENT_LENGTH;
use lunarlight_testkit::{StoppedClock, StoppedTimer};

use super::*;
use crate::Limits;
use crate::testing::incoming;

/// How long the tests' bodies are waited for.
const WITHIN: Duration = Duration::from_secs(10);

/// A piece as a host hands it over, or that there is none yet.
type Handed = Option<Result<&'static str, Unread>>;

/// A host's body: each piece once, then its end; and how often it was asked.
struct Host {
    pieces: VecDeque<Handed>,
    asked: Arc<AtomicUsize>,
}

impl BodySource for Host {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        match self.pieces.pop_front() {
            None => Poll::Ready(None),
            Some(None) => Poll::Pending,
            Some(Some(piece)) => Poll::Ready(Some(piece.map(Vec::from))),
        }
    }
}

/// The body a test reads, the clock it is timed by, and how often its host was
/// asked for a piece.
struct Bench {
    body: BodyStream,
    clock: StoppedClock,
    asked: Arc<AtomicUsize>,
}

impl Bench {
    /// A body of `pieces`, held to `most` bytes, whose request says it is
    /// `announced` long.
    fn of(pieces: &[Handed], most: u64, announced: Option<&'static str>) -> Self {
        let clock = StoppedClock::default();
        let asked = Arc::new(AtomicUsize::new(0));
        let source = Host {
            pieces: pieces.iter().copied().collect(),
            asked: Arc::clone(&asked),
        };
        let bounds = StreamBounds::new(most, WITHIN);
        let arriving = Arriving::new(source, bounds, StoppedTimer::new(&clock));
        let headers = announced
            .map(|length| (CONTENT_LENGTH, HeaderValue::from_static(length)))
            .into_iter()
            .collect();
        Self {
            body: BodyStream::new(arriving, &headers, most),
            clock,
            asked,
        }
    }

    /// Its next piece, as text, where there is one yet.
    fn next(&mut self) -> Poll<Result<Option<String>, BodyFault>> {
        let mut context = Context::from_waker(Waker::noop());
        let polled = self.body.poll_piece(&mut context);
        polled.map_ok(|piece| piece.map(|piece| String::from_utf8(piece).unwrap()))
    }

    /// How often its host was asked.
    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

/// The piece `text`, as a handler reads it.
fn piece(text: &str) -> Poll<Result<Option<String>, BodyFault>> {
    Poll::Ready(Ok(Some(text.to_owned())))
}

/// The end of a body that is whole.
const ENDED: Poll<Result<Option<String>, BodyFault>> = Poll::Ready(Ok(None));

/// A body that ended in `fault`.
const fn faulty(fault: BodyFault) -> Poll<Result<Option<String>, BodyFault>> {
    Poll::Ready(Err(fault))
}

#[test]
fn a_body_is_read_a_piece_at_a_time_as_it_is_asked_for() {
    let pieces = [Some(Ok("ab")), None, Some(Ok("")), Some(Ok("cde"))];
    let mut bench = Bench::of(&pieces, 5, Some("5"));
    assert_eq!(bench.asked(), 0);
    assert_eq!(bench.body.announced(), Some(5));
    assert_eq!(bench.next(), piece("ab"));
    assert_eq!((bench.asked(), bench.body.read()), (1, 2));
    assert_eq!(bench.next(), Poll::Pending);
    assert_eq!(bench.next(), piece(""));
    assert_eq!(bench.next(), piece("cde"));
    assert_eq!(bench.body.read(), 5);
    assert_eq!(bench.next(), ENDED);
    // Its host is not asked again once it ended.
    assert_eq!(bench.next(), ENDED);
    assert_eq!(bench.asked(), 5);
}

#[test]
fn a_body_past_its_bound_is_refused_at_the_piece_that_passes_it() {
    let too_large = BodyFault::TooLarge { most: 4 };
    let mut bench = Bench::of(&[Some(Ok("abcd")), Some(Ok("e"))], 4, None);
    assert_eq!(bench.next(), piece("abcd"));
    assert_eq!(bench.next(), faulty(too_large));
    assert_eq!(bench.next(), faulty(too_large));
    assert_eq!(bench.asked(), 2);
}

#[test]
fn a_body_said_to_be_past_its_bound_is_not_read() {
    let mut bench = Bench::of(&[Some(Ok("ab"))], 4, Some("5"));
    assert_eq!(bench.next(), faulty(BodyFault::TooLarge { most: 4 }));
    assert_eq!(bench.asked(), 0);
}

#[test]
fn a_handler_holds_a_body_to_less_than_its_application_and_never_to_more() {
    for (most, held) in [(2, 2), (4, 4), (9, 4)] {
        let bench = Bench::of(&[Some(Ok("abcde"))], 4, None);
        let mut bench = Bench {
            body: bench.body.at_most(most),
            ..bench
        };
        assert_eq!(bench.next(), faulty(BodyFault::TooLarge { most: held }));
    }
}

#[test]
fn a_body_that_is_not_as_long_as_it_said_is_refused() {
    let mut bench = Bench::of(&[Some(Ok("ab"))], 9, Some("3"));
    assert_eq!(bench.next(), piece("ab"));
    assert_eq!(bench.next(), faulty(BodyFault::Shorter));
    assert_eq!(bench.next(), faulty(BodyFault::Shorter));
    let mut bench = Bench::of(&[Some(Ok("abcd"))], 9, Some("3"));
    assert_eq!(bench.next(), faulty(BodyFault::Longer));
}

#[test]
fn a_body_that_breaks_off_or_that_its_host_gave_up_on_is_refused_so() {
    for (unread, fault) in [
        (Unread::Broken, BodyFault::Broken),
        (Unread::Late, BodyFault::Late),
    ] {
        let mut bench = Bench::of(&[Some(Ok("ab")), Some(Err(unread))], 9, None);
        assert_eq!(bench.next(), piece("ab"));
        assert_eq!(bench.next(), faulty(fault));
        assert_eq!(bench.next(), faulty(fault));
    }
}

#[test]
fn a_body_is_late_once_its_time_is_over_whatever_came_of_it() {
    let mut bench = Bench::of(&[Some(Ok("ab")), None, Some(Ok("c"))], 9, None);
    assert_eq!(bench.next(), piece("ab"));
    assert_eq!(bench.next(), Poll::Pending);
    bench.clock.advance(WITHIN);
    assert_eq!(bench.next(), faulty(BodyFault::Late));
    assert_eq!(bench.asked(), 2);
}

#[test]
fn a_body_there_whole_is_one_piece_and_an_empty_one_none() {
    for (body, first) in [("abc", piece("abc")), ("", ENDED)] {
        let arriving = Arriving::whole(body.into());
        let mut bench = Bench {
            body: BodyStream::new(arriving, &HeaderMap::new(), 9),
            ..Bench::of(&[], 0, None)
        };
        assert_eq!(bench.next(), first);
        assert_eq!(bench.next(), ENDED);
    }
}

#[test]
fn a_body_is_taken_once() {
    let mut asked = incoming(&[], b"", Limits::new());
    let context = Arc::new(());
    let unwired = Refusal::Unwired {
        need: BodyStream::need(),
    };
    let taken = BodyStream::extract(&asked, &context);
    assert_eq!(taken.unwrap_err(), unwired);
    let bench = Bench::of(&[Some(Ok("ab"))], 9, None);
    asked.extensions_mut().insert(Slot::of(bench.body));
    assert!(BodyStream::extract(&asked, &context).is_ok());
    let again = BodyStream::extract(&asked, &context);
    assert_eq!(again.unwrap_err(), unwired);
}

#[test]
fn a_body_shows_how_much_was_read_and_none_of_it() {
    let mut bench = Bench::of(&[Some(Ok("hunter2"))], 9, Some("7"));
    assert_eq!(bench.next(), piece("hunter2"));
    assert_eq!(
        format!("{:?}", bench.body),
        "BodyStream { announced: Some(7), most: 9, read: 7, ended: None, .. }"
    );
}
