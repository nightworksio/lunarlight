use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use http::StatusCode;
use http::header::CONTENT_LENGTH;
use lunarlight_testkit::{StoppedTimer, answered};

use super::*;
use crate::testing::kind;
use crate::{Body, BodyError, BodyStream, Limits, StreamBounds, Unread};

/// A body of one piece, `ab`, and how often its host was asked for more.
struct Asked(Arc<AtomicUsize>);

impl BodySource for Asked {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        let first = self.0.fetch_add(1, Ordering::SeqCst) == 0;
        Poll::Ready(first.then(|| Ok(b"ab".to_vec())))
    }
}

/// How many bytes its body has: a handler the tests of a handed-over body
/// read one by as well.
pub(crate) async fn measured(mut body: BodyStream) -> Result<String, BodyError> {
    while body.piece().await?.is_some() {}
    Ok(body.read().to_string())
}

/// An application that reads a body of at most four bytes piece by piece at
/// `/measured` and under its fallback, and whole at `/echo`.
fn app() -> App<()> {
    let bounds = StreamBounds::new(4, Duration::from_secs(1));
    App::new(())
        .limits(Limits::new().body(1).reading(bounds))
        .post("/measured", measured)
        .unwrap()
        .post("/echo", |body: Body| async move { body.into_vec() })
        .unwrap()
        .fallback(measured)
        .unwrap()
}

/// The answer of `app` to a `POST` of `path`, said to be `length` long, let in
/// by `admits`, and how often its body was asked for.
fn posted(
    app: &App<()>,
    path: &str,
    length: Option<&str>,
    admits: Option<Admits<'_>>,
) -> (Response, usize) {
    let asked = Arc::new(AtomicUsize::new(0));
    let mut request = Request::post(path);
    if let Some(length) = length {
        request = request.header(CONTENT_LENGTH, length);
    }
    let request = request.body(Asked(Arc::clone(&asked))).unwrap();
    let answer = answered(app.answer_pieces(request, StoppedTimer::default(), admits)).unwrap();
    (answer, asked.load(Ordering::SeqCst))
}

#[test]
fn what_a_body_is_held_to_is_told_either_way() {
    let read = StreamBounds::new(4, Duration::from_secs(1));
    let written = StreamBounds::new(5, Duration::from_secs(2));
    let app = App::new(()).limits(Limits::new().reading(read).writing(written));
    assert_eq!((app.most_read(), app.most_written()), (read, written));
}

#[test]
fn what_reads_its_body_piece_by_piece_is_told_from_the_rest() {
    let reads = |app: &App<()>, method: &str, path: &str| {
        let request = Request::builder().method(method).uri(path).body(());
        app.reads_pieces(&request.unwrap().into_parts().0)
    };
    let app = app();
    assert!(reads(&app, "POST", "/measured"));
    assert!(reads(&app, "GET", "/elsewhere"));
    assert!(!reads(&app, "POST", "/echo"));
    assert!(!reads(&app, "GET", "/measured"));
    let whole = App::new(())
        .fallback(|body: Body| async move { body.into_vec() })
        .unwrap();
    assert!(!reads(&whole, "GET", "/elsewhere"));
    assert!(!reads(&App::new(()), "GET", "/elsewhere"));
}

#[test]
fn a_body_is_read_past_the_limit_of_those_read_whole_and_as_it_is_asked_for() {
    for path in ["/measured", "/elsewhere"] {
        for length in [None, Some("2")] {
            let (answer, asked) = posted(&app(), path, length, None);
            assert_eq!(answer.body(), b"2", "{path}");
            assert_eq!(asked, 2, "{path}");
        }
    }
}

#[test]
fn a_body_said_to_be_past_its_bound_reaches_no_handler() {
    let (answer, asked) = posted(&app(), "/measured", Some("5"), None);
    assert_eq!(answer.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(kind(&answer), "too_large");
    assert_eq!(asked, 0);
    let (answer, _) = posted(&app(), "/measured", Some("4"), None);
    assert_eq!(kind(&answer), "body_shorter");
}

#[test]
fn a_request_that_is_not_let_in_costs_none_of_its_body() {
    let refused = |_: &Parts| Err(crate::Refusal::NotFound);
    let (answer, asked) = posted(&app(), "/measured", None, Some(&refused));
    assert_eq!((answer.status(), asked), (StatusCode::NOT_FOUND, 0));
}

#[test]
fn a_body_nobody_read_is_refused_where_its_handler_takes_it_whole() {
    let (answer, asked) = posted(&app(), "/echo", None, None);
    assert_eq!((answer.status(), asked), (StatusCode::BAD_REQUEST, 0));
    assert_eq!(kind(&answer), "broken");
}

#[test]
fn a_body_its_host_read_whole_is_handed_over_all_the_same() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    let app = App::new(())
        .post("/kept", move |mut body: BodyStream| {
            let kept = Arc::clone(&kept);
            async move {
                while let Some(piece) = body.piece().await? {
                    kept.lock().unwrap().push(piece);
                }
                Ok::<_, BodyError>(StatusCode::NO_CONTENT)
            }
        })
        .unwrap();
    let request = Request::post("/kept").body(b"abc".to_vec()).unwrap();
    let answer = answered(app.answer(request)).unwrap();
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
    assert_eq!(*seen.lock().unwrap(), [b"abc".to_vec()]);
}
