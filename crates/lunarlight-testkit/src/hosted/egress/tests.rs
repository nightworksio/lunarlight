use std::future::ready;
use std::sync::Mutex;
use std::task::Poll;

use lunarlight_http::{Headers, Streamed, UnansweredKind};
use lunarlight_port::poll_once;

use super::*;
use crate::FakePieces;

/// The service the suite is run against, which nothing serves.
const SERVICE: &str = "http://service.test";

/// A host that answers every request with a `500` that names its method
/// and the addresses it is held to, as the service answers none.
struct Unlike;

impl Http for Unlike {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let said = format!("unlike {} {:?}", request.method, request.addresses);
        ready(Ok(Response::new(500, Headers::new(), said)))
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

/// What every client does is asked between what such a host refuses of a
/// policy and what it refuses of a request.
#[test]
fn a_host_is_held_to_what_it_cannot_keep_beside_the_suite_of_every_client() {
    let (said, policies) = ran(HeaderBytes::Latin1);
    let internal = Policy::STANDARD.outward(Outward::InternalAllowed);
    let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    assert_eq!(
        policies[..3],
        [
            Policy::STANDARD,
            unchecked.clone().special_use_looked_up(),
            internal.clone(),
        ]
    );
    assert_eq!(policies[policies.len() - 2..], [unchecked, internal]);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "the standard policy: not refused as names",
            "special-use names looked up: not refused as special_use",
            "http_conformance: 6 of 6 cases failed",
        ]
    );
    assert_eq!(
        lines[lines.len() - 2..],
        [
            "a request to an internal address: 500 unlike GET None, not refused",
            "a request held to an address: 500 unlike GET Some([127.0.0.1]), not refused",
        ]
    );
    assert!(said.contains("a header past ASCII: , not caf\u{e9}"));
    let (read_as_utf8, _) = ran(HeaderBytes::Utf8);
    assert!(read_as_utf8.contains("a header past ASCII: , not caf\u{fffd}"));
}

/// A host that answers as [`Unlike`] does, and keeps each URL it was asked for.
struct Asked<'a>(&'a Mutex<Vec<String>>);

impl Http for Asked<'_> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let url = request.url.expose().to_string();
        self.0.lock().unwrap().push(url);
        Unlike.send(request).await
    }
}

/// The suite of every client asks the service it was given, and one address
/// where nothing listens.
#[test]
fn every_request_of_the_suite_is_for_the_service_it_was_given() {
    let asked = Mutex::new(Vec::new());
    let ran = egress_conformance(|_| Ok(Asked(&asked)), SERVICE, HeaderBytes::Latin1);
    assert!(poll_once(ran).is_ready());
    let asked = asked.into_inner().unwrap();
    assert!(asked.contains(&format!("{SERVICE}/moved")), "{asked:?}");
    let elsewhere: Vec<_> = asked
        .iter()
        .filter(|url| !url.starts_with(SERVICE))
        .collect();
    assert_eq!(elsewhere.len(), 1, "{elsewhere:?}");
    assert!(elsewhere[0].starts_with("http://127.0.0.1:1/"));
}

/// A host that keeps what it can and refuses the rest, and asks the service
/// nothing it answers.
struct Refusing;

impl Http for Refusing {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Err(HttpError::new(
            UnansweredKind::Refused,
            &request.url,
            "no",
        )))
    }
}

/// What the suite says of a host that refuses each policy it cannot keep as
/// `refused` says, and every request.
fn refusing(refused: impl Fn(&Policy) -> Option<HostedError>) -> String {
    let client = |policy: Policy| refused(&policy).map_or(Ok(Refusing), Err);
    let Poll::Ready(said) = poll_once(egress_conformance(client, SERVICE, HeaderBytes::Latin1))
    else {
        panic!("the suite waited for a host that answers at once");
    };
    said
}

/// What a host that checks no name refuses of a policy.
fn unchecking(policy: &Policy) -> Option<HostedError> {
    match policy.outward {
        Outward::Only => Some(HostedError::Names),
        Outward::NamesUnchecked if *policy != Policy::STANDARD.outward(policy.outward) => {
            Some(HostedError::SpecialUse)
        }
        _ => None,
    }
}

#[test]
fn a_host_that_refuses_what_it_cannot_keep_is_told_nothing_of_it() {
    let said = refusing(unchecking);
    assert!(said.starts_with("http_conformance: "), "{said}");
    assert!(!said.contains("not refused"), "{said}");
}

#[test]
fn a_host_that_has_no_timer_is_held_to_every_case_but_the_deadline_s() {
    let without = |unkept: HostedError| {
        refusing(|policy| {
            let deadline = policy.deadline.map(|_| unkept);
            deadline.or_else(|| unchecking(policy))
        })
    };
    let case = "a request is given up on at its deadline";
    assert!(!without(HostedError::Deadline).contains(case));
    let proxied = without(HostedError::Proxy);
    assert!(
        proxied.contains(&format!("- {case}: {}", HostedError::Proxy)),
        "{proxied}"
    );
}

#[test]
fn a_client_that_cannot_be_made_is_told() {
    let said = refusing(|policy| {
        let internal = policy.outward == Outward::InternalAllowed;
        internal
            .then_some(HostedError::Roots)
            .or_else(|| unchecking(policy))
    });
    let held = format!(
        "a request held to an address: {}, not refused",
        HostedError::Roots
    );
    assert_eq!(said.lines().last(), Some(held.as_str()), "{said}");
}

impl StreamedHttp for Unlike {
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        self.send(request).await.map(Streamed::from)
    }
}

/// What the suite of streamed bodies says of a client that answers as
/// `made` does.
fn streamed<H: StreamedHttp>(made: impl Fn(Policy) -> Result<H, HostedError>) -> Vec<String> {
    let said = poll_once(streamed_conformance(made, SERVICE, HeaderBytes::Latin1));
    let Poll::Ready(said) = said else {
        panic!("the suite waited for a host that answers at once");
    };
    said.lines().map(str::to_owned).collect()
}

#[test]
fn a_streamed_body_is_held_to_the_suite_of_whole_ones_and_to_arriving() {
    let (whole, _) = ran(HeaderBytes::Latin1);
    let said = streamed(|_| Ok(Unlike));
    let (held, arriving) = said.split_at(said.len() - 3);
    assert_eq!(held, whole.lines().collect::<Vec<_>>());
    // Each is a body of one piece, whatever the service would have sent.
    let length = "unlike GET None".len();
    let handed = format!("a body handed over as it arrives: ({length}, \"{length} ended\")");
    assert_eq!(
        arriving,
        [
            handed,
            format!("a body past the most that is read: ({length}, \"{length} ended\")"),
            format!("a body that stops halfway: ({length}, \"{length} ended\")"),
        ]
    );
}

/// What the service does where a body arrives a piece at a time, and
/// nothing else of it.
struct Dripping {
    /// Whether a body comes a byte at a time, and not in one piece.
    parted: bool,
}

impl StreamedHttp for Dripping {
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        ready(self.dripped(&request))
    }
}

impl Dripping {
    fn dripped(&self, request: &Request) -> Result<Streamed, HttpError> {
        let url = request.url.expose().to_string();
        let head = Response::new(200, Headers::new(), "").within(request.reads());
        if url.ends_with("/trickling") && !self.parted {
            let whole = Response::new(200, Headers::new(), "a".repeat(40));
            return Ok(Streamed::from(whole.within(request.reads())));
        }
        let failed = |kind, said| HttpError::new(kind, &request.url, said);
        let pieces = match url.rsplit('/').next() {
            Some("trickling") => FakePieces::of(["a"; 40]),
            Some("stalled") => FakePieces::of(["a"])
                .breaking(failed(UnansweredKind::TimedOut, Policy::IDLE_PASSED)),
            _ => return Err(failed(UnansweredKind::Broken, "no")),
        };
        Ok(Streamed::new(head, pieces))
    }
}

#[test]
fn a_body_that_arrives_as_it_is_sent_is_told_nothing_and_one_held_whole_is() {
    let arrives = |line: &String| line.starts_with("a body ");
    let said = streamed(|_| Ok(Dripping { parted: true }));
    assert!(!said.iter().any(arrives), "{said:?}");
    let said = streamed(|_| Ok(Dripping { parted: false }));
    let wrong: Vec<_> = said.iter().filter(|line| arrives(line)).collect();
    assert_eq!(
        wrong,
        ["a body handed over as it arrives: (40, \"40 ended\")"]
    );
}

/// A client whose every stream breaks before it has anything.
struct Broken;

impl StreamedHttp for Broken {
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        ready(Err(HttpError::new(
            UnansweredKind::Broken,
            &request.url,
            "no",
        )))
    }
}

#[test]
fn a_stream_that_never_begins_handed_over_nothing_and_says_how_it_ended() {
    let said = streamed(|_| Ok(Broken));
    for body in [
        "a body handed over as it arrives",
        "a body past the most that is read",
        "a body that stops halfway",
    ] {
        let line = format!("{body}: (0, {:?})", UnansweredKind::Broken.name());
        assert!(said.contains(&line), "{line}: {said:?}");
    }
}

#[test]
fn a_streamed_client_that_cannot_be_made_is_an_answer() {
    let said = streamed(|policy| {
        if policy.idle == BRIEF && policy.total.is_some() {
            Err(HostedError::Roots)
        } else {
            Ok(Unlike)
        }
    });
    assert_eq!(said.last(), Some(&HostedError::Roots.to_string()));
}
