use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::{HeaderMap, HeaderValue, StatusCode};
use lunarlight_moth::{Limits, Stage, StreamBounds, conformance};
use lunarlight_testkit::answered;
use tokio::sync::watch;

use super::*;

/// Why a test's body could not be read.
#[derive(Debug)]
struct Cut;

impl fmt::Display for Cut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the client went away")
    }
}

impl std::error::Error for Cut {}

/// A body of frames that are each ready, which counts how often it is
/// asked for one.
struct Frames {
    frames: VecDeque<Result<Frame<Bytes>, Cut>>,
    asked: Arc<AtomicUsize>,
}

impl Frames {
    /// A body of a frame of each of `chunks`, and how often it was asked.
    fn of(chunks: &[&str]) -> (Self, Arc<AtomicUsize>) {
        let frames = chunks
            .iter()
            .map(|chunk| Ok(Frame::data(Bytes::copy_from_slice(chunk.as_bytes()))))
            .collect();
        Self::framed(frames)
    }

    fn framed(frames: VecDeque<Result<Frame<Bytes>, Cut>>) -> (Self, Arc<AtomicUsize>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let body = Self {
            frames,
            asked: Arc::clone(&asked),
        };
        (body, asked)
    }
}

impl Body for Frames {
    type Data = Bytes;
    type Error = Cut;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Cut>>> {
        let this = self.get_mut();
        this.asked.fetch_add(1, Ordering::SeqCst);
        Poll::Ready(this.frames.pop_front())
    }
}

/// Nothing read yet of a body held to `most`, with no length announced.
fn limited(most: Option<usize>) -> Taken {
    Taken::new(most, &HeaderMap::new())
}

/// How long the tests' bodies have to arrive.
const SECOND: Duration = Duration::from_secs(1);

/// What carries on the answers of a connection: these hold none, so
/// whether the process stops is never asked.
fn carrying() -> Carrying {
    let held = Arc::new(Places::new(1));
    Carrying::new(
        watch::channel(false).1,
        SECOND,
        SECOND,
        held,
        Wakes::none(),
        Notes::new(),
    )
}

/// What `future`, which waits for nothing, answers.
fn now<F: std::future::Future>(future: F) -> F::Output {
    answered(future).unwrap()
}

#[test]
fn a_body_is_read_whole_where_there_is_no_limit() {
    let (body, asked) = Frames::of(&["hello, ", "", "world"]);
    assert_eq!(now(read(body, limited(None))).unwrap(), b"hello, world");
    assert_eq!(asked.load(Ordering::SeqCst), 4, "three frames and the end");
}

#[test]
fn a_body_is_read_a_byte_past_its_limit_and_no_further() {
    let (body, asked) = Frames::of(&["abc", "defgh", "ijk"]);
    assert_eq!(now(read(body, limited(Some(5)))).unwrap(), b"abcdef");
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    let (body, asked) = Frames::of(&["abcdef", "g"]);
    assert_eq!(now(read(body, limited(Some(5)))).unwrap(), b"abcdef");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    let (body, _) = Frames::of(&["abcde"]);
    assert_eq!(now(read(body, limited(Some(5)))).unwrap(), b"abcde");
}

#[test]
fn trailers_are_no_part_of_a_body() {
    let mut trailers = HeaderMap::new();
    trailers.insert("x-checksum", HeaderValue::from_static("abc"));
    let frames = VecDeque::from([
        Ok(Frame::data(Bytes::from_static(b"body"))),
        Ok(Frame::trailers(trailers)),
    ]);
    let (body, _) = Frames::framed(frames);
    assert_eq!(now(read(body, limited(None))).unwrap(), b"body");
}

#[test]
fn a_body_that_cannot_be_read_is_its_own_error() {
    let frames = VecDeque::from([Ok(Frame::data(Bytes::from_static(b"half"))), Err(Cut)]);
    let (body, _) = Frames::framed(frames);
    let refused = now(read(body, limited(None))).unwrap_err();
    assert_eq!(refused.to_string(), "the client went away");
}

/// An application that echoes what it is sent, reading at most `most`
/// bytes of a body.
fn echo(most: usize) -> App<()> {
    App::new(())
        .limits(Limits::new().body(most))
        .post("/echo", |body: lunarlight_moth::Body| async move {
            body.into_vec()
        })
        .unwrap()
}

/// A `POST` to `/echo` of `body`, with the headers `headers`.
fn posted<B>(body: B, headers: &[(&'static str, &str)]) -> Request<B> {
    let mut request = Request::post("/echo");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(body).unwrap()
}

/// The status of `response` and its body, read whole.
fn opened(response: Response<Sent>) -> (StatusCode, Vec<u8>) {
    let status = response.status();
    let (body, _) = now(read_whole(response.into_body()));
    (status, body)
}

/// The bytes of `body`, and how many frames held them.
async fn read_whole(body: Sent) -> (Vec<u8>, usize) {
    let mut body = pin!(body);
    let (mut bytes, mut frames) = (Vec::new(), 0_usize);
    while let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await {
        bytes.extend_from_slice(&frame.unwrap().into_data().unwrap());
        frames = frames.saturating_add(1);
    }
    (bytes, frames)
}

#[test]
fn a_body_within_the_limit_is_handed_to_the_application() {
    let app = echo(5);
    let (body, _) = Frames::of(&["ab", "cde"]);
    let (status, echoed) = opened(now(respond(&app, posted(body, &[]), &carrying())));
    assert_eq!(status, StatusCode::OK);
    assert_eq!(echoed, b"abcde");
}

#[test]
fn a_body_past_the_limit_is_refused_by_the_application() {
    let app = echo(5);
    let (body, asked) = Frames::of(&["abc", "def", "ghi"]);
    let response = now(respond(&app, posted(body, &[]), &carrying()));
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert!(response.headers().contains_key("x-request-id"));
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn a_body_announced_past_the_limit_is_not_read_and_is_refused() {
    let app = echo(5);
    let (body, asked) = Frames::of(&["abcdef"]);
    let response = now(respond(
        &app,
        posted(body, &[("content-length", "6")]),
        &carrying(),
    ));
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn a_body_of_an_application_without_a_limit_is_read_whole() {
    let app = echo(5).without(Stage::BodyLimit);
    let (body, _) = Frames::of(&["abc", "def", "ghi"]);
    let request = posted(body, &[("content-length", "9")]);
    let (status, echoed) = opened(now(respond(&app, request, &carrying())));
    assert_eq!(status, StatusCode::OK);
    assert_eq!(echoed, b"abcdefghi");
}

#[test]
fn a_body_that_cannot_be_read_is_answered_400_and_reaches_no_handler() {
    let reached = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reached);
    let app = App::new(())
        .post("/echo", move || {
            counted.fetch_add(1, Ordering::SeqCst);
            async { "handled" }
        })
        .unwrap();
    let frames = VecDeque::from([Ok(Frame::data(Bytes::from_static(b"half"))), Err(Cut)]);
    let (body, _) = Frames::framed(frames);
    let response = now(respond(&app, posted(body, &[]), &carrying()));
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        response.headers()["content-type"],
        "application/problem+json"
    );
    assert!(response.headers().contains_key("x-request-id"));
    assert!(!response.headers().contains_key(CONNECTION));
    let (_, document) = opened(response);
    let document = String::from_utf8(document).unwrap();
    assert!(document.contains(r#""kind":"broken""#), "{document}");
    assert_eq!(reached.load(Ordering::SeqCst), 0);
}

/// A body whose next frame never arrives.
struct Stuck;

impl Body for Stuck {
    type Data = Bytes;
    type Error = Cut;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Cut>>> {
        Poll::Pending
    }
}

#[tokio::test(start_paused = true)]
async fn a_body_that_does_not_arrive_is_answered_408_and_its_connection_closed() {
    let app = echo(5);
    for (version, closes) in [
        (Version::HTTP_10, true),
        (Version::HTTP_11, true),
        (Version::HTTP_2, false),
    ] {
        let began = tokio::time::Instant::now();
        let mut request = posted(Stuck, &[]);
        *request.version_mut() = version;
        let response = respond(&app, request, &carrying()).await;
        assert_eq!(began.elapsed(), SECOND);
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        let connection = response.headers().get(CONNECTION);
        assert_eq!(connection.is_some_and(|told| told == "close"), closes);
        let (_, document) = opened(response);
        let document = String::from_utf8(document).unwrap();
        assert!(document.contains(r#""kind":"late""#), "{document}");
    }
}

/// What takes every request, which no test of a body it cannot read
/// reaches.
struct Unreached;

impl Ahead for Unreached {
    fn takes(&self, _: &http::Method, _: &str) -> bool {
        true
    }

    fn answer(&self, _: Request<Vec<u8>>) -> Boxed<'_, Response<Vec<u8>>> {
        Box::pin(async { Response::new(b"reached".to_vec()) })
    }
}

#[test]
fn a_platform_s_call_whose_body_cannot_be_read_is_answered_400_and_reaches_nothing() {
    let frames = VecDeque::from([Ok(Frame::data(Bytes::from_static(b"half"))), Err(Cut)]);
    let (body, _) = Frames::framed(frames);
    let response = now(taken(&echo(5), &Unreached, posted(body, &[]), &carrying()));
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(!response.headers().contains_key(CONNECTION));
    let (_, document) = opened(response);
    let document = String::from_utf8(document).unwrap();
    assert!(document.contains(r#""kind":"broken""#), "{document}");
}

#[tokio::test(start_paused = true)]
async fn a_platform_s_call_whose_body_does_not_arrive_is_answered_408_and_closes_in_http_1() {
    let app = echo(5);
    for (version, closes) in [
        (Version::HTTP_10, true),
        (Version::HTTP_11, true),
        (Version::HTTP_2, false),
    ] {
        let began = tokio::time::Instant::now();
        let mut request = posted(Stuck, &[]);
        *request.version_mut() = version;
        let response = taken(&app, &Unreached, request, &carrying()).await;
        assert_eq!(began.elapsed(), SECOND);
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        let connection = response.headers().get(CONNECTION);
        assert_eq!(connection.is_some_and(|told| told == "close"), closes);
        let (_, document) = opened(response);
        let document = String::from_utf8(document).unwrap();
        assert!(document.contains(r#""kind":"late""#), "{document}");
    }
}

#[test]
fn a_whole_body_is_one_frame_of_its_exact_length() {
    let body = Sent::whole(b"hello".to_vec());
    assert!(!body.is_end_stream());
    assert_eq!(body.size_hint().exact(), Some(5));
    assert_eq!(now(read_whole(body)), (b"hello".to_vec(), 1));
    let empty = Sent::whole(Vec::new());
    assert!(empty.is_end_stream());
    assert_eq!(empty.size_hint().exact(), Some(0));
    assert_eq!(now(read_whole(empty)), (Vec::new(), 0));
}

#[test]
fn a_body_shows_its_length_or_its_stream_and_never_its_bytes() {
    assert_eq!(format!("{:?}", Sent::whole(b"hello".to_vec())), "Whole(5)");
    assert_eq!(format!("{:?}", Sent::whole(Vec::new())), "Whole(0)");
    let app = App::new(())
        .events("/events", |stream: lunarlight_moth::EventStream| {
            let (_publisher, events) = stream.channel(4);
            async move { events }
        })
        .unwrap();
    let (body, _) = Frames::of(&[]);
    let request = Request::get("/events").body(body).unwrap();
    let response = now(respond(&app, request, &carrying()));
    let shown = format!("{:?}", response.into_body());
    assert!(shown.starts_with("Streamed(Writing { events: "), "{shown}");
}

/// The routes every host is held to that read a body piece by piece, at most
/// five bytes in a second: `/measured` answers how long it was, and `/copied`
/// sends it back so.
fn streaming() -> App<()> {
    let bounds = StreamBounds::new(5, SECOND);
    let limits = Limits::new().body(1).reading(bounds).writing(bounds);
    conformance::streaming(App::new(()).limits(limits)).unwrap()
}

/// A `POST` of `body` to `path`.
fn streamed<B>(path: &str, body: B) -> Request<B> {
    Request::post(path).body(body).unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_body_its_handler_takes_piece_by_piece_is_read_as_it_asks() {
    let app = streaming();
    let mut trailers = HeaderMap::new();
    trailers.insert("x-checksum", HeaderValue::from_static("abc"));
    let frames = VecDeque::from([
        Ok(Frame::data(Bytes::from_static(b"ab"))),
        Ok(Frame::data(Bytes::from_static(b"cde"))),
        Ok(Frame::trailers(trailers)),
    ]);
    let (body, asked) = Frames::framed(frames);
    let answer = now(respond(&app, streamed("/measured", body), &carrying()));
    assert_eq!(opened(answer), (StatusCode::OK, b"5 bytes".to_vec()));
    assert_eq!(asked.load(Ordering::SeqCst), 4);
    let (body, _) = Frames::framed(VecDeque::from([Err(Cut)]));
    let broken = now(respond(&app, streamed("/measured", body), &carrying()));
    assert_eq!(broken.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test(start_paused = true)]
async fn a_body_that_does_not_come_is_given_up_on_in_its_bounds_time() {
    let app = streaming();
    let began = tokio::time::Instant::now();
    let answer = respond(&app, streamed("/measured", Stuck), &carrying()).await;
    assert_eq!(began.elapsed(), SECOND);
    assert_eq!(answer.status(), StatusCode::REQUEST_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn an_answer_written_piece_by_piece_is_a_frame_each_and_keeps_its_connection() {
    let app = streaming();
    let carrying = carrying();
    let (body, _) = Frames::of(&["ab", "cde"]);
    let answer = respond(&app, streamed("/copied", body), &carrying).await;
    let body = answer.into_body();
    assert!(!body.is_end_stream());
    assert_eq!(body.size_hint().exact(), None);
    let shown = format!("{body:?}");
    assert!(shown.starts_with("Written(PiecesWriting { "), "{shown}");
    // The connection's life waits for an answer nobody takes, and for no
    // longer than it may take.
    let began = tokio::time::Instant::now();
    carrying.holding.outlived(SECOND / 4).await;
    assert_eq!(began.elapsed(), SECOND);
}

#[tokio::test(start_paused = true)]
async fn an_answer_nobody_takes_ends_the_connection_it_has_to_itself() {
    let app = streaming();
    for (version, ends) in [
        (Version::HTTP_10, true),
        (Version::HTTP_11, true),
        (Version::HTTP_2, false),
    ] {
        let carrying = carrying();
        let (body, _) = Frames::of(&["ab", "cde"]);
        let mut request = streamed("/copied", body);
        *request.version_mut() = version;
        let _answer = respond(&app, request, &carrying).await;
        let overdue = tokio::time::timeout(SECOND * 9, carrying.holding.overdue()).await;
        assert_eq!(overdue.is_ok(), ends, "{version:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_answer_written_piece_by_piece_is_read_whole() {
    let app = streaming();
    let (body, _) = Frames::of(&["ab", "cde"]);
    let answer = respond(&app, streamed("/copied", body), &carrying()).await;
    assert_eq!(read_whole(answer.into_body()).await, (b"abcde".to_vec(), 2));
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_broke_off_is_an_error_of_its_body() {
    let app = streaming();
    let (body, _) = Frames::of(&["abcde", "f"]);
    let answer = respond(&app, streamed("/copied", body), &carrying()).await;
    let mut body = pin!(answer.into_body());
    let first = poll_fn(|context| body.as_mut().poll_frame(context)).await;
    assert_eq!(first.unwrap().unwrap().into_data().unwrap(), "abcde");
    let broke = poll_fn(|context| body.as_mut().poll_frame(context)).await;
    assert_eq!(broke.unwrap().unwrap_err(), BodyError::Broken);
}
