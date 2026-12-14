use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::HeaderValue;
use lunarlight_moth::{Limits, Stage};
use lunarlight_port::poll_once;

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
    assert_eq!(now(read(body, None)).unwrap(), b"hello, world");
    assert_eq!(asked.load(Ordering::SeqCst), 4, "three frames and the end");
}

#[test]
fn a_body_is_read_a_byte_past_its_limit_and_no_further() {
    let (body, asked) = Frames::of(&["abc", "defgh", "ijk"]);
    assert_eq!(now(read(body, Some(5))).unwrap(), b"abcdef");
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    let (body, asked) = Frames::of(&["abcdef", "g"]);
    assert_eq!(now(read(body, Some(5))).unwrap(), b"abcdef");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    let (body, _) = Frames::of(&["abcde"]);
    assert_eq!(now(read(body, Some(5))).unwrap(), b"abcde");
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
    assert_eq!(now(read(body, None)).unwrap(), b"body");
}

#[test]
fn a_body_that_cannot_be_read_is_its_own_error() {
    let frames = VecDeque::from([Ok(Frame::data(Bytes::from_static(b"half"))), Err(Cut)]);
    let (body, _) = Frames::framed(frames);
    let refused = now(read(body, None)).unwrap_err();
    assert_eq!(refused.to_string(), "the client went away");
}

/// Whether a header of `length` announces more than `most`.
fn announced(length: &str, most: Option<usize>) -> bool {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_LENGTH, HeaderValue::from_str(length).unwrap());
    announces_more(&headers, most)
}

#[test]
fn a_length_announced_past_the_limit_is_told_before_the_body_is_read() {
    assert!(announced("6", Some(5)));
    assert!(!announced("5", Some(5)));
    assert!(!announced("6", None));
    assert!(!announced("many", Some(5)));
    assert!(!announces_more(&HeaderMap::new(), Some(0)));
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
fn opened(response: Response<Whole>) -> (StatusCode, Vec<u8>) {
    let status = response.status();
    let (body, _) = now(read_whole(response.into_body()));
    (status, body)
}

/// The bytes of `body`, and how many frames held them.
async fn read_whole(body: Whole) -> (Vec<u8>, usize) {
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
    let (status, echoed) = opened(now(respond(&app, posted(body, &[]))));
    assert_eq!(status, StatusCode::OK);
    assert_eq!(echoed, b"abcde");
}

#[test]
fn a_body_past_the_limit_is_refused_by_the_application() {
    let app = echo(5);
    let (body, asked) = Frames::of(&["abc", "def", "ghi"]);
    let response = now(respond(&app, posted(body, &[])));
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert!(response.headers().contains_key("x-request-id"));
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn a_body_announced_past_the_limit_is_not_read_and_is_refused() {
    let app = echo(5);
    let (body, asked) = Frames::of(&["abcdef"]);
    let response = now(respond(&app, posted(body, &[("content-length", "6")])));
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn a_body_of_an_application_without_a_limit_is_read_whole() {
    let app = echo(5).without(Stage::BodyLimit);
    let (body, _) = Frames::of(&["abc", "def", "ghi"]);
    let request = posted(body, &[("content-length", "9")]);
    let (status, echoed) = opened(now(respond(&app, request)));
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
    let response = now(respond(&app, posted(body, &[])));
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(response.body().is_end_stream());
    assert_eq!(reached.load(Ordering::SeqCst), 0);
}

#[test]
fn a_whole_body_is_one_frame_of_its_exact_length() {
    let body = Whole::new(b"hello".to_vec());
    assert!(!body.is_end_stream());
    assert_eq!(body.size_hint().exact(), Some(5));
    assert_eq!(now(read_whole(body)), (b"hello".to_vec(), 1));
    let empty = Whole::new(Vec::new());
    assert!(empty.is_end_stream());
    assert_eq!(empty.size_hint().exact(), Some(0));
    assert_eq!(now(read_whole(empty)), (Vec::new(), 0));
}
