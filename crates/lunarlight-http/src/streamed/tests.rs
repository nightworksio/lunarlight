use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use lunarlight_port::poll_once;
use lunarlight_secret::SecretText;
use lunarlight_testkit::sendable;

use super::*;
use crate::error::UnansweredKind;
use crate::headers::Headers;
use crate::method::Method;
use crate::testing::{a_credential, now};

fn broken() -> HttpError {
    let url = SecretText::plain("https://api.example/film");
    HttpError::new(UnansweredKind::Broken, &url, "reset")
}

/// What a body's pieces come to, in turn.
type Turn = Result<Option<&'static str>, HttpError>;

/// A body of `turns`, which waits once before each where it is `slow`, and
/// counts itself `dropped`.
struct Turns {
    left: std::vec::IntoIter<Turn>,
    slow: bool,
    waited: bool,
    dropped: Arc<AtomicUsize>,
}

impl BodyPieces for Turns {
    async fn piece(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        if self.slow && !self.waited {
            self.waited = true;
            std::future::pending::<()>().await;
        }
        self.waited = false;
        let turn = self.left.next().expect("it is not asked past its end");
        turn.map(|piece| piece.map(|piece| piece.as_bytes().to_vec()))
    }
}

impl Drop for Turns {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

fn turns(turns: Vec<Turn>, slow: bool) -> (Turns, Arc<AtomicUsize>) {
    let dropped = Arc::new(AtomicUsize::new(0));
    let turns = Turns {
        left: turns.into_iter(),
        slow,
        waited: false,
        dropped: Arc::clone(&dropped),
    };
    (turns, dropped)
}

fn head(most: usize) -> Response {
    Response::new(200, Headers::new(), "never shown").within(most)
}

#[test]
fn each_piece_is_handed_over_as_it_comes_and_the_end_is_final() {
    let (pieces, dropped) = turns(
        vec![Ok(Some("ab")), Ok(Some("")), Ok(Some("c")), Ok(None)],
        false,
    );
    let mut streamed = Streamed::new(head(3), pieces);
    assert_eq!(streamed.head(), &Response::new(200, Headers::new(), ""));
    assert_eq!(streamed.head().most, 3);
    assert_eq!(now(streamed.piece()), Ok(Some(b"ab".to_vec())));
    assert_eq!(streamed.read(), 2);
    assert_eq!(dropped.load(Ordering::SeqCst), 0);
    // The empty one is passed over, and exactly the most is a body.
    assert_eq!(now(streamed.piece()), Ok(Some(b"c".to_vec())));
    for _ in 0..2 {
        assert_eq!(now(streamed.piece()), Ok(None));
        assert_eq!(
            dropped.load(Ordering::SeqCst),
            1,
            "it is let go of at its end"
        );
    }
    assert_eq!(streamed.read(), 3);
}

#[test]
fn the_piece_that_passes_the_most_is_refused_for_good() {
    let (pieces, dropped) = turns(vec![Ok(Some("ab")), Ok(Some("cd"))], false);
    let mut streamed = Streamed::new(head(3), pieces);
    assert_eq!(now(streamed.piece()), Ok(Some(b"ab".to_vec())));
    for _ in 0..2 {
        let long = now(streamed.piece()).unwrap_err();
        assert_eq!(long, PieceError::TooLong(TooLong::new(3)));
        assert_eq!(long.kind(), "too_long");
        assert_eq!(
            long.to_string(),
            "the body is longer than is read, which is 3 bytes"
        );
    }
    assert_eq!(streamed.read(), 2, "what was refused was not handed over");
    assert_eq!(dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn a_body_announced_as_too_long_is_not_read() {
    let announced = |most| {
        let headers = Headers::received([("Content-Length", "4")]);
        Response::new(200, headers, "").within(most)
    };
    let (pieces, dropped) = turns(Vec::new(), false);
    let mut long = Streamed::new(announced(3), pieces);
    assert_eq!(
        dropped.load(Ordering::SeqCst),
        1,
        "before anything is asked"
    );
    assert_eq!(now(long.piece()).unwrap_err().kind(), "too_long");
    let (pieces, _) = turns(vec![Ok(Some("abcd")), Ok(None)], false);
    let held = now(Streamed::new(announced(4), pieces).whole()).unwrap();
    assert_eq!(held.body.as_deref(), Some(&b"abcd"[..]));
    // The answer to a `HEAD` announces what it does not bring.
    let bare = now(Streamed::bare(announced(3)).whole()).unwrap();
    assert_eq!(bare.body.as_deref(), Some(&b""[..]));
}

#[test]
fn a_body_that_breaks_off_says_so_for_good() {
    let (pieces, dropped) = turns(vec![Ok(Some("ab")), Err(broken())], false);
    let mut streamed = Streamed::new(head(9), pieces);
    assert_eq!(now(streamed.piece()), Ok(Some(b"ab".to_vec())));
    for _ in 0..2 {
        let failed = now(streamed.piece()).unwrap_err();
        assert_eq!(failed, PieceError::Unanswered(broken()));
        assert_eq!(failed.kind(), "broken");
        assert_eq!(failed.to_string(), broken().to_string());
    }
    assert_eq!(dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn a_call_given_up_on_loses_nothing() {
    let (pieces, _) = turns(vec![Ok(Some("ab")), Ok(None)], true);
    let mut streamed = Streamed::new(head(9), pieces);
    assert_eq!(poll_once(pin!(streamed.piece())), Poll::Pending);
    assert_eq!(now(streamed.piece()), Ok(Some(b"ab".to_vec())));
    assert_eq!(streamed.read(), 2);
}

#[test]
fn a_body_read_whole_is_what_a_client_of_whole_bodies_answers() {
    let whole = |turned, most| {
        let (pieces, _) = turns(turned, false);
        now(Streamed::new(head(most), pieces).whole())
    };
    let pieces = || vec![Ok(Some("ab")), Ok(Some("cd")), Ok(None)];
    assert_eq!(
        whole(pieces(), 4),
        Ok(Response::new(200, Headers::new(), "abcd"))
    );
    let long = whole(pieces(), 3).unwrap();
    assert_eq!((long.body, long.most), (None, 3));
    assert_eq!(whole(vec![Err(broken())], 3), Err(broken()));
}

#[test]
fn a_whole_response_arrives_in_one_piece() {
    let response = Response::new(404, Headers::received([("X-A", "1")]), "gone");
    let mut streamed = Streamed::from(response.clone());
    assert_eq!(streamed.head().status, 404);
    assert_eq!(now(streamed.piece()), Ok(Some(b"gone".to_vec())));
    assert_eq!(now(streamed.piece()), Ok(None));
    assert_eq!(
        now(Streamed::from(response.clone()).whole()),
        Ok(response.clone())
    );
    let long = response.within(3);
    assert_eq!(now(Streamed::from(long.clone()).whole()), Ok(long));
}

/// Pieces that hand on what others do, each in capitals.
struct Loud(Box<dyn DynBodyPieces>);

impl BodyPieces for Loud {
    async fn piece(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        let piece = self.0.piece().await?;
        Ok(piece.map(|piece| piece.to_ascii_uppercase()))
    }
}

#[test]
fn what_stands_before_a_client_wraps_the_pieces_and_not_the_count() {
    let (pieces, _) = turns(vec![Ok(Some("ab")), Ok(Some("cd"))], false);
    let mut streamed = Streamed::new(head(3), pieces);
    assert_eq!(now(streamed.piece()), Ok(Some(b"ab".to_vec())));
    let mut loud = streamed.around(Loud);
    assert_eq!(loud.read(), 2);
    assert_eq!(now(loud.piece()).unwrap_err().kind(), "too_long");
    let (pieces, _) = turns(vec![Ok(Some("ab")), Ok(None)], false);
    let mut loud = Streamed::new(head(3), pieces).around(Loud);
    assert_eq!(now(loud.piece()), Ok(Some(b"AB".to_vec())));
    // A body that ended has nothing left to wrap.
    let mut ended = Streamed::bare(head(3)).around(Loud);
    assert_eq!(now(ended.piece()), Ok(None));
}

/// A client whose answers carry a credential.
struct Issuing;

impl StreamedHttp for Issuing {
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        let headers = Headers::received([("Set-Cookie", a_credential())]);
        let head = Response::new(200, headers, a_credential()).within(request.reads());
        std::future::ready(Ok(Streamed::from(head)))
    }
}

#[test]
fn a_streamed_response_shows_none_of_its_body() {
    let http: Arc<dyn DynStreamedHttp + Send> = sendable(Arc::new(Issuing));
    let request = Request::new(Method::Get, SecretText::plain("https://api.example/"));
    let streamed = now(sendable(http.stream(request))).unwrap();
    let shown = format!("{streamed:?}");
    assert!(
        shown.starts_with("Streamed { status: 200, headers: "),
        "{shown}"
    );
    assert!(shown.ends_with("read: 0, .. }"), "{shown}");
    assert!(!shown.contains(&a_credential()), "{shown}");
    let mut streamed = sendable(streamed);
    let piece = now(sendable(streamed.piece())).unwrap().unwrap();
    assert_eq!(piece, a_credential().into_bytes());
}
