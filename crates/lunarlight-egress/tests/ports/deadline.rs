//! Everything one request comes to, done by the policy's deadline: its
//! lookups, the redirects it follows and the answers it reads.

use std::time::Duration;

use lunarlight_egress::{Egress, HostedError, Origins, Outward, Policy, Timed, Timeout};
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_testkit::{FakeResolver, ScriptedHttp, StoppedClock, StoppedTimer};

use crate::shared::{OUT_V4, at, get, ip, moved, ok};

const FIRST: &str = "https://api.out-there/1";
const SECOND: &str = "https://api.out-there/2";
const THIRD: &str = "https://api.out-there/3";

const SAID: &str = "it was not answered, with every redirect it followed, by the policy's deadline";

const fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

/// Following two redirects, with everything done in ten seconds.
fn policy() -> Policy {
    Policy {
        redirects: 2,
        ..Policy::STANDARD
    }
    .deadline(Timeout::seconds::<10>())
}

/// A client that redirects twice and then answers, each after `each`.
fn thrice(each: Duration, timer: &StoppedTimer) -> ScriptedHttp {
    ScriptedHttp::default()
        .late(Method::Get, FIRST, moved(SECOND), each, timer)
        .late(Method::Get, SECOND, moved(THIRD), each, timer)
        .late(Method::Get, THIRD, ok(), each, timer)
}

/// How many requests a client was handed, and what came of the first.
fn came(
    http: &ScriptedHttp,
    timer: &StoppedTimer,
    policy: Policy,
) -> (usize, Result<Response, HttpError>) {
    let egress = Egress::new(http, at(&[OUT_V4]).timing(timer), policy);
    let answer = timer.ran(egress.send(get(FIRST))).unwrap();
    (http.sent().len(), answer)
}

/// Each hop is well within its own time, and it is all of them that count.
#[test]
fn a_request_is_given_up_on_where_its_redirects_together_pass_the_deadline() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let http = thrice(seconds(4), &timer);
    let (sent, answer) = came(&http, &timer, policy());
    let passed = answer.unwrap_err();
    assert_eq!(passed.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(passed.reason(), SAID);
    assert_eq!(passed.url(), FIRST, "where the request began");
    assert_eq!(sent, 3);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_done_as_the_deadline_passes_is_answered() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let http = ScriptedHttp::default()
        .late(Method::Get, FIRST, moved(SECOND), seconds(4), &timer)
        .late(Method::Get, SECOND, ok(), seconds(5), &timer);
    let (sent, answer) = came(&http, &timer, policy());
    assert_eq!((sent, answer), (2, Ok(ok())));
    assert_eq!(http.finish(), Ok(()));
}

/// With none, each hop has its own time and there is no other.
#[test]
fn a_request_under_no_deadline_takes_as_long_as_its_hops() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let http = thrice(seconds(20), &timer);
    let untimed = Policy {
        deadline: None,
        ..policy()
    };
    let (sent, answer) = came(&http, &timer, untimed);
    assert_eq!((sent, answer), (3, Ok(ok())));
    assert_eq!(http.finish(), Ok(()));
}

/// A lookup counts, before anything is sent, and an answer that never ends
/// is given up on.
#[test]
fn a_lookup_and_an_answer_that_never_ends_are_within_the_deadline() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let brief = Policy {
        connect: Timeout::seconds::<30>(),
        ..policy()
    };
    let http = ScriptedHttp::default();
    let resolver = FakeResolver::default().late("api.out-there", [ip(OUT_V4)], seconds(11), &timer);
    let egress = Egress::new(&http, resolver.timing(&timer), brief.clone());
    let passed = timer.ran(egress.send(get(FIRST))).unwrap().unwrap_err();
    assert_eq!(passed.reason(), SAID);
    assert_eq!(http.sent(), Vec::<Request>::new());
    assert_eq!(http.finish(), Ok(()));

    let http = ScriptedHttp::default().silent(Method::Get, FIRST);
    let (sent, answer) = came(&http, &timer, brief);
    assert_eq!(sent, 1);
    assert_eq!(answer.unwrap_err().reason(), SAID);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_let_follow_named_origins_is_held_to_the_deadline_as_well() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let http = thrice(seconds(4), &timer);
    let egress = Egress::new(&http, at(&[OUT_V4]).timing(&timer), policy());
    let origins = Origins::new(Vec::<String>::new()).unwrap().redirects(2);
    let answer = timer.ran(egress.following(&origins).send(get(FIRST)));
    assert_eq!(answer.unwrap().unwrap_err().reason(), SAID);
    assert_eq!(http.finish(), Ok(()));
}

/// A host that looks names up itself keeps a deadline on a timer of its own,
/// and one that has none says so.
#[test]
fn a_hosted_client_keeps_a_deadline_where_it_has_a_timer() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let hosted = policy().outward(Outward::NamesUnchecked);
    let http = thrice(seconds(4), &timer);
    let egress: Egress<_, Timed<StoppedTimer>> =
        Egress::hosted_on(&http, timer.clone(), hosted.clone()).unwrap();
    let answer = timer.ran(egress.send(get(FIRST))).unwrap();
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(answer.unwrap_err().reason(), SAID);
    assert_eq!(
        Egress::hosted(&http, hosted).err(),
        Some(HostedError::Deadline)
    );
}

/// How much a client's own future holds while it waits, as one that speaks
/// TLS holds some kilobytes.
const HELD: usize = 8192;

/// A client whose future holds [`HELD`] bytes, which it answers with.
struct Bulky;

impl Http for Bulky {
    async fn send(&self, _: Request) -> Result<Response, HttpError> {
        let held = [7_u8; HELD];
        std::future::ready(()).await;
        Ok(Response::new(200, Headers::new(), held.to_vec()))
    }
}

/// Whoever sends a request holds its future, so the client's is not in it.
#[test]
fn a_request_under_way_is_small_however_much_its_client_holds() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let untimed = Policy {
        deadline: None,
        ..policy()
    };
    for policy in [policy(), untimed] {
        let egress = Egress::new(Bulky, at(&[OUT_V4]).timing(&timer), policy);
        let sending = egress.send(get(FIRST));
        let size = size_of_val(&sending);
        assert!(size < HELD, "{size} bytes");
        let answer = timer.ran(sending).unwrap().unwrap();
        assert_eq!(answer.body.map(|body| body.len()), Some(HELD));
    }
}
