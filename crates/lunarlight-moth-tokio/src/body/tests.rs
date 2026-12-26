use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::{HeaderMap, HeaderValue, StatusCode};
use lunarlight_moth::{Limits, Stage};
use lunarlight_port::poll_once;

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
    Carrying::new(watch::channel(false).1, SECOND, held, Notes::new())
}

/// What `future`, which waits for nothing, answers.
fn now<F: std::future::Future>(future: F) -> F::Output {
    let Poll::Ready(answer) = poll_once(future) else {
        panic!("it waits for nothing");
    };
    answer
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
        .post("/echo", |body: lunarlight_moth::Body| async move { body.0 })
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
