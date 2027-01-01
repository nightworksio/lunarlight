use std::future::ready;
use std::sync::Mutex;

use lunarlight_http::{Headers, UnansweredKind};

use super::*;
use crate::testing::finished;

/// The service the suite is run against, which nothing serves.
const SERVICE: &str = "http://service.test";

/// A client that answers every request with a `500` that names its method
/// and the addresses it is held to, as the service answers none, and
/// nothing where nothing listens, unless it `listens` everywhere.
struct Unlike {
    listens: bool,
}

impl Http for Unlike {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let nowhere = request.url.expose().starts_with("http://127.0.0.1:1/");
        ready(if nowhere && !self.listens {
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

/// What makes an [`Unlike`] under each policy it does not refuse, and keeps
/// each, in order.
struct Peer {
    reads: HeaderBytes,
    listens: bool,
    /// What it makes no client under a deadline for: no timer, which the suite
    /// passes, or another reason.
    deadline: Result<Option<()>, &'static str>,
    /// Why it makes no client that follows redirects.
    following: Result<(), &'static str>,
    policies: Mutex<Vec<Policy>>,
}

impl Peer {
    const fn new() -> Self {
        Self {
            reads: HeaderBytes::Latin1,
            listens: false,
            deadline: Ok(Some(())),
            following: Ok(()),
            policies: Mutex::new(Vec::new()),
        }
    }

    /// What the suite says of it: each case that failed, with a line for each
    /// check.
    fn told(&self) -> Vec<String> {
        let ran = finished(http_conformance().run(self));
        let told = ran.unwrap_err().to_string();
        told.lines().skip(1).map(str::to_owned).collect()
    }
}

impl HttpPeer for Peer {
    type Client = Unlike;
    type Unmade = &'static str;

    fn client(&self, policy: Policy) -> Result<Option<Unlike>, &'static str> {
        let (deadline, redirects) = (policy.deadline.is_some(), policy.redirects > 0);
        self.policies.lock().unwrap().push(policy);
        let made = if deadline { self.deadline? } else { Some(()) };
        if redirects {
            self.following?;
        }
        let listens = self.listens;
        Ok(made.map(|()| Unlike { listens }))
    }

    fn service(&self) -> &str {
        SERVICE
    }

    fn reads(&self) -> HeaderBytes {
        self.reads
    }
}

#[test]
fn the_suite_makes_a_client_under_each_policy_it_holds_one_to() {
    let peer = Peer::new();
    peer.told();
    let within = |total: Duration| Policy {
        total: Some(Timeout::new(total).unwrap()),
        body_most: Policy::MOST_BODY_BYTES,
        ..internal()
    };
    assert_eq!(
        peer.policies.into_inner().unwrap(),
        [
            internal(),
            internal().showing(ShownHeaders::NONE.with("x-test").unwrap()),
            internal(),
            Policy {
                redirects: 1,
                ..internal()
            },
            internal(),
            within(Duration::from_millis(400)),
            within(Duration::from_millis(100)),
            Policy {
                idle: Timeout::new(Duration::from_millis(400)).unwrap(),
                ..within(Duration::from_millis(400)).without_total()
            },
            Policy {
                deadline: Some(Timeout::new(Duration::from_millis(400)).unwrap()),
                ..internal()
            },
            internal(),
        ]
    );
}

const EXCHANGED: &str = "- a request is sent as given and its answer read back: ";
const SHOWN: &str = "- an answer s headers are shown as the policy says: ";
const REDIRECTED: &str = "- a redirect is followed as often as the policy says: ";
const BOUNDED: &str = "- a body is bounded and a service is waited for no longer than it may be: ";
const DEADLINE: &str = "- a request is given up on at its deadline: ";
const UNANSWERED: &str = "- a request that gets no answer says why and shows no secret: ";

/// What the suite tells a client of the `requests` it was asked, each the
/// request's method and path and what the service would have answered.
fn lines(requests: &[(&str, &str, &str)]) -> Vec<String> {
    requests
        .iter()
        .map(|(method, path, service)| {
            let held = if *path == "echo nowhere" {
                "Some([])"
            } else {
                "None"
            };
            let path = path.split(' ').next().unwrap_or_default();
            format!("{method} {SERVICE}/{path}: 500 unlike {method} {held}, not {service}")
        })
        .collect()
}

/// `lines`, the first after the name of its `case`.
fn of(case: &str, mut lines: Vec<String>) -> Vec<String> {
    lines[0].insert_str(0, case);
    lines
}

#[test]
fn a_client_that_answers_unlike_the_service_is_told_each_answer_in_its_order() {
    let mut exchanged = Vec::new();
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        exchanged.extend([
            format!("a request as given: 500 unlike {method} None, not 201 {method} /echo?a=b%20c Bearer hunter2 2 {{}}"),
            "a header: , not yes".to_owned(),
            "a header past ASCII: , not caf\u{e9}".to_owned(),
        ]);
    }
    let large = format!("201 POST /echo undefined 1048576 {}", "a".repeat(MEBIBYTE));
    exchanged.extend([
        format!("POST {SERVICE}/echo"),
        String::new(),
        format!("1048576 bytes: 500 unlike POST None, not {large:.200}"),
    ]);
    exchanged.extend(lines(&[("GET", "empty", "204 ")]));
    let trickled = format!("200 {}", "a".repeat(40));
    let expected = [
        of(EXCHANGED, exchanged),
        of(
            SHOWN,
            vec![
                "a header the policy shows: , not yes".to_owned(),
                format!("a header it does not show: , not {REDACTED}"),
            ],
        ),
        of(
            REDIRECTED,
            lines(&[
                ("GET", "moved", "302 over there"),
                ("GET", "moved", "201 GET /echo undefined 0 "),
            ]),
        ),
        of(
            BOUNDED,
            lines(&[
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
            ]),
        ),
        of(DEADLINE, lines(&[("GET", "trickling", "timed_out")])),
        // What nothing listens at is unanswered, and shows nothing of its
        // URL's secret, so no failure is told of it.
        of(
            UNANSWERED,
            lines(&[
                ("GET", "broken", "broken"),
                ("GET", "echo nowhere", "unsendable"),
                ("GET", "echo", "unsendable"),
            ]),
        ),
    ];
    assert_eq!(Peer::new().told(), expected.concat());
    let read_as_utf8 = Peer {
        reads: HeaderBytes::Utf8,
        ..Peer::new()
    };
    let past = "a header past ASCII: , not caf\u{fffd}";
    assert!(read_as_utf8.told().iter().any(|line| line == past));
}

/// A client that answers where nothing listens is told so, with what it
/// answered, which shows nothing of the URL's secret.
#[test]
fn a_client_that_answers_where_nothing_listens_is_told_so() {
    let peer = Peer {
        listens: true,
        ..Peer::new()
    };
    let said = peer.told();
    let told: Vec<&String> = said
        .iter()
        .filter(|line| line.starts_with("Ok(Response {"))
        .collect();
    assert_eq!(told.len(), 1, "{said:?}");
    assert!(
        told.iter().all(|line| line.ends_with(": false, not true")),
        "{said:?}"
    );
    assert!(
        !said.iter().any(|line| line.contains("hunter two")),
        "{said:?}"
    );
}

/// A host that has no timer to give a request up by says so, and is held to
/// the rest: another refusal of the policy is the case's failure.
#[test]
fn a_deadline_a_host_cannot_keep_is_passed_over_and_no_other_refusal_is() {
    let under = |deadline| Peer {
        deadline,
        ..Peer::new()
    };
    let without = under(Ok(None)).told();
    assert!(!without.iter().any(|line| line.starts_with(DEADLINE)));
    assert!(without.iter().any(|line| line.starts_with(UNANSWERED)));
    let refused = under(Err("no")).told();
    assert!(refused.contains(&format!("{DEADLINE}no")), "{refused:?}");
}

#[test]
fn a_client_that_cannot_be_made_is_its_case_s_failure() {
    let refusing = Peer {
        following: Err("no"),
        ..Peer::new()
    };
    let told = refusing.told();
    assert!(told.contains(&format!("{REDIRECTED}no")), "{told:?}");
}

/// Passes what only a deadline may be passed over for.
struct Nothing;

impl HttpPeer for Nothing {
    type Client = Unlike;
    type Unmade = &'static str;

    fn client(&self, _: Policy) -> Result<Option<Unlike>, &'static str> {
        Ok(None)
    }

    fn service(&self) -> &str {
        SERVICE
    }

    fn reads(&self) -> HeaderBytes {
        HeaderBytes::Latin1
    }
}

#[test]
fn a_client_of_no_deadline_that_is_passed_over_fails_its_case() {
    let failures = finished(http_conformance().run(&Nothing)).unwrap_err();
    assert_eq!(failures.cases().count(), 5, "{failures}");
    let why = ": a policy of no deadline was said to have one";
    assert_eq!(failures.to_string().matches(why).count(), 5, "{failures}");
}
