//! A client that keeps cookies: which request carries which, across
//! redirects and hosts, and that none is ever shown.

use std::time::Duration;

use lunarlight_egress::{Egress, Keeping, Origins, Policy, Timeout};
use lunarlight_http::{
    Headers, Http, HttpError, Jar, Method, Request, Response, Scope, SetCookie, UnansweredKind,
};
use lunarlight_secret::SecretText;
use lunarlight_testkit::{FakeResolver, ScriptedHttp, StoppedClock, StoppedTimer, answered};

use crate::shared::{OUT_V4, OUT_V6, answering, at, get, ip, moved, ok};

const API: &str = "https://api.out-there/x";
const CDN: &str = "https://cdn.out-there/x";

fn resolver() -> FakeResolver {
    at(&[OUT_V4]).with("cdn.out-there", [ip(OUT_V6)])
}

/// Following two redirects.
fn policy() -> Policy {
    Policy {
        redirects: 2,
        ..Policy::STANDARD
    }
}

type Kept<'a> = Keeping<&'a ScriptedHttp, FakeResolver, StoppedClock>;

fn keeping(http: &ScriptedHttp) -> Kept<'_> {
    let jar = Jar::new(StoppedClock::default());
    Egress::new(http, resolver(), policy()).keeping(jar)
}

/// `response`, setting the cookies `set` writes.
fn setting(response: &Response, set: &[&str]) -> Response {
    let headers = response.headers.iter();
    let headers = headers.map(|(name, value)| (name.clone(), value.expose().to_string()));
    let set = set
        .iter()
        .map(|set| ("Set-Cookie".to_owned(), (*set).to_owned()));
    Response::new(response.status, Headers::received(headers.chain(set)), "")
}

/// The cookies each request sent carried, or none.
fn carried(http: &ScriptedHttp) -> Vec<Option<String>> {
    let sent = http.sent().into_iter();
    sent.map(|request| {
        let cookies: Vec<String> = request
            .headers
            .all("cookie")
            .map(|held| held.expose().to_string())
            .collect();
        assert!(cookies.len() < 2, "a request carries one header of cookies");
        cookies.into_iter().next()
    })
    .collect()
}

#[test]
fn a_cookie_an_answer_sets_goes_with_the_next_request_to_its_host_alone() {
    let http = answering([
        (API, setting(&ok(), &["sid=1; Secure", "theme=dark"])),
        (API, ok()),
        (CDN, ok()),
    ]);
    let client = keeping(&http);
    for url in [API, API, CDN] {
        answered(client.send(get(url))).unwrap().unwrap();
    }
    assert_eq!(
        carried(&http),
        [None, Some("sid=1; theme=dark".to_owned()), None]
    );
    assert_eq!(client.jar().len(), 2);
    assert_eq!(http.finish(), Ok(()));
}

/// A redirect's cookies are kept before it is followed, and go only where
/// they are the next host's own.
#[test]
fn a_host_a_redirect_leads_to_is_sent_its_own_cookies_and_no_other() {
    let next = "https://api.out-there/y";
    let http = answering([
        (CDN, setting(&ok(), &["cdn=2"])),
        (API, setting(&moved("/y"), &["api=1"])),
        (next, moved(CDN)),
        (CDN, ok()),
    ]);
    let client = keeping(&http);
    answered(client.send(get(CDN))).unwrap().unwrap();
    let answer = answered(client.send(get(API))).unwrap();
    assert_eq!(answer, Ok(ok()));
    assert_eq!(
        carried(&http),
        [
            None,
            None,
            Some("api=1".to_owned()),
            Some("cdn=2".to_owned())
        ]
    );
    assert_eq!(http.finish(), Ok(()));
}

/// Named origins are followed with the cookies of each hop as well, where
/// the policy itself follows none.
#[test]
fn cookies_are_kept_on_a_request_that_follows_named_origins() {
    let http = answering([
        (API, setting(&moved(CDN), &["api=1"])),
        (CDN, setting(&ok(), &["cdn=2"])),
        (CDN, ok()),
    ]);
    let egress = Egress::new(&http, resolver(), Policy::STANDARD);
    let client = egress.keeping(Jar::new(StoppedClock::default()));
    let origins = Origins::new(["https://cdn.out-there"]).unwrap();
    let following = client.following(&origins);
    for url in [API, CDN] {
        assert_eq!(
            answered(following.send(get(url))).unwrap().unwrap().status,
            200
        );
    }
    assert_eq!(carried(&http), [None, None, Some("cdn=2".to_owned())]);
    assert_eq!(client.jar().len(), 2);
    assert_eq!(http.finish(), Ok(()));
}

/// What a caller writes itself is sent as it is, and left behind where a
/// redirect leads to another origin, which is sent its own.
#[test]
fn a_request_with_a_cookie_of_its_caller_s_is_sent_none_of_the_jar_s() {
    let http = answering([
        (CDN, setting(&ok(), &["cdn=2"])),
        (API, setting(&ok(), &["api=1"])),
        (API, setting(&moved(CDN), &["api=3"])),
        (CDN, ok()),
        (API, ok()),
    ]);
    let client = keeping(&http);
    let own = get(API).header("cookie", SecretText::plain("mine=0"));
    for request in [get(CDN), get(API), own, get(API)] {
        answered(client.send(request)).unwrap().unwrap();
    }
    let expected = [
        None,
        None,
        Some("mine=0".to_owned()),
        Some("cdn=2".to_owned()),
        Some("api=3".to_owned()),
    ];
    assert_eq!(carried(&http), expected);
    assert_eq!(http.finish(), Ok(()));
}

/// The jar rules how widely a cookie goes, and its caller may put one in or
/// let them all go.
#[test]
fn the_jar_a_client_keeps_is_its_caller_s_to_rule() {
    let http = answering([
        (API, setting(&ok(), &["all=1; Domain=out-there", "one=2"])),
        (CDN, ok()),
        (CDN, ok()),
        (CDN, ok()),
    ]);
    // Of one label, `out-there` is a public suffix unasked.
    let jar = Jar::new(StoppedClock::default()).scope(Scope::Host);
    let client = Egress::new(&http, resolver(), policy()).keeping(jar);
    for url in [API, CDN] {
        answered(client.send(get(url))).unwrap().unwrap();
    }
    assert_eq!(client.jar().len(), 1);
    let put = SetCookie::parse("put=3; Path=/").unwrap();
    client.jar().set(CDN, &put).unwrap();
    answered(client.send(get(CDN))).unwrap().unwrap();
    client.jar().clear();
    answered(client.send(get(CDN))).unwrap().unwrap();
    assert_eq!(carried(&http), [None, None, Some("put=3".to_owned()), None]);
    assert_eq!(http.finish(), Ok(()));
}

/// A request the policy refuses reaches no jar, and one that fails keeps
/// what the hops before it set.
#[test]
fn the_policy_holds_as_it_does_without_cookies() {
    let inward = moved("https://inside.out-there/x");
    let http = answering([(API, setting(&inward, &["api=1"]))]);
    let names = resolver().with("inside.out-there", [ip("10.0.0.5")]);
    let jar = Jar::new(StoppedClock::default());
    let client = Egress::new(&http, names, policy()).keeping(jar);
    let refused = answered(client.send(get(API))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(client.jar().len(), 1);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_client_that_keeps_cookies_is_held_to_the_deadline() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let late = Duration::from_secs(6);
    let http = ScriptedHttp::default()
        .late(
            Method::Get,
            API,
            setting(&moved(CDN), &["api=1"]),
            late,
            &timer,
        )
        .late(Method::Get, CDN, setting(&ok(), &["cdn=2"]), late, &timer);
    let policy = policy().deadline(Timeout::seconds::<10>());
    let client = Egress::new(&http, resolver().timing(&timer), policy)
        .keeping(Jar::new(StoppedClock::default()));
    let passed = timer.ran(client.send(get(API))).unwrap().unwrap_err();
    assert_eq!(passed.reason(), Policy::DEADLINE_PASSED);
    assert_eq!(client.jar().len(), 1, "what was answered in time is kept");
    assert_eq!(http.finish(), Ok(()));
}

/// A client that answers each request with a cookie, and fails the second
/// with the request it was handed written out, as an error of a client's
/// might say it.
#[derive(Debug)]
struct Telling;

impl Http for Telling {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        std::future::ready(match request.headers.get("cookie") {
            None => Ok(setting(&ok(), &["whose=hunter2; Secure"])),
            Some(_) => Err(HttpError::new(
                UnansweredKind::Broken,
                &request.url,
                format!("{request:?} {request}"),
            )),
        })
    }
}

/// Neither the value of a cookie nor its name stands in what a client, an
/// answer, a request or an error shows.
#[test]
fn no_cookie_is_shown() {
    let jar = Jar::new(StoppedClock::default());
    let client = Egress::new(Telling, resolver(), policy()).keeping(jar);
    let answer = answered(client.send(get(API))).unwrap().unwrap();
    let failed = answered(client.send(get(API))).unwrap().unwrap_err();
    assert_eq!(failed.unanswered(), UnansweredKind::Broken);
    let origins = Origins::new(Vec::<String>::new()).unwrap();
    let following = client.following(&origins);
    let shown = format!("{client:?} {following:?} {answer:?} {failed:?} {failed}");
    assert!(shown.contains("REDACTED"), "{shown}");
    for held in ["hunter2", "whose"] {
        assert!(!shown.contains(held), "{shown} shows {held}");
    }
}
