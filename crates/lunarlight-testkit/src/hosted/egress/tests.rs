use std::sync::Mutex;
use std::task::Poll;

use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_port::poll_once;

use super::*;
use crate::hosted::CONFORMS;

/// The service the suite is run against, which nothing serves.
const SERVICE: &str = "http://service.test";

/// A host that answers every request with a `500`, as the service answers
/// none, and nothing where nothing listens.
struct Unlike;

impl Http for Unlike {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        std::future::ready(if request.url.expose().starts_with("http://127.0.0.1:1/") {
            Err(HttpError::new(
                UnansweredKind::Unconnected,
                &request.url,
                "nothing listens",
            ))
        } else {
            Ok(Response::new(500, Headers::new(), "unlike"))
        })
    }
}

/// What the suite says of [`Unlike`] on a host that reads a header as
/// `reads` says, and each policy it made a client under, in order.
fn ran(reads: HeaderBytes) -> (String, Vec<Policy>) {
    let policies = Mutex::new(Vec::new());
    let client = |policy: Policy| {
        policies.lock().unwrap().push(policy);
        Ok(Unlike)
    };
    let Poll::Ready(said) = poll_once(egress_conformance(client, SERVICE, reads)) else {
        panic!("the suite waited for a host that answers at once");
    };
    (said, policies.into_inner().unwrap())
}

#[test]
fn the_suite_makes_a_client_under_each_policy_it_holds_a_host_to() {
    let (_, policies) = ran(HeaderBytes::Latin1);
    let internal = Policy::STANDARD.outward(Outward::InternalAllowed);
    let within = |total: Duration| Policy {
        total: Some(Timeout::new(total).unwrap()),
        body_most: Policy::MOST_BODY_BYTES,
        ..internal.clone()
    };
    assert_eq!(
        policies,
        [
            Policy::STANDARD,
            Policy::STANDARD
                .outward(Outward::NamesUnchecked)
                .special_use_looked_up(),
            internal.clone(),
            Policy {
                redirects: 1,
                ..internal.clone()
            },
            within(Duration::from_millis(400)),
            within(Duration::from_millis(100)),
            Policy {
                idle: Timeout::new(Duration::from_millis(400)).unwrap(),
                ..within(Duration::from_millis(400)).without_total()
            },
            Policy::STANDARD.outward(Outward::NamesUnchecked),
        ]
    );
}

#[test]
fn a_host_that_answers_unlike_the_service_is_told_each_answer() {
    let (said, _) = ran(HeaderBytes::Latin1);
    assert_ne!(said, CONFORMS);
    let failures: Vec<&str> = said.lines().collect();
    assert!(
        failures.contains(&"the standard policy: false, not true"),
        "{said}"
    );
    assert!(
        failures.contains(&"GET http://service.test/moved: 500 unlike, not 302 over there"),
        "{said}"
    );
    assert!(
        failures
            .contains(&"GET http://service.test/moved: 500 unlike, not 201 GET /echo undefined 0 "),
        "{said}"
    );
    assert!(
        failures.contains(&"GET http://service.test/stalled: 500 unlike, not timed_out"),
        "{said}"
    );
    assert!(
        failures.contains(&"a header past ASCII: , not caf\u{e9}"),
        "{said}"
    );
    // What nothing listens at is unanswered, and shows nothing of its URL's
    // secret, so no failure is told of it.
    assert!(!said.contains("two"), "{said}");
    let (read_as_utf8, _) = ran(HeaderBytes::Utf8);
    assert!(read_as_utf8.contains("a header past ASCII: , not caf\u{fffd}"));
}

#[test]
fn a_client_that_cannot_be_made_is_the_suite_s_answer() {
    let client = |policy: Policy| {
        if policy.outward == Outward::InternalAllowed {
            Err(Unkept::SpecialUse)
        } else {
            Ok(Unlike)
        }
    };
    let said = poll_once(egress_conformance(client, SERVICE, HeaderBytes::Latin1));
    assert_eq!(said, Poll::Ready(Unkept::SpecialUse.to_string()));
}
