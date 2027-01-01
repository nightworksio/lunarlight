//! A body read as it arrives, held to what a whole one is held to.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_egress::{Egress, Origins, Policy, Timeout};
use lunarlight_http::{
    BodyPieces, Headers, HttpError, Jar, Method, Request, Response, Streamed, StreamedHttp,
    UnansweredKind,
};
use lunarlight_testkit::{FakeResolver, ScriptedHttp, StoppedClock, StoppedTimer, answered};

use crate::shared::{OUT_V4, OUT_V6, answering, at, get, ip, moved, ok};

const FILM: &str = "https://api.out-there/film";
const MOVED: &str = "https://api.out-there/moved";

/// A body without end, two bytes every `every`, or as often as it is asked
/// where there is no wait, which counts itself `dropped`.
struct Endless {
    every: Option<Duration>,
    timer: StoppedTimer,
    dropped: Arc<AtomicUsize>,
}

impl BodyPieces for Endless {
    async fn piece(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        if let Some(every) = self.every {
            self.timer.sleep(every).await;
        }
        Ok(Some(b"ab".to_vec()))
    }
}

impl Drop for Endless {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

/// A client whose every body is without end, and that redirects what is
/// asked of `MOVED` to `FILM`.
struct Films {
    every: Option<Duration>,
    timer: StoppedTimer,
    dropped: Arc<AtomicUsize>,
    /// Each request it was sent, and how many bodies were given up by then.
    sent: Mutex<Vec<(Request, usize)>>,
}

impl Films {
    fn new(every: Option<Duration>, timer: &StoppedTimer) -> Self {
        Self {
            every,
            timer: timer.clone(),
            dropped: Arc::default(),
            sent: Mutex::default(),
        }
    }
}

impl StreamedHttp for Films {
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        let head = if *request.url.expose() == *MOVED {
            moved(FILM)
        } else {
            ok()
        };
        let head = head.within(request.reads());
        let dropped = self.dropped.load(Ordering::SeqCst);
        self.sent.lock().unwrap().push((request, dropped));
        std::future::ready(Ok(Streamed::new(
            head,
            Endless {
                every: self.every,
                timer: self.timer.clone(),
                dropped: Arc::clone(&self.dropped),
            },
        )))
    }
}

/// A resolver a policy's deadline can be kept by to the end of a body, which
/// outlives the call that answered with it.
fn resolving(timer: &StoppedTimer) -> Arc<FakeResolver> {
    Arc::new(at(&[OUT_V4]).timing(timer))
}

fn following(redirects: u8) -> Policy {
    Policy {
        redirects,
        ..Policy::STANDARD
    }
}

#[test]
fn a_streamed_body_is_read_to_the_policy_s_own_limit_for_one() {
    let timer = StoppedTimer::default();
    // The policy's limit holds over a caller that asks for more, and a
    // caller's over a policy that allows more.
    for (allowed, asked, read) in [(5, None, 4), (5, Some(99), 4), (99, Some(3), 2)] {
        let films = Films::new(None, &timer);
        let policy = Policy::STANDARD.streaming(allowed);
        let egress = Egress::new(&films, resolving(&timer), policy);
        let request = Request {
            most: asked,
            ..get(FILM)
        };
        let mut streamed = answered(egress.stream(request)).unwrap().unwrap();
        let refused = loop {
            if let Err(refused) = answered(streamed.piece()).unwrap() {
                break refused;
            }
        };
        assert_eq!(refused.kind(), "too_long");
        assert_eq!(streamed.read(), read);
        assert_eq!(films.dropped.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn a_streamed_request_passes_the_checks_of_any_other() {
    let http = ScriptedHttp::default();
    let inside = FakeResolver::default().with("api.out-there", [ip("10.0.0.7")]);
    let egress = Egress::new(&http, Arc::new(inside), Policy::STANDARD);
    let refused = answered(egress.stream(get(FILM))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.sent(), []);

    // A redirect inward is refused as well, and one off the host is looked
    // up and held to what it stands for.
    let http = answering([(MOVED, moved("https://inside.out-there/"))]);
    let names = at(&[OUT_V4]).with("inside.out-there", [ip("192.168.0.1")]);
    let egress = Egress::new(&http, Arc::new(names), following(1));
    let refused = answered(egress.stream(get(MOVED))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.sent().len(), 1);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_redirect_is_followed_with_its_own_body_given_up_first() {
    let timer = StoppedTimer::default();
    let films = Films::new(None, &timer);
    let egress = Egress::new(&films, resolving(&timer), following(1));
    let mut streamed = answered(egress.stream(get(MOVED))).unwrap().unwrap();
    assert_eq!(streamed.head().status, 200);
    assert_eq!(answered(streamed.piece()), Ok(Ok(Some(b"ab".to_vec()))));
    let sent = films.sent.lock().unwrap();
    let asked: Vec<_> = sent
        .iter()
        .map(|(request, dropped)| (request.url.expose().to_string(), *dropped))
        .collect();
    assert_eq!(asked, [(MOVED.to_owned(), 0), (FILM.to_owned(), 1)]);
    assert!(
        sent.iter()
            .all(|(request, _)| request.addresses == Some(vec![ip(OUT_V4)]))
    );
    // None followed is the answer itself.
    let egress = Egress::new(&films, resolving(&timer), following(0));
    drop(sent);
    let streamed = answered(egress.stream(get(MOVED))).unwrap().unwrap();
    assert_eq!(streamed.head().status, 302);
}

#[test]
fn the_deadline_is_kept_to_the_end_of_the_body() {
    let timer = StoppedTimer::default();
    let films = Films::new(Some(Duration::from_secs(4)), &timer);
    let policy = following(1).deadline(Timeout::seconds::<10>());
    let egress = Egress::new(&films, resolving(&timer), policy);
    let mut streamed = timer.ran(egress.stream(get(MOVED))).unwrap().unwrap();
    for _ in 0..2 {
        assert_eq!(timer.ran(streamed.piece()), Ok(Ok(Some(b"ab".to_vec()))));
    }
    let passed = timer.ran(streamed.piece()).unwrap().unwrap_err();
    assert_eq!(passed.kind(), "timed_out");
    assert_eq!(
        passed.to_string(),
        format!(
            "{MOVED} did not answer in time: {}",
            Policy::DEADLINE_PASSED
        )
    );
    assert_eq!(films.dropped.load(Ordering::SeqCst), 2, "it was given up");
}

/// A body that always has more ready would never let its deadline be looked
/// at, were the piece asked for first.
#[test]
fn a_body_that_never_waits_is_held_to_the_deadline_as_well() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let films = Films::new(None, &timer);
    let policy = Policy::STANDARD.deadline(Timeout::seconds::<10>());
    let egress = Egress::new(&films, resolving(&timer), policy);
    let mut streamed = answered(egress.stream(get(FILM))).unwrap().unwrap();
    assert_eq!(answered(streamed.piece()), Ok(Ok(Some(b"ab".to_vec()))));
    clock.advance(Duration::from_secs(9));
    assert_eq!(answered(streamed.piece()), Ok(Ok(Some(b"ab".to_vec()))));
    clock.advance(Duration::from_secs(1));
    assert_eq!(
        answered(streamed.piece()).unwrap().unwrap_err().kind(),
        "timed_out"
    );
}

#[test]
fn a_head_that_never_comes_is_given_up_on_at_the_deadline() {
    let timer = StoppedTimer::default();
    let http = ScriptedHttp::default().silent(Method::Get, FILM);
    let policy = Policy::STANDARD.deadline(Timeout::seconds::<10>());
    let egress = Egress::new(&http, resolving(&timer), policy);
    let passed = timer.ran(egress.stream(get(FILM))).unwrap().unwrap_err();
    assert_eq!(passed.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(passed.reason(), Policy::DEADLINE_PASSED);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_cookie_of_each_head_is_kept_and_origins_named_are_followed() {
    const CDN: &str = "https://cdn.out-there/film";
    let set = Headers::received([("Set-Cookie", "seat=7; Secure"), ("Location", CDN)]);
    let http = answering([
        (MOVED, Response::new(302, set, "")),
        (CDN, ok()),
        (FILM, ok()),
    ]);
    let names = at(&[OUT_V4]).with("cdn.out-there", [ip(OUT_V6)]);
    let keeping = Egress::new(&http, Arc::new(names), Policy::STANDARD)
        .keeping(Jar::new(StoppedClock::default()));
    let origins = Origins::new(["https://cdn.out-there"]).unwrap();
    let streamed = answered(keeping.following(&origins).stream(get(MOVED)));
    let whole = answered(streamed.unwrap().unwrap().whole());
    assert_eq!(whole, Ok(Ok(ok())));
    answered(keeping.stream(get(FILM))).unwrap().unwrap();
    let carried: Vec<_> = http
        .sent()
        .iter()
        .map(|sent| {
            let held = sent.headers.get("cookie");
            held.map(|held| held.expose().to_string())
        })
        .collect();
    assert_eq!(carried, [None, None, Some("seat=7".to_owned())]);
    assert_eq!(http.finish(), Ok(()));
}
