use std::sync::Mutex;
use std::task::Waker;
use std::time::Duration;

use http::header::CONTENT_ENCODING;
use lunarlight_log::Line;
use lunarlight_testkit::{Counted, StoppedClock, StoppedTimer, answered, poll_with};

use super::*;
use crate::testing::{incoming, response};
use crate::{App, Limits, TestHost};

/// How long the tests' answers may take.
const WITHIN: Duration = Duration::from_secs(10);

/// The means to answer with at most `most` bytes, as a handler is handed it.
fn means(most: u64) -> AnswerStream {
    let limits = Limits::new().writing(StreamBounds::new(most, WITHIN));
    let asked = incoming(&[], b"", limits);
    AnswerStream::extract(&asked, &Arc::new(())).unwrap()
}

/// The next bytes of `writing`, as text.
fn next(writing: &mut PiecesWriting) -> Poll<Option<Result<String, BodyFault>>> {
    let mut context = Context::from_waker(Waker::noop());
    writing.poll_piece(&mut context).map(|piece| {
        piece.map(|piece| piece.map(|piece| String::from_utf8(piece.into_vec()).unwrap()))
    })
}

/// The piece `text`, as a host sends it.
fn piece(text: &str) -> Poll<Option<Result<String, BodyFault>>> {
    Poll::Ready(Some(Ok(text.to_owned())))
}

/// The end of a whole answer.
const ENDED: Poll<Option<Result<String, BodyFault>>> = Poll::Ready(None);

/// What `writer` says of `text`, written at once.
fn sent(writer: &mut PieceWriter, text: &str) -> Poll<Result<(), BodyFault>> {
    poll_with(std::pin::pin!(writer.send(text)).as_mut(), Waker::noop())
}

/// `pieces`, timed by a clock no test advances.
fn writing(pieces: Pieces) -> PiecesWriting {
    pieces.writing(StoppedTimer::default())
}

#[test]
fn an_answer_is_sent_as_it_is_written_and_ends_once_its_writer_says() {
    let (mut writer, pieces) = means(9).channel(1);
    let mut writing = writing(pieces);
    assert_eq!(next(&mut writing), Poll::Pending);
    assert_eq!(sent(&mut writer, "ab"), Poll::Ready(Ok(())));
    assert_eq!(next(&mut writing), piece("ab"));
    assert_eq!(sent(&mut writer, "cd"), Poll::Ready(Ok(())));
    assert_eq!(writer.end(), Ok(()));
    assert_eq!(next(&mut writing), piece("cd"));
    assert_eq!(next(&mut writing), ENDED);
    assert_eq!(next(&mut writing), ENDED);
}

#[test]
fn an_answer_whose_writer_went_unended_breaks_off_after_what_it_wrote() {
    let (mut writer, pieces) = means(9).channel(2);
    let mut writing = writing(pieces);
    assert_eq!(sent(&mut writer, "ab"), Poll::Ready(Ok(())));
    drop(writer);
    assert_eq!(next(&mut writing), piece("ab"));
    let broken = Poll::Ready(Some(Err(BodyFault::Broken)));
    assert_eq!(next(&mut writing), broken);
    assert_eq!(next(&mut writing), ENDED);
}

#[test]
fn a_writer_waits_for_a_client_that_reads_slowly_and_is_told_that_it_went() {
    let (mut writer, pieces) = means(9).channel(1);
    let mut writing = writing(pieces);
    assert_eq!(sent(&mut writer, "ab"), Poll::Ready(Ok(())));
    let (counted, waker) = Counted::waker();
    {
        let mut waits = std::pin::pin!(writer.send("cd"));
        assert_eq!(poll_with(waits.as_mut(), &waker), Poll::Pending);
        assert_eq!(next(&mut writing), piece("ab"));
        assert_eq!(counted.woken(), 1);
        assert_eq!(poll_with(waits.as_mut(), &waker), Poll::Ready(Ok(())));
    }
    assert!(!writer.is_gone());
    drop(writing);
    assert!(writer.is_gone());
    assert_eq!(sent(&mut writer, "e"), Poll::Ready(Err(BodyFault::Gone)));
}

#[test]
fn a_piece_that_was_sent_is_not_sent_again_by_asking_once_more() {
    let (mut writer, pieces) = means(9).channel(4);
    let mut writing = writing(pieces);
    {
        let mut sending = std::pin::pin!(writer.send("ab"));
        for _ in 0..2 {
            let asked = poll_with(sending.as_mut(), Waker::noop());
            assert_eq!(asked, Poll::Ready(Ok(())));
        }
    }
    assert_eq!(writer.end(), Ok(()));
    assert_eq!(next(&mut writing), piece("ab"));
    assert_eq!(next(&mut writing), ENDED);
}

#[test]
fn an_answer_is_held_to_its_size() {
    let too_large = Poll::Ready(Err(BodyFault::TooLarge { most: 3 }));
    let (mut writer, pieces) = means(3).channel(4);
    assert_eq!(sent(&mut writer, "ab"), Poll::Ready(Ok(())));
    assert_eq!(sent(&mut writer, "cd"), too_large);
    // What was not written counts for nothing.
    assert_eq!(sent(&mut writer, "c"), Poll::Ready(Ok(())));
    assert_eq!(sent(&mut writer, "d"), too_large);
    drop(pieces);
}

#[test]
fn an_answer_is_held_to_its_time() {
    let clock = StoppedClock::default();
    let (mut writer, pieces) = means(9).channel(4);
    let mut writing = pieces.writing(StoppedTimer::new(&clock));
    assert_eq!(sent(&mut writer, "ab"), Poll::Ready(Ok(())));
    assert_eq!(next(&mut writing), piece("ab"));
    clock.advance(WITHIN);
    assert_eq!(sent(&mut writer, "cd"), Poll::Ready(Ok(())));
    let late = Poll::Ready(Some(Err(BodyFault::Late)));
    assert_eq!(next(&mut writing), late);
    assert_eq!(next(&mut writing), ENDED);
}

#[test]
fn a_writer_tells_how_many_bytes_are_left_of_the_length_it_said() {
    let (mut unsaid, _pieces) = means(9).channel(9);
    assert_eq!(sent(&mut unsaid, "ab"), Poll::Ready(Ok(())));
    assert_eq!(unsaid.left(), None);
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&told);
    let pieces = means(9).sized(9, 5, |mut writer| async move {
        for text in ["", "ab", "cde"] {
            writer.send(text).await?;
            kept.lock().unwrap().push(writer.left());
        }
        writer.end()
    });
    let mut writing = writing(pieces);
    assert!(next(&mut writing).is_ready());
    assert_eq!(*told.lock().unwrap(), [Some(5), Some(3), Some(0)]);
}

#[test]
fn an_answer_whose_client_takes_nothing_is_late_all_the_same() {
    let clock = StoppedClock::default();
    let (mut writer, pieces) = means(9).channel(4);
    let mut writing = pieces.writing(StoppedTimer::new(&clock));
    assert_eq!(sent(&mut writer, "ab"), Poll::Ready(Ok(())));
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(writing.poll_late(&mut context), Poll::Pending);
    clock.advance(WITHIN);
    let late = Poll::Ready(BodyFault::Late);
    assert_eq!(writing.poll_late(&mut context), late);
    // It ended there, and nothing of it is sent after.
    assert_eq!(next(&mut writing), ENDED);
}

#[test]
fn an_answer_that_says_its_length_is_held_to_it() {
    let faults = Arc::new(Mutex::new(Vec::new()));
    for (length, pieces) in [(4, ["ab", "cd"]), (3, ["ab", "cd"]), (5, ["ab", "cd"])] {
        let said = Arc::clone(&faults);
        let answer = means(9).sized(4, length, |mut writer| async move {
            let wrote = async {
                for piece in pieces {
                    writer.send(piece).await?;
                }
                writer.end()
            };
            let wrote = wrote.await;
            said.lock().unwrap().push(wrote);
            wrote
        });
        let head = answer.headers.get(CONTENT_LENGTH).unwrap();
        assert_eq!(head, &HeaderValue::from(length));
        let mut writing = writing(answer);
        let mut ended = next(&mut writing);
        for _ in pieces {
            if matches!(ended, Poll::Ready(Some(Ok(_)))) {
                ended = next(&mut writing);
            }
        }
        let whole = length == 4;
        assert_eq!(ended == ENDED, whole, "{length}: {ended:?}");
    }
    let faults = faults.lock().unwrap();
    assert_eq!(
        *faults,
        [Ok(()), Err(BodyFault::Longer), Err(BodyFault::Shorter)]
    );
}

#[test]
fn what_writes_an_answer_runs_as_it_is_sent_and_goes_with_its_client() {
    let held = Arc::new(());
    let kept = Arc::clone(&held);
    let answer = means(9).produced(1, |mut writer| async move {
        for piece in ["a", "b", "c"] {
            writer.send(piece).await?;
        }
        drop(kept);
        writer.end()
    });
    let mut writing = writing(answer);
    assert_eq!(next(&mut writing), piece("a"));
    assert_eq!(Arc::strong_count(&held), 2);
    drop(writing);
    assert_eq!(Arc::strong_count(&held), 1);
}

#[test]
fn an_answer_whose_writing_panicked_breaks_off() {
    let answer = means(9).produced(2, |mut writer| async move {
        writer.send("ab").await?;
        assert!(writer.is_gone(), "the row is missing");
        writer.end()
    });
    let mut writing = writing(answer);
    assert_eq!(next(&mut writing), piece("ab"));
    let broken = Poll::Ready(Some(Err(BodyFault::Broken)));
    assert_eq!(next(&mut writing), broken);
}

#[test]
fn an_answer_says_what_it_is() {
    let (_writer, pieces) = means(9).channel(1);
    let head = response(pieces);
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()[CONTENT_TYPE], "application/octet-stream");
    assert_eq!(head.headers().len(), 1);
    let (_writer, pieces) = means(9).channel(1);
    let csv = HeaderValue::from_static("text/csv");
    let gzip = HeaderValue::from_static("gzip");
    let head = response(pieces.media(csv).header(CONTENT_ENCODING, gzip));
    assert_eq!(head.headers()[CONTENT_TYPE], "text/csv");
    assert_eq!(head.headers()[CONTENT_ENCODING], "gzip");
    assert!(Pieces::held_by(&head).is_some());
    assert!(Pieces::held_by(&head).is_none(), "it is taken once");
    let (_writer, pieces) = means(9).channel(1);
    let part = response(pieces.status(StatusCode::PARTIAL_CONTENT));
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
}

#[test]
fn why_an_answer_broke_off_is_a_line_of_its_request_s() {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&lines);
    let app = App::new(())
        .log(move |line: &Line| kept.lock().unwrap().push(line.to_string()))
        .get("/half", |answer: AnswerStream| async move {
            answer.produced(1, |mut writer| async move { writer.send("ab").await })
        })
        .unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let answer = host.get("/half").answer().unwrap();
    answer.status(200).unwrap().text("ab").unwrap();
    assert_eq!(answer.broke_off(), Some(BodyFault::Broken));
    let lines = lines.lock().unwrap();
    let said = lines.last().unwrap();
    assert!(
        said.contains("the answer broke off: the body broke off before its end"),
        "{said}"
    );
}

#[test]
fn an_answer_and_its_writer_show_how_much_and_none_of_it() {
    let means = means(9);
    let bounds = StreamBounds::new(9, WITHIN);
    assert_eq!(
        format!("{means:?}"),
        format!("AnswerStream {{ bounds: {bounds:?}, .. }}")
    );
    let (mut writer, pieces) = means.channel(2);
    assert_eq!(sent(&mut writer, "hunter2"), Poll::Ready(Ok(())));
    assert_eq!(
        format!("{writer:?}"),
        "PieceWriter { written: 7, length: None, .. }"
    );
    let shown = "Pieces { waiting: 1, produced: false, .. }";
    assert_eq!(format!("{pieces:?}"), shown);
    assert_eq!(
        format!("{:?}", writing(pieces)),
        format!("PiecesWriting {{ pieces: {shown}, .. }}")
    );
}

#[test]
fn a_whole_answer_is_its_one_piece_shared_and_said_long() {
    let bytes: Arc<[u8]> = Arc::from(&b"abcdef"[..]);
    let pieces = means(9).whole(Piece::shared(Arc::clone(&bytes), 1..4));
    let head_of = |pieces: Pieces| {
        let mut writing = writing(pieces);
        let first = next(&mut writing);
        (first, next(&mut writing))
    };
    assert_eq!(head_of(pieces), (piece("bcd"), ENDED));
    let head = response(means(9).whole(Piece::from(&b"abc"[..])));
    assert_eq!(head.headers()[CONTENT_LENGTH], "3");
    let empty = means(9).whole(Piece::from(Vec::new()));
    assert_eq!(head_of(empty), (ENDED, ENDED));
    let longer = means(2).whole(Piece::shared(bytes, 0..3));
    let broken = Poll::Ready(Some(Err(BodyFault::Broken)));
    assert_eq!(head_of(longer).0, broken);
}

#[test]
fn a_shared_piece_is_written_as_a_piece_of_its_own_is() {
    let (mut writer, pieces) = means(4).channel(2);
    let mut writing = writing(pieces);
    let shared = |text: &'static str| Piece::from(text.as_bytes());
    let sending = |writer: &mut PieceWriter, piece: Piece| {
        poll_with(
            std::pin::pin!(writer.send_piece(piece)).as_mut(),
            Waker::noop(),
        )
    };
    assert_eq!(sending(&mut writer, shared("ab")), Poll::Ready(Ok(())));
    assert_eq!(next(&mut writing), piece("ab"));
    let over = Poll::Ready(Err(BodyFault::TooLarge { most: 4 }));
    assert_eq!(sending(&mut writer, shared("cde")), over);
}

#[test]
fn a_handler_is_handed_the_means_to_stream_where_its_host_streams() {
    let app = || {
        let file = |answer: Option<AnswerStream>| async move {
            match answer {
                Some(answer) => answer.whole(Piece::from(&b"streamed"[..])).answer(),
                None => "whole".answer(),
            }
        };
        App::new(()).get("/file", file).unwrap()
    };
    let host = answered(TestHost::start(app())).unwrap().unwrap();
    let streamed = host.get("/file").answer().unwrap();
    streamed.status(200).unwrap().text("streamed").unwrap();
    let whole = answered(app().start(crate::Runs::nothing()))
        .unwrap()
        .unwrap();
    let request = http::Request::get("/file").body(Vec::new()).unwrap();
    let answer = answered(whole.answer(request)).unwrap();
    assert_eq!(answer.body(), b"whole");
    assert!(Pieces::held_by(&answer).is_none());
}
