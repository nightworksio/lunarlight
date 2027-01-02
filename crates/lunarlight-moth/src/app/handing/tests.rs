use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use http::header::CONTENT_LENGTH;
use http::{Request, StatusCode};
use lunarlight_testkit::{StoppedTimer, answered};

use super::*;
use crate::app::streaming::tests::measured;
use crate::testing::kind;
use crate::{Body, BodySource, Limits, Refusal, StreamBounds, Taken, Unread};

/// What the application asked of a body its host held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Its pieces.
    Pieces,
    /// The whole of it, and how much of it at most.
    Whole(Option<usize>),
}

/// A body its host holds as `bytes`, which it cannot read whole where
/// `unread` says why, and what the application asked of it.
struct Held {
    bytes: Vec<u8>,
    unread: Option<Unread>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl HostBody for Held {
    type Pieces = Pieced;

    fn whole(self, mut taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        self.asked
            .lock()
            .unwrap()
            .push(Asked::Whole(taken.wanted()));
        let read = if let Some(unread) = self.unread {
            Err(unread)
        } else {
            taken.took(&self.bytes);
            Ok(taken.into_body())
        };
        std::future::ready(read)
    }

    fn pieces(self) -> Pieced {
        self.asked.lock().unwrap().push(Asked::Pieces);
        Pieced(Some(self.bytes))
    }
}

/// A body handed over as one piece.
struct Pieced(Option<Vec<u8>>);

impl BodySource for Pieced {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        Poll::Ready(self.0.take().map(Ok))
    }
}

/// An application that reads a body of at most two bytes piece by piece at
/// `/measured`, and one of at most four whole at `/echo`.
fn app() -> App<()> {
    let bounds = StreamBounds::new(2, Duration::from_secs(1));
    App::new(())
        .limits(Limits::new().body(4).reading(bounds))
        .post("/measured", measured)
        .unwrap()
        .post("/echo", |body: Body| async move { body.into_vec() })
        .unwrap()
}

/// What `app` answered a `POST` of `bytes` to `path`, said to be `length`
/// long, which its host could not read whole where `unread` says why, let in
/// by `admits`; and what it asked of the body.
fn hand(
    app: &App<()>,
    path: &str,
    bytes: &[u8],
    length: Option<&str>,
    unread: Option<Unread>,
    admits: Option<Admits<'_>>,
) -> (Handed, Vec<Asked>) {
    let mut request = Request::post(path);
    if let Some(length) = length {
        request = request.header(CONTENT_LENGTH, length);
    }
    let (head, ()) = request.body(()).unwrap().into_parts();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let body = Held {
        bytes: bytes.to_vec(),
        unread,
        asked: Arc::clone(&asked),
    };
    let answering = app.answer_from(head, body, StoppedTimer::default(), admits);
    let handed = answered(answering).unwrap();
    let asked = asked.lock().unwrap().clone();
    (handed, asked)
}

#[test]
fn a_body_its_handler_reads_piece_by_piece_is_handed_over_unread() {
    let (handed, asked) = hand(&app(), "/measured", b"ab", None, None, None);
    assert_eq!(asked, [Asked::Pieces]);
    assert_eq!(handed.response.status(), StatusCode::OK);
    assert_eq!(handed.response.body(), b"2");
    assert_eq!(handed.unread, None);
}

#[test]
fn a_body_read_piece_by_piece_is_held_to_its_own_bound() {
    let (handed, _) = hand(&app(), "/measured", b"abc", None, None, None);
    assert_eq!(handed.response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(kind(&handed.response), "too_large");
}

#[test]
fn a_body_read_whole_is_read_as_far_as_the_application_reads_one() {
    let (handed, asked) = hand(&app(), "/echo", b"abc", None, None, None);
    assert_eq!(asked, [Asked::Whole(Some(5))]);
    assert_eq!(handed.response.status(), StatusCode::OK);
    assert_eq!(handed.response.body(), b"abc");
    assert_eq!(handed.unread, None);
    let (handed, _) = hand(&app(), "/echo", b"abcdefgh", None, None, None);
    assert_eq!(handed.response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[test]
fn a_body_said_to_be_past_the_limit_is_asked_for_none_of() {
    let (handed, asked) = hand(&app(), "/echo", b"", Some("9"), None, None);
    assert_eq!(asked, [Asked::Whole(None)]);
    assert_eq!(handed.response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[test]
fn a_body_that_could_not_be_read_is_refused_and_said_why() {
    let (late, asked) = hand(&app(), "/echo", b"ab", None, Some(Unread::Late), None);
    assert_eq!(asked, [Asked::Whole(Some(5))]);
    assert_eq!(late.response.status(), StatusCode::REQUEST_TIMEOUT);
    assert_eq!(kind(&late.response), "late");
    assert_eq!(late.unread, Some(Unread::Late));
    let (broken, _) = hand(&app(), "/echo", b"ab", None, Some(Unread::Broken), None);
    assert_eq!(broken.response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(kind(&broken.response), "broken");
    assert_eq!(broken.unread, Some(Unread::Broken));
}

#[test]
fn what_lets_a_request_in_is_asked_whichever_way_its_body_is_read() {
    let refused = |_: &Parts| Err(Refusal::NotFound);
    let (pieces, _) = hand(&app(), "/measured", b"ab", None, None, Some(&refused));
    assert_eq!(pieces.response.status(), StatusCode::NOT_FOUND);
    let (whole, _) = hand(&app(), "/echo", b"ab", None, None, Some(&refused));
    assert_eq!(whole.response.status(), StatusCode::NOT_FOUND);
}

/// A host that holds connections hands its check over with every request, a
/// body it could not read among them: that request reaches no route, so the
/// check is not asked of it, and its refusal is the body's.
#[test]
fn a_body_that_could_not_be_read_is_refused_before_what_lets_it_in_is_asked() {
    let asked = Arc::new(Mutex::new(0_usize));
    let counted = Arc::clone(&asked);
    let refused = move |_: &Parts| {
        *counted.lock().unwrap() += 1;
        Err(Refusal::NotFound)
    };
    let unread = Some(Unread::Broken);
    let (handed, _) = hand(&app(), "/echo", b"ab", None, unread, Some(&refused));
    assert_eq!(handed.response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(handed.unread, unread);
    assert_eq!(*asked.lock().unwrap(), 0);
}

#[cfg(feature = "idempotency")]
#[test]
fn one_sent_again_waits_for_the_first_by_the_timer_its_host_hands_over() {
    use lunarlight_store::Once;
    use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};

    let keys = vec!["once".to_owned()];
    let once = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        keys,
    );
    let caller = |_: http::Method| Some("7".to_owned());
    let idempotent = crate::Idempotent::new(once, caller).waiting(Duration::from_millis(60));
    let group = crate::Group::new("/paid").idempotent(idempotent);
    let never = std::future::pending::<&'static str>;
    let app = App::new(())
        .group(group, |app| app.post("", never))
        .unwrap();
    let timer = StoppedTimer::default();
    let answering = || {
        let request = Request::post("/paid").header("idempotency-key", "a");
        let (head, ()) = request.body(()).unwrap().into_parts();
        let body = Held {
            bytes: Vec::new(),
            unread: None,
            asked: Arc::default(),
        };
        app.answer_from(head, body, timer.clone(), None)
    };
    assert!(lunarlight_port::poll_once(answering()).is_pending());
    let handed = timer.ran(answering()).unwrap();
    assert_eq!(kind(&handed.response), "idempotency_key_busy");
    // The first is that of the key the first holds, to hold it for longer.
    let held = Duration::from_hours(8);
    let waits = [held, Duration::from_millis(50), Duration::from_millis(10)];
    assert_eq!(timer.waits(), waits);
}
