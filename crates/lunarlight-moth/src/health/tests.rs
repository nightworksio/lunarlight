use std::future::{Future, pending, ready};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::header::CONTENT_TYPE;
use http::{Method, Request};
use lunarlight_doctor::Finding;
use lunarlight_port::poll_once;
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Value, json};

use super::*;
use crate::incoming::Incoming;
use crate::log::{Level, Line, kept};

/// A check that answers the finding it was made with, and counts how often
/// it was asked.
struct Fixed {
    id: &'static str,
    finding: Finding,
    asked: Arc<AtomicUsize>,
}

impl Fixed {
    /// The check `id`, which finds `finding`, and how often it was asked.
    fn new(id: &'static str, finding: Finding) -> (Self, Arc<AtomicUsize>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let check = Self {
            id,
            finding,
            asked: Arc::clone(&asked),
        };
        (check, asked)
    }

    /// The check `id`, which finds `finding`.
    fn finding(id: &'static str, finding: Finding) -> Self {
        Self::new(id, finding).0
    }
}

impl Check for Fixed {
    fn id(&self) -> &str {
        self.id
    }

    fn title(&self) -> &'static str {
        "What a test checks"
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        self.asked.fetch_add(1, Ordering::SeqCst);
        ready(self.finding.clone())
    }
}

/// A check that never answers.
struct Never;

impl Check for Never {
    fn id(&self) -> &'static str {
        "never"
    }

    fn title(&self) -> &'static str {
        "What never answers"
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        pending()
    }
}

/// A guard of the tests' own: a request that says `x-operator: yes`, and
/// `401` for any other.
struct Operator;

impl<C> Extract<C> for Operator {
    type Refused = StatusCode;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        match incoming.headers().get("x-operator") {
            Some(value) if value == "yes" => Ok(Self),
            _ => Err(StatusCode::UNAUTHORIZED),
        }
    }
}

fn ok(id: &'static str) -> Fixed {
    Fixed::finding(id, Finding::ok("It holds."))
}

fn warned(id: &'static str) -> Fixed {
    Fixed::finding(id, Finding::warn("It is slow.", "means", "todo"))
}

fn failed(id: &'static str) -> Fixed {
    Fixed::finding(id, Finding::fail("It is down.", "means", "todo"))
}

fn skipped(id: &'static str) -> Fixed {
    Fixed::finding(id, Finding::skip("Not set."))
}

/// A `GET` of `uri`, with `x-operator: yes` where `operator`.
fn get(uri: &str, operator: bool) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(Method::GET).uri(uri);
    if operator {
        request = request.header("x-operator", "yes");
    }
    request.body(Vec::new()).unwrap()
}

/// The answer of `app` to `request`, whose checks answer at once.
fn answered(app: &App<()>, request: Request<Vec<u8>>) -> Response {
    let Poll::Ready(response) = poll_once(app.answer(request)) else {
        panic!("a check that answers at once answers when it is first polled");
    };
    response
}

/// An application of `health`'s three routes, writing its lines to what it
/// answers beside it.
fn mounted(health: &Health) -> (App<()>, Arc<std::sync::Mutex<Vec<Line>>>) {
    let (lines, sink) = kept();
    let app = App::new(())
        .log(move |line: &Line| sink.write(line))
        .liveness("/livez")
        .unwrap()
        .readiness("/readyz", health)
        .unwrap()
        .doctor::<Operator>("/doctor", health)
        .unwrap();
    (app, lines)
}

/// The status, the type, whether a cache may keep it and the body of
/// `response`.
fn seen(response: &Response) -> (u16, &str, &str, &str) {
    (
        response.status().as_u16(),
        response.headers()[CONTENT_TYPE].to_str().unwrap(),
        response.headers()[CACHE_CONTROL].to_str().unwrap(),
        std::str::from_utf8(response.body()).unwrap(),
    )
}

/// The status and the body of `health`'s readiness.
fn readiness(health: &Health) -> (u16, String) {
    let (app, _) = mounted(health);
    let response = answered(&app, get("/readyz", false));
    let (status, media, cached, body) = seen(&response);
    assert_eq!((media, cached), (HEALTH_JSON, "no-store"));
    (status, body.to_owned())
}

/// The report `health`'s doctor answers an operator, read as JSON, and its
/// status.
fn reported(health: &Health) -> (u16, Value) {
    let (app, _) = mounted(health);
    let response = answered(&app, get("/doctor", true));
    let (status, media, cached, body) = seen(&response);
    assert_eq!((media, cached), ("application/json", "no-store"));
    (status, serde_json::from_str(body).unwrap())
}

#[test]
fn liveness_answers_that_it_is_up_whatever_its_checks_find() {
    let (check, asked) = Fixed::new("store", Finding::fail("down", "means", "todo"));
    let (app, _) = mounted(&Health::new("doctor").ready(check));
    let response = answered(&app, get("/livez", false));
    assert_eq!(
        seen(&response),
        (200, HEALTH_JSON, "no-store", r#"{"status":"pass"}"#)
    );
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn a_head_of_a_health_route_is_answered_with_no_body() {
    let (app, _) = mounted(&Health::new("doctor").ready(failed("store")));
    let head = |uri: &str| {
        let mut request = get(uri, true);
        *request.method_mut() = Method::HEAD;
        answered(&app, request)
    };
    let live = head("/livez");
    assert_eq!((live.status().as_u16(), live.body().len()), (200, 0));
    let ready = head("/readyz");
    assert_eq!((ready.status().as_u16(), ready.body().len()), (503, 0));
    assert_eq!(ready.headers()[CONTENT_TYPE], HEALTH_JSON);
    let report = head("/doctor");
    assert_eq!((report.status().as_u16(), report.body().len()), (503, 0));
}

#[test]
fn readiness_passes_where_each_check_holds_or_none_is_asked() {
    let pass = (200, r#"{"status":"pass"}"#.to_owned());
    assert_eq!(readiness(&Health::new("doctor")), pass);
    assert_eq!(
        readiness(
            &Health::new("doctor")
                .ready(ok("store"))
                .ready(skipped("queue"))
        ),
        pass
    );
    assert_eq!(
        readiness(&Health::new("doctor").ready(skipped("queue"))),
        pass
    );
}

#[test]
fn readiness_warns_where_a_check_warned_and_none_failed() {
    let health = Health::new("doctor")
        .ready(ok("store"))
        .ready(warned("egress"));
    assert_eq!(readiness(&health), (200, r#"{"status":"warn"}"#.to_owned()));
}

#[test]
fn readiness_fails_as_unavailable_where_a_check_failed() {
    let health = Health::new("doctor")
        .ready(warned("egress"))
        .ready(failed("store"))
        .ready(ok("queue"));
    assert_eq!(readiness(&health), (503, r#"{"status":"fail"}"#.to_owned()));
}

#[test]
fn readiness_names_each_check_that_did_not_hold_in_the_log_alone() {
    let health = Health::new("doctor")
        .ready(ok("store.reachable"))
        .ready(warned("egress.slow"))
        .ready(failed("queue.reachable"))
        .ready(skipped("files"));
    let (app, lines) = mounted(&health);
    let response = answered(&app, get("/readyz", false));
    let body = std::str::from_utf8(response.body()).unwrap();
    assert!(!body.contains("reachable") && !body.contains("egress"));
    let warnings: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.level() == Level::Warning)
        .map(|line| line.text().to_owned())
        .collect();
    assert_eq!(
        warnings,
        [
            "readiness: the check `egress.slow` came out warn",
            "readiness: the check `queue.reachable` came out fail",
        ]
    );
}

#[test]
fn readiness_asks_its_own_checks_alone_and_each_time_it_is_asked() {
    let (store, store_asked) = Fixed::new("store", Finding::ok("It answers."));
    let (config, config_asked) = Fixed::new("config", Finding::fail("off", "means", "todo"));
    let health = Health::new("doctor").ready(store).reported(config);
    let (app, _) = mounted(&health);
    for _ in 0..2 {
        assert_eq!(answered(&app, get("/readyz", false)).status(), 200);
    }
    assert_eq!(
        (
            store_asked.load(Ordering::SeqCst),
            config_asked.load(Ordering::SeqCst)
        ),
        (2, 0)
    );
}

#[test]
fn readiness_waits_for_a_check_that_has_not_answered() {
    let (app, _) = mounted(&Health::new("doctor").ready(Never));
    assert!(poll_once(app.answer(get("/readyz", false))).is_pending());
}

#[test]
fn the_report_is_refused_to_a_request_its_guard_refuses_and_runs_no_check() {
    let (check, asked) = Fixed::new("store", Finding::ok("It answers."));
    let (app, _) = mounted(&Health::new("doctor").ready(check));
    let refused = answered(&app, get("/doctor", false));
    assert_eq!((refused.status().as_u16(), refused.body().len()), (401, 0));
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn the_report_holds_every_check_in_the_order_it_was_given() {
    let health = Health::new("notes doctor")
        .reported(ok("config"))
        .ready(warned("store"))
        .reported(skipped("files"));
    let (status, report) = reported(&health);
    assert_eq!(status, 200);
    assert_eq!(
        report,
        json!({
            "version": 1,
            "name": "notes doctor",
            "status": "warn",
            "checks": [
                {
                    "id": "config", "title": "What a test checks", "status": "ok",
                    "what": "It holds.", "means": null, "todo": null,
                    "location": null, "evidence": [],
                },
                {
                    "id": "store", "title": "What a test checks", "status": "warn",
                    "what": "It is slow.", "means": "means", "todo": "todo",
                    "location": null, "evidence": [],
                },
                {
                    "id": "files", "title": "What a test checks", "status": "skip",
                    "what": "Not set.", "means": null, "todo": null,
                    "location": null, "evidence": [],
                },
            ],
        })
    );
}

#[test]
fn the_report_is_unavailable_where_a_check_failed_and_whole_where_none_was_given() {
    let (status, report) = reported(&Health::new("doctor").reported(failed("config")));
    assert_eq!((status, &report["status"]), (503, &json!("fail")));
    let (status, report) = reported(&Health::new("doctor"));
    assert_eq!(
        (status, report),
        (
            200,
            json!({ "version": 1, "name": "doctor", "status": "skip", "checks": [] })
        )
    );
    let (status, _) = reported(&Health::new("doctor").ready(ok("store")));
    assert_eq!(status, 200);
}

#[test]
fn the_report_prints_no_credential_its_evidence_holds() {
    let password = "Tr0ub4dor-and-3";
    let finding = Finding::fail("The store refused us.", "means", "todo")
        .shown(
            "address",
            SecretText::plain("postgres://notes:")
                .and_secret(Secret::new(password.to_owned()))
                .and("@db.internal/notes"),
        )
        .shown(
            "password",
            SecretText::secret(Secret::new(password.to_owned())),
        );
    let health = Health::new("doctor").ready(Fixed::finding("store", finding));
    let (app, _) = mounted(&health);
    let response = answered(&app, get("/doctor", true));
    let body = std::str::from_utf8(response.body()).unwrap();
    assert!(!body.contains(password), "{body}");
    let report: Value = serde_json::from_str(body).unwrap();
    let evidence = &report["checks"][0]["evidence"];
    assert_eq!(evidence[1], json!({ "name": "password", "value": null }));
    assert!(
        evidence[0]["value"]
            .as_str()
            .unwrap()
            .contains("db.internal")
    );
}

#[test]
fn health_shows_its_name_and_its_checks_ids_alone() {
    let health = Health::new("notes doctor")
        .ready(ok("store"))
        .reported(ok("config"));
    assert_eq!(
        format!("{health:?}"),
        r#"Health { name: "notes doctor", ready: ["store"], all: ["store", "config"] }"#
    );
}

#[test]
fn a_health_route_is_refused_where_its_template_is_routed_already() {
    let health = Health::new("doctor");
    let repeated =
        |app: Result<App<()>, RouteError>| matches!(app, Err(RouteError::Repeated { .. }));
    let app = || App::new(()).liveness("/health").unwrap();
    assert!(repeated(app().liveness("/health")));
    assert!(repeated(app().readiness("/health", &health)));
    assert!(repeated(app().doctor::<Operator>("/health", &health)));
}
