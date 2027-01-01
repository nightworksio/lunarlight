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
/// and the addresses it is held to, as the service answers none, and
/// nothing where nothing listens, unless it `listens` everywhere.
struct Unlike {
    listens: bool,
}

impl Http for Unlike {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let nowhere = request.url.expose().starts_with("http://127.0.0.1:1/");
        std::future::ready(if nowhere && !self.listens {
            Err(HttpError::new(
                UnansweredKind::Unconnected,
                &request.url,
                "nothing listens",
            ))
        } else {
            let said = format!("unlike {} {:?}", request.method, request.addresses);
            Ok(Response::new(500, Headers::new(), said))
        })
    }
}

/// What the suite says of [`Unlike`] on a host that reads a header as
/// `reads` says, and each policy it made a client under, in order.
fn ran(reads: HeaderBytes) -> (String, Vec<Policy>) {
    ran_where(reads, false)
}

/// What the suite says of [`Unlike`], which answers where nothing listens
/// where it `listens`, and each policy it made a client under, in order.
fn ran_where(reads: HeaderBytes, listens: bool) -> (String, Vec<Policy>) {
    let policies = Mutex::new(Vec::new());
    let client = |policy: Policy| {
        policies.lock().unwrap().push(policy);
        Ok(Unlike { listens })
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
            Policy {
                deadline: Some(Timeout::new(Duration::from_millis(400)).unwrap()),
                ..internal.clone()
            },
            Policy::STANDARD.outward(Outward::NamesUnchecked),
        ]
    );
}

/// What the suite tells a host of the `requests` it was asked, each the
/// request's method and path and what the service would have answered.
fn told(requests: &[(&str, &str, &str)]) -> Vec<String> {
    requests
        .iter()
        .map(|(method, path, service)| {
            let held = match *path {
                "echo held" => "Some([127.0.0.1])",
                "echo nowhere" => "Some([])",
                _ => "None",
            };
            let path = path.split(' ').next().unwrap_or_default();
            format!("{method} {SERVICE}/{path}: 500 unlike {method} {held}, not {service}")
        })
        .collect()
}

#[test]
fn a_host_that_answers_unlike_the_service_is_told_each_answer_in_its_order() {
    let (said, _) = ran(HeaderBytes::Latin1);
    let mut expected = vec![
        "the standard policy: false, not true".to_owned(),
        "special-use names looked up: false, not true".to_owned(),
    ];
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        expected.extend([
            format!("a request as given: 500 unlike {method} None, not 201 {method} /echo?a=b%20c Bearer hunter2 2 {{}}"),
            "a header: , not yes".to_owned(),
            "a header past ASCII: , not caf\u{e9}".to_owned(),
        ]);
    }
    let large = format!("201 POST /echo undefined 1048576 {}", "a".repeat(MEBIBYTE));
    expected.extend([
        format!("POST {SERVICE}/echo"),
        String::new(),
        format!("1048576 bytes: 500 unlike POST None, not {large:.200}"),
    ]);
    let trickled = format!("200 {}", "a".repeat(40));
    expected.extend(told(&[
        ("GET", "empty", "204 "),
        ("GET", "moved", "302 over there"),
        ("GET", "moved", "201 GET /echo undefined 0 "),
        ("GET", "said", "200 abcdefghijkl"),
        ("GET", "said", "200 [too long]"),
        ("GET", "unsaid", "200 abcdefghijkl"),
        ("GET", "unsaid", "200 [too long]"),
        ("GET", "cut", "200 [too long]"),
        ("HEAD", "said", "200 "),
        ("GET", "endless", "200 [too long]"),
        ("GET", "silent", "timed_out"),
        ("GET", "dripping", "timed_out"),
        ("GET", "stalled", "timed_out"),
        ("GET", "left", "200 1"),
        ("GET", "torrent", "timed_out"),
        ("GET", "silent", "timed_out"),
        ("GET", "stalled", "timed_out"),
        ("GET", "trickling", trickled.as_str()),
        ("GET", "trickling", "timed_out"),
        ("GET", "broken", "broken"),
        // What nothing listens at is unanswered, and shows nothing of its
        // URL's secret, so no failure is told of it.
        ("GET", "echo held", "refused"),
        ("GET", "echo nowhere", "unsendable"),
        ("GET", "echo", "unsendable"),
        ("GET", "echo", "refused"),
    ]));
    assert_eq!(said.lines().collect::<Vec<_>>(), expected);
    let (read_as_utf8, _) = ran(HeaderBytes::Utf8);
    assert!(read_as_utf8.contains("a header past ASCII: , not caf\u{fffd}"));
}

/// A host that answers where nothing listens is told so, with what it
/// answered, which shows nothing of the URL's secret.
#[test]
fn a_host_that_answers_where_nothing_listens_is_told_so() {
    let (said, _) = ran_where(HeaderBytes::Latin1, true);
    let told: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("Ok(Response {"))
        .collect();
    assert_eq!(told.len(), 1, "{said}");
    assert!(
        told.iter().all(|line| line.ends_with(": false, not true")),
        "{said}"
    );
    assert!(!said.contains("two"), "{said}");
}

/// A host that has no timer to give a request up by says so, and is held to
/// the rest: another refusal of the policy is the suite's answer.
#[test]
fn a_host_that_refuses_a_deadline_by_its_kind_is_held_to_the_rest() {
    let refusing = |unkept: Unkept| {
        let client = move |policy: Policy| match policy.deadline {
            Some(_) => Err(unkept),
            None => Ok(Unlike { listens: false }),
        };
        let Poll::Ready(said) = poll_once(egress_conformance(client, SERVICE, HeaderBytes::Latin1))
        else {
            panic!("the suite waited for a host that answers at once");
        };
        said
    };
    let (kept, _) = ran(HeaderBytes::Latin1);
    let given_up = told(&[("GET", "trickling", "timed_out")]).concat();
    assert!(kept.lines().any(|line| line == given_up), "{kept}");
    let without: Vec<&str> = kept.lines().filter(|line| *line != given_up).collect();
    let said = refusing(Unkept::Deadline);
    assert_eq!(said.lines().collect::<Vec<_>>(), without);
    assert_eq!(refusing(Unkept::Proxy), Unkept::Proxy.to_string());
}

#[test]
fn a_client_that_cannot_be_made_is_the_suite_s_answer() {
    let client = |policy: Policy| {
        if policy.outward == Outward::InternalAllowed {
            Err(Unkept::SpecialUse)
        } else {
            Ok(Unlike { listens: false })
        }
    };
    let said = poll_once(egress_conformance(client, SERVICE, HeaderBytes::Latin1));
    assert_eq!(said, Poll::Ready(Unkept::SpecialUse.to_string()));
}

impl StreamedHttp for Unlike {
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        self.send(request).await.map(Streamed::from)
    }
}

/// What the suite of streamed bodies says of a client that answers as
/// `made` does.
fn streamed<H: StreamedHttp>(made: impl Fn(Policy) -> Result<H, Unkept>) -> Vec<String> {
    let said = poll_once(streamed_conformance(made, SERVICE, HeaderBytes::Latin1));
    let Poll::Ready(said) = said else {
        panic!("the suite waited for a host that answers at once");
    };
    said.lines().map(str::to_owned).collect()
}

#[test]
fn a_streamed_body_is_held_to_the_suite_of_whole_ones_and_to_arriving() {
    let (whole, _) = ran(HeaderBytes::Latin1);
    let said = streamed(|_| Ok(Unlike { listens: false }));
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
            Err(Unkept::Roots)
        } else {
            Ok(Unlike { listens: false })
        }
    });
    assert_eq!(said.last(), Some(&Unkept::Roots.to_string()));
}
