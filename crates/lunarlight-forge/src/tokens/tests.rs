use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_http::Method;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::exchange::{headers, response};
use lunarlight_testkit::{ScriptedHttp, answered};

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
