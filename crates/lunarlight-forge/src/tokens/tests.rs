use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Poll, Waker};

use lunarlight_http::Method;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::exchange::{headers, response};
use lunarlight_testkit::{ScriptedHttp, a_turn, answered, poll_with};

use super::*;
use crate::error::Kind;

/// A clock that tells the second it was set to.
struct At(Mutex<i64>);

impl At {
    fn new() -> Self {
        Self(Mutex::new(0))
    }

    fn set(&self, second: i64) {
        *self.0.lock().unwrap() = second;
    }
}

impl Clock for At {
    fn now(&self) -> Timestamp {
        Timestamp::from_second(*self.0.lock().unwrap()).unwrap()
    }
}

/// A source that lends `t1`, `t2`, … in turn, the token of turn `n` ending
/// an hour times `n` after 1970.
#[derive(Default)]
struct Hourly(AtomicUsize);

impl Hourly {
    fn lent(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Tokens for Hourly {
    fn token(&self) -> impl Future<Output = Result<Lent, Error>> + Send {
        let turn = self.0.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        let token = Token::Access(Secret::new(format!("t{turn}")));
        let ends = Timestamp::from_second(i64::try_from(turn).unwrap().saturating_mul(3600));
        async move { Ok(Lent::until(token, ends.unwrap())) }
    }
}

/// A source that has no token.
struct Refusing;

impl Tokens for Refusing {
    fn token(&self) -> impl Future<Output = Result<Lent, Error>> + Send {
        std::future::ready(Err(Error::new(Kind::Unauthorized)))
    }
}

const RATE: &str = "https://api.github.com/rate_limit";

fn answering(times: usize) -> ScriptedHttp {
    (0..times).fold(ScriptedHttp::default(), |http, _| {
        http.answering(Method::Get, RATE, response(200, &[], "{}"))
    })
}

fn authorization(request: &Request) -> Vec<String> {
    headers(&request.headers)
        .into_iter()
        .filter(|header| header.starts_with("Authorization") || header.starts_with("JOB-TOKEN"))
        .collect()
}

#[test]
fn a_token_is_asked_for_again_before_it_ends() {
    let api = Api::github();
    let (http, tokens, clock) = (answering(4), Hourly::default(), At::new());
    let renewing = api.renewing(&http, &tokens, &clock);
    let sent = |at: i64| {
        clock.set(at);
        let request = api.asking(Method::Get, "/rate_limit").unwrap();
        answered(renewing.send(request)).unwrap().unwrap();
    };
    sent(0);
    sent(3000);
    assert_eq!(tokens.lent(), 1);
    // Five minutes before its end, the next is asked for.
    sent(3300);
    assert_eq!(tokens.lent(), 2);
    sent(3301);
    assert_eq!(tokens.lent(), 2);
    let carried: Vec<Vec<String>> = http.sent().iter().map(authorization).collect();
    assert_eq!(
        carried,
        [
            ["Authorization: Bearer t1"],
            ["Authorization: Bearer t1"],
            ["Authorization: Bearer t2"],
            ["Authorization: Bearer t2"],
        ]
    );
    http.finish().unwrap();
    let shown = format!("{renewing:?}");
    assert!(shown.starts_with("Renewing { forge: GitHub,") && shown.contains("before: "));
    assert!(!shown.contains("t2"));
}

#[test]
fn a_bound_of_its_own_and_a_token_forgotten_are_asked_for_at_once() {
    let api = Api::github();
    let (http, tokens, clock) = (answering(4), Hourly::default(), At::new());
    let renewing = api
        .renewing(&http, &tokens, &clock)
        .renewed_before(Duration::from_secs(3600));
    let sent = |renewing: &Renewing<&ScriptedHttp, &Hourly, &At>| {
        let request = api.asking(Method::Get, "/rate_limit").unwrap();
        answered(renewing.send(request)).unwrap().unwrap();
    };
    // The first token ends within the hour it lasts; the second does not.
    sent(&renewing);
    sent(&renewing);
    assert_eq!(tokens.lent(), 2);
    let renewing = api.renewing(&http, &tokens, &clock);
    sent(&renewing);
    assert_eq!(tokens.lent(), 3);
    renewing.forget();
    sent(&renewing);
    assert_eq!(tokens.lent(), 4);
    http.finish().unwrap();
}

#[test]
fn each_forge_is_sent_the_token_as_it_takes_one() {
    for (api, token, written) in [
        (
            Api::gitlab(),
            Token::Job(Secret::new("j0b".to_owned())),
            "JOB-TOKEN: j0b",
        ),
        (
            Api::gitlab(),
            Token::Access(Secret::new("t0ken".to_owned())),
            "Authorization: Bearer t0ken",
        ),
        (
            Api::codeberg(),
            Token::Access(Secret::new("t0ken".to_owned())),
            "Authorization: token t0ken",
        ),
    ] {
        let url = format!("{}/version", api.base());
        let http = ScriptedHttp::default().answering(Method::Get, url, response(200, &[], "{}"));
        let renewing = api.renewing(&http, Fixed::new(token), At::new());
        let request = api.asking(Method::Get, "/version").unwrap();
        answered(renewing.send(request)).unwrap().unwrap();
        assert_eq!(authorization(&http.sent()[0]), [written]);
        http.finish().unwrap();
    }
}

#[test]
fn a_request_to_another_origin_carries_no_token() {
    let api = Api::github();
    let elsewhere = "https://objects.example/a";
    let http = ScriptedHttp::default().answering(Method::Get, elsewhere, response(200, &[], ""));
    let tokens = Hourly::default();
    let renewing = api.renewing(&http, &tokens, At::new());
    let request = Request::new(Method::Get, SecretText::plain(elsewhere));
    answered(renewing.send(request)).unwrap().unwrap();
    assert_eq!(authorization(&http.sent()[0]), Vec::<String>::new());
    assert_eq!(tokens.lent(), 0);
    http.finish().unwrap();
}

#[test]
fn a_request_is_not_sent_where_no_token_was_lent() {
    let api = Api::github();
    let refused = |error: HttpError| {
        assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
        assert!(!error.reason().contains("t\n"));
    };
    let http = answering(0);
    let renewing = api.renewing(&http, Refusing, At::new());
    let request = api.asking(Method::Get, "/rate_limit").unwrap();
    refused(answered(renewing.send(request)).unwrap().unwrap_err());
    let unwritable = Fixed::new(Token::Access(Secret::new("t\n".to_owned())));
    let renewing = api.renewing(&http, unwritable, At::new());
    let request = api.asking(Method::Get, "/rate_limit").unwrap();
    refused(answered(renewing.send(request)).unwrap().unwrap_err());
    assert_eq!(http.sent(), []);
    http.finish().unwrap();
}

#[test]
fn an_installation_token_is_lent_until_it_expires() {
    let lent = Lent::lasting(Token::Access(Secret::new("t".to_owned())));
    assert_eq!(lent.ends(), None);
    assert!(matches!(lent.token(), Token::Access(_)));
    let ends = Timestamp::from_second(3600).unwrap();
    assert_eq!(
        Lent::until(Token::Job(Secret::new("t".to_owned())), ends).ends(),
        Some(ends)
    );
    let shown = format!("{lent:?}");
    assert!(shown.starts_with("Lent { token: Access(") && shown.contains("ends: None"));
    assert!(!shown.contains("\"t\""));
}

#[test]
fn a_request_with_a_credential_of_its_own_is_sent_with_it() {
    for (api, token, own) in [
        (
            Api::github(),
            Token::Access(Secret::new("ghs_old".to_owned())),
            "Authorization: Bearer ghs_old",
        ),
        (
            Api::gitlab(),
            Token::Job(Secret::new("j0b".to_owned())),
            "JOB-TOKEN: j0b",
        ),
    ] {
        let url = format!("{}/version", api.base());
        let http = ScriptedHttp::default().answering(Method::Get, url, response(200, &[], "{}"));
        let tokens = Hourly::default();
        let renewing = api.renewing(&http, &tokens, At::new());
        let request = api
            .clone()
            .token(token)
            .unwrap()
            .asking(Method::Get, "/version");
        answered(renewing.send(request.unwrap())).unwrap().unwrap();
        assert_eq!(authorization(&http.sent()[0]), [own]);
        assert_eq!(tokens.lent(), 0);
        http.finish().unwrap();
    }
}

/// A client that answers each request the next of `statuses`.
fn answered_with(statuses: &[u16]) -> ScriptedHttp {
    statuses
        .iter()
        .fold(ScriptedHttp::default(), |http, status| {
            http.answering(Method::Get, RATE, response(*status, &[], "{}"))
        })
}

/// The status `renewing` answers a request with.
fn status_of<H: Http, T: Tokens>(renewing: &Renewing<H, T, At>) -> u16 {
    let request = Api::github().asking(Method::Get, "/rate_limit").unwrap();
    answered(renewing.send(request)).unwrap().unwrap().status
}

#[test]
fn a_token_refused_is_asked_for_anew_once_and_the_request_sent_once_more() {
    let (http, tokens) = (answered_with(&[401, 200, 401, 403]), Hourly::default());
    let renewing = Api::github().renewing(&http, &tokens, At::new());
    assert_eq!(status_of(&renewing), 200);
    assert_eq!(tokens.lent(), 2);
    // The new one was taken, so it is asked for again where it is refused.
    assert_eq!(status_of(&renewing), 403);
    assert_eq!(tokens.lent(), 3);
    let carried: Vec<Vec<String>> = http.sent().iter().map(authorization).collect();
    assert_eq!(
        carried,
        [
            ["Authorization: Bearer t1"],
            ["Authorization: Bearer t2"],
            ["Authorization: Bearer t2"],
            ["Authorization: Bearer t3"],
        ]
    );
    http.finish().unwrap();
}

#[test]
fn a_refusal_that_is_not_of_the_token_makes_no_tokens_without_end() {
    let (http, tokens) = (
        answered_with(&[401, 401, 401, 401, 200, 401, 200]),
        Hourly::default(),
    );
    let renewing = Api::github().renewing(&http, &tokens, At::new());
    // Sent twice, and the second answer is the answer.
    assert_eq!(status_of(&renewing), 401);
    assert_eq!(tokens.lent(), 2);
    // Sent once each: no token is asked for in place of one never taken.
    assert_eq!(status_of(&renewing), 401);
    assert_eq!(status_of(&renewing), 401);
    assert_eq!(tokens.lent(), 2);
    // Taken once, it is again one to ask for anew.
    assert_eq!(status_of(&renewing), 200);
    assert_eq!(status_of(&renewing), 200);
    assert_eq!(tokens.lent(), 3);
    http.finish().unwrap();
}

#[test]
fn a_request_sent_once_more_is_the_one_that_was_refused() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, RATE, response(401, &[], "{}"))
        .answering(Method::Post, RATE, response(201, &[], "{}"));
    let renewing = Api::github().renewing(&http, Hourly::default(), At::new());
    let request = Api::github().asking(Method::Post, "/rate_limit").unwrap();
    let request = request.body("a body");
    answered(renewing.send(request)).unwrap().unwrap();
    let sent = http.sent();
    assert_eq!(sent[0].body, b"a body");
    assert_eq!(sent[1].body, sent[0].body);
    http.finish().unwrap();
}

/// A `401` alone says nothing was done of a write: after any other answer,
/// or none, it may have been, and it is sent once.
#[test]
fn a_write_is_sent_once_more_after_a_401_alone() {
    let write = || Api::github().asking(Method::Post, "/rate_limit").unwrap();
    for status in [201, 403, 407, 408, 500, 502, 504] {
        let http =
            ScriptedHttp::default().answering(Method::Post, RATE, response(status, &[], "{}"));
        let renewing = Api::github().renewing(&http, Hourly::default(), At::new());
        let answer = answered(renewing.send(write())).unwrap().unwrap();
        assert_eq!(answer.status, status);
        http.finish().unwrap();
    }
    let http = ScriptedHttp::default().failing(Method::Post, RATE, UnansweredKind::Broken);
    let renewing = Api::github().renewing(&http, Hourly::default(), At::new());
    answered(renewing.send(write())).unwrap().unwrap_err();
    http.finish().unwrap();
}

#[test]
fn a_token_lent_again_is_not_sent_again() {
    let http = answered_with(&[401]);
    let token = Token::Access(Secret::new("t0ken".to_owned()));
    let renewing = Api::github().renewing(&http, Fixed::new(token), At::new());
    assert_eq!(status_of(&renewing), 401);
    http.finish().unwrap();
}

/// A source that lends one token, and has none after it.
#[derive(Default)]
struct Once(Hourly);

impl Tokens for Once {
    async fn token(&self) -> Result<Lent, Error> {
        let lent = self.0.token().await?;
        if self.0.lent() == 1 {
            Ok(lent)
        } else {
            Err(Error::new(Kind::Missing))
        }
    }
}

#[test]
fn a_token_refused_that_has_no_other_is_held_no_longer() {
    let (http, tokens) = (answered_with(&[401]), Once::default());
    let renewing = Api::github().renewing(&http, &tokens, At::new());
    assert_eq!(status_of(&renewing), 401);
    assert_eq!(tokens.0.lent(), 2);
    let request = Api::github().asking(Method::Get, "/rate_limit").unwrap();
    let refused = answered(renewing.send(request)).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
    assert_eq!(tokens.0.lent(), 3);
    http.finish().unwrap();
}

/// `0` behind a wait: a source or a client that answers the second time it
/// is polled.
struct Slow<T>(T);

impl<T: Tokens + Sync> Tokens for Slow<T> {
    async fn token(&self) -> Result<Lent, Error> {
        a_turn().await;
        self.0.token().await
    }
}

impl<T: Http> Http for Slow<T> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        a_turn().await;
        self.0.send(request).await
    }
}

/// Two requests through `renewing` at once, each polled once before either
/// is waited for, and what each is answered.
fn at_once<H: Http, T: Tokens>(renewing: &Renewing<H, T, At>) -> [Result<Response, HttpError>; 2] {
    let sending = || {
        let request = Api::github().asking(Method::Get, "/rate_limit").unwrap();
        Box::pin(renewing.send(request))
    };
    let (mut one, mut other) = (sending(), sending());
    assert!(poll_with(one.as_mut(), Waker::noop()).is_pending());
    assert!(poll_with(other.as_mut(), Waker::noop()).is_pending());
    let (mut first, mut second) = (None, None);
    for _ in 0..8 {
        if first.is_none()
            && let Poll::Ready(answer) = poll_with(one.as_mut(), Waker::noop())
        {
            first = Some(answer);
        }
        if second.is_none()
            && let Poll::Ready(answer) = poll_with(other.as_mut(), Waker::noop())
        {
            second = Some(answer);
        }
    }
    [first.unwrap(), second.unwrap()]
}

#[test]
fn requests_that_need_a_token_at_once_ask_for_one() {
    // However soon the token ends: each ends within the hour asked for.
    let (http, tokens) = (answered_with(&[200, 200]), Slow(Hourly::default()));
    let renewing = Api::github()
        .renewing(&http, &tokens, At::new())
        .renewed_before(Duration::from_secs(7200));
    for answer in at_once(&renewing) {
        assert_eq!(answer.unwrap().status, 200);
    }
    assert_eq!(tokens.0.lent(), 1);
    http.finish().unwrap();
    // A refusal is each one's answer, and the next asks again.
    let (http, tokens) = (answered_with(&[200]), Slow(Once::default()));
    let renewing = Api::github()
        .renewing(&http, &tokens, At::new())
        .renewed_before(Duration::from_secs(7200));
    let request = Api::github().asking(Method::Get, "/rate_limit").unwrap();
    lunarlight_testkit::waited(renewing.send(request)).unwrap();
    for answer in at_once(&renewing) {
        let refused = answer.unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
    }
    assert_eq!(tokens.0.0.lent(), 2);
    http.finish().unwrap();
}

#[test]
fn a_token_forgotten_while_another_waits_for_it_is_asked_for_anew() {
    let (http, tokens) = (answered_with(&[200, 200]), Slow(Hourly::default()));
    let renewing = Api::github().renewing(&http, &tokens, At::new());
    let sending = || {
        let request = Api::github().asking(Method::Get, "/rate_limit").unwrap();
        Box::pin(renewing.send(request))
    };
    let (mut one, mut other) = (sending(), sending());
    assert!(poll_with(one.as_mut(), Waker::noop()).is_pending());
    assert!(poll_with(other.as_mut(), Waker::noop()).is_pending());
    lunarlight_testkit::waited(one).unwrap();
    // Its caller revoked it, so it is lent to nobody who waited for it.
    renewing.forget();
    lunarlight_testkit::waited(other).unwrap();
    assert_eq!(tokens.0.lent(), 2);
    let sent: Vec<_> = http.sent().iter().flat_map(authorization).collect();
    assert_eq!(
        sent,
        ["Authorization: Bearer t1", "Authorization: Bearer t2"]
    );
    http.finish().unwrap();
}

#[test]
fn a_request_dropped_while_it_asks_leaves_the_next_to_ask() {
    let (http, tokens) = (answered_with(&[200]), Slow(Hourly::default()));
    let renewing = Api::github().renewing(&http, &tokens, At::new());
    let request = || Api::github().asking(Method::Get, "/rate_limit").unwrap();
    let mut dropped = Box::pin(renewing.send(request()));
    assert!(poll_with(dropped.as_mut(), Waker::noop()).is_pending());
    drop(dropped);
    lunarlight_testkit::waited(renewing.send(request())).unwrap();
    assert_eq!(tokens.0.lent(), 1);
    http.finish().unwrap();
}

#[test]
fn requests_refused_with_one_token_ask_for_one_in_its_place() {
    let http = Slow(answered_with(&[401, 401, 200, 200]));
    let tokens = Hourly::default();
    let renewing = Api::github().renewing(&http, &tokens, At::new());
    for answer in at_once(&renewing) {
        assert_eq!(answer.unwrap().status, 200);
    }
    assert_eq!(tokens.lent(), 2);
    http.0.finish().unwrap();
}
