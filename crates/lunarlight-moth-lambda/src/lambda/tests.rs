use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use http::{HeaderMap, Method, Uri};
use jiff::tz::TimeZone;
use lunarlight_aws_lambda::{RequestId, RunError, step};
use lunarlight_clock::SystemClock;
use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_egress::{Egress, Policy};
use lunarlight_http::Headers;
use lunarlight_http::Method::{Get, Post};
use lunarlight_moth::{Fired, Holds, Peer, Text};
use lunarlight_moth_auth::{AppAuth, Bearer};
use lunarlight_moth_queue::AppQueues as _;
use lunarlight_moth_webhook::{AppWebhooks as _, JOB, Sending};
use lunarlight_queue::{Consumer, MessageId, Queues, Received, WorkError as Failed};
use lunarlight_rand::{SystemRandom, Undrawn};
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_secret::Secret;
use lunarlight_signin::Bearers;
use lunarlight_store::{Answer, Dialect, Sql, Statement, StoreError};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::{FakeResolver, FakeSubscribers, ScriptedHttp, answered};
use lunarlight_token::{Keys, Mint, Signing};
use lunarlight_webhook_sender::{RecordState, Subscriber, SubscriberId, Webhooks};

use super::*;
use crate::testing::{Chore, RUNTIME, SQS, answer, handed, runtime, sqs, taken};

/// The instants the tests' job was due at, each time it ran.
type Fires = Arc<Mutex<Vec<SystemTime>>>;

async fn hello() -> &'static str {
    "hello"
}

/// The target, the cookies and the body of the request.
async fn echo(target: Uri, headers: HeaderMap, Text(text): Text) -> String {
    let cookie = headers.get("cookie").and_then(|value| value.to_str().ok());
    format!("{target} {} {text}", cookie.unwrap_or("none"))
}

/// A job that writes down the instant it was due at.
async fn tidy(fires: Arc<Fires>, job: Fired) -> Result<(), io::Error> {
    fires.lock().unwrap().push(job.due());
    Ok(())
}

/// A job that fails, saying what it could not reach.
async fn stuck(_: Arc<Fires>, _: Fired) -> Result<(), io::Error> {
    Err(io::Error::other("mysql://root:hunter2@db timed out"))
}

/// Three in the morning, on UTC's wall clock.
fn nightly() -> Schedule {
    Schedule::new(Cron::parse("0 3 * * *").unwrap(), TimeZone::UTC)
}

/// An application of two routes and two jobs, whose runs write into
/// `fires`.
fn app(fires: &Fires) -> App<Fires> {
    App::new(Arc::clone(fires))
        .get("/hello", hello)
        .unwrap()
        .post("/echo", echo)
        .unwrap()
        .schedule("tidy", nightly(), tidy)
        .unwrap()
        .schedule("stuck", nightly(), stuck)
        .unwrap()
}

/// What `function` answers to `event`, written out, once it is waited for.
async fn waited(function: &impl Function, event: &str) -> Result<String, Failure> {
    let id = RequestId::new("r-1").unwrap();
    let invocation = Invocation::new(Context::new(id), event);
    let answer = function.invoked(invocation).await?;
    Ok(answer.expose().as_str().to_owned())
}

/// What `function`, made of fakes, answers to `event` at once.
fn invoked(function: &impl Function, event: &str) -> Result<String, Failure> {
    answered(waited(function, event)).unwrap()
}

/// The event the rule `rule` sends on its schedule, at three in the
/// morning of 14 December 2026.
fn fired(rule: &str) -> String {
    format!(
        r#"{{"id":"e-1","detail-type":"Scheduled Event","source":"aws.events","time":"2026-12-14T03:00:00Z","resources":["arn:aws:events:eu-west-1:123456789012:rule/{rule}"]}}"#
    )
}

/// A request of payload 2.0 to `path`, with `query`, by `method`.
fn request(method: &str, path: &str, query: &str) -> String {
    format!(
        r#"{{"version":"2.0","routeKey":"$default","rawPath":"{path}","rawQueryString":"{query}","cookies":["a=1","b=2"],"headers":{{"authorization":"Bearer t0ken","date":"today","x-trace":"on"}},"requestContext":{{"http":{{"method":"{method}","path":"{path}","sourceIp":"192.0.2.1"}},"requestId":"r"}},"body":"hi there","isBase64Encoded":false}}"#
    )
}

/// The body each request `http` was sent to `path` under the runtime API
/// carried.
fn posted(http: &ScriptedHttp) -> Vec<(String, String)> {
    http.sent()
        .iter()
        .filter(|request| request.method == Post)
        .map(|request| {
            let url = request.url.expose().as_str().to_owned();
            let path = url.trim_start_matches(RUNTIME).to_owned();
            (path, String::from_utf8(request.body.clone()).unwrap())
        })
        .collect()
}

#[test]
fn a_request_is_turned_into_one_of_the_http_crate_and_back() {
    let payload = RequestPayload::read(request("POST", "/echo", "x=1&y=2").as_bytes()).unwrap();
    let incoming = incoming(&payload).unwrap();
    assert_eq!(incoming.method(), Method::POST);
    assert_eq!(incoming.uri(), "/echo?x=1&y=2");
    assert_eq!(incoming.body(), b"hi there");
    let headers = incoming.headers();
    assert_eq!(headers.get("x-trace").unwrap(), "on");
    assert_eq!(headers.get("cookie").unwrap(), "a=1; b=2");
    // What `lunarlight-http` holds as a secret of a request is marked one, and
    // a header whose grammar has no room for a credential is not.
    let sensitive = |name| headers.get(name).unwrap().is_sensitive();
    assert!(sensitive("authorization") && sensitive("x-trace"));
    assert!(!sensitive("date"));
    assert_eq!(
        Peer::of(&incoming.into_parts().0).map(Peer::address),
        Some("192.0.2.1".parse().unwrap())
    );
    let payload = RequestPayload::read(request("GET", "/hello", "").as_bytes()).unwrap();
    assert_eq!(incoming_uri(&payload), Some("/hello".to_owned()));
    let payload = RequestPayload::read(request("GET", "/a b", "").as_bytes()).unwrap();
    assert_eq!(incoming_uri(&payload), None);
}

fn incoming_uri(payload: &RequestPayload) -> Option<String> {
    incoming(payload).map(|incoming| incoming.uri().to_string())
}

#[test]
fn a_client_past_its_limit_is_refused_by_the_address_lambda_names() {
    use lunarlight_moth::{Fails, RateLimits};
    use lunarlight_store::{Limit, Limiter, Rate};
    use lunarlight_testkit::{FakeKv, StoppedClock};

    let limiter = Limiter::new(
        FakeKv::default(),
        StoppedClock::default(),
        vec!["limits".to_owned()],
    );
    let per_client = Limit::new("per-client", Rate::every(Duration::from_secs(60)).burst(1));
    let limits = RateLimits::new(limiter).limit(per_client, Fails::Closed, Peer::subject_of);
    let function = Lambda::new(app(&Fires::default()).rate_limits(limits))
        .unwrap()
        .function();
    let first = invoked(&function, &request("GET", "/hello", "")).unwrap();
    assert!(first.starts_with(r#"{"statusCode":200,"#), "{first}");
    let second = invoked(&function, &request("GET", "/hello", "")).unwrap();
    assert!(second.starts_with(r#"{"statusCode":429,"#), "{second}");
    assert!(second.contains(r#""retry-after":"60""#), "{second}");
}

#[test]
fn a_request_is_answered_by_the_applications_routes() {
    let function = Lambda::new(app(&Fires::default())).unwrap().function();
    let answer = invoked(&function, &request("POST", "/echo", "x=1")).unwrap();
    assert!(answer.starts_with(r#"{"statusCode":200,"#), "{answer}");
    assert!(
        answer.contains(r#""body":"/echo?x=1 a=1; b=2 hi there""#),
        "{answer}"
    );
    let missing = invoked(&function, &request("GET", "/nowhere", "")).unwrap();
    assert!(missing.starts_with(r#"{"statusCode":404,"#), "{missing}");
    let unheld = invoked(&function, &request("GET", "/a b", "")).unwrap();
    assert_eq!(
        unheld,
        r#"{"statusCode":400,"headers":{},"body":"","isBase64Encoded":false}"#
    );
}

/// What `answer` gives as the id of its request.
fn id(answer: &str) -> String {
    let (_, rest) = answer.split_once(r#""x-request-id":""#).unwrap();
    rest.split('"').next().unwrap().to_owned()
}

#[test]
fn each_request_has_an_id_drawn_at_random_so_that_no_two_instances_share_one() {
    let function = || Lambda::new(app(&Fires::default())).unwrap().function();
    let asked = request("GET", "/hello", "");
    let drawn = [function(), function()].map(|function| id(&invoked(&function, &asked).unwrap()));
    assert_eq!(drawn[0].len(), 32, "{drawn:?}");
    assert_ne!(drawn[0], drawn[1]);
}

#[test]
fn a_handler_that_panics_is_answered_and_the_function_goes_on() {
    async fn panicking() -> &'static str {
        panic!("no row for password=hunter2")
    }
    let app = app(&Fires::default()).get("/panicking", panicking);
    let function = Lambda::new(app.unwrap()).unwrap().function();
    let broken = invoked(&function, &request("GET", "/panicking", "")).unwrap();
    assert!(broken.starts_with(r#"{"statusCode":500,"#), "{broken}");
    assert!(broken.contains("panicked"), "{broken}");
    assert!(!broken.contains("row"), "{broken}");
    let next = invoked(&function, &request("GET", "/hello", "")).unwrap();
    assert!(next.starts_with(r#"{"statusCode":200,"#), "{next}");
}

/// Whether the table answers: here, never.
struct Table;

impl lunarlight_doctor::Check for Table {
    fn id(&self) -> &'static str {
        "table.reachable"
    }

    fn title(&self) -> &'static str {
        "The table"
    }

    fn run(&self) -> impl Future<Output = lunarlight_doctor::Finding> + Send {
        std::future::ready(lunarlight_doctor::Finding::fail(
            "The table does not answer.",
            "Nothing the function keeps can be read or written.",
            "Grant the function's role the table.",
        ))
    }
}

/// A bearer token of the operator's for doctor's report, signed with
/// `key`, lasting an hour.
fn operator_token(key: SharedKey) -> String {
    let signing = Signing::hmac("ops-1", key).unwrap();
    let mint = Mint::new("doctor", Duration::from_secs(3600)).subject("operator");
    let crypto = RustCrypto::new(SystemRandom);
    let minted = answered(signing.mint(&crypto, &SystemRandom, &SystemClock, &mint));
    minted.unwrap().unwrap().token().expose().to_owned()
}

#[test]
fn health_is_answered_as_payload_2_0() {
    // The key the operator's bearer tokens are signed with, as an
    // application reads it from its secrets.
    let key = SharedKey::new(Secret::named("OPERATOR_KEY", vec![7; 32])).unwrap();
    let health = lunarlight_moth::Health::new("lambda doctor").ready(Table);
    let app = app(&Fires::default())
        .liveness("/livez")
        .unwrap()
        .readiness("/readyz", &health)
        .unwrap()
        .bearers_outliving_resets(
            Bearers::new(Keys::new().hmac("ops-1", key.clone()).unwrap(), "doctor"),
            RustCrypto::new(Undrawn),
            SystemClock,
        )
        .unwrap()
        .doctor::<Bearer>("/doctor", &health)
        .unwrap();
    let function = Lambda::new(app).unwrap().function();
    let live = invoked(&function, &request("GET", "/livez", "")).unwrap();
    let ready = invoked(&function, &request("GET", "/readyz", "")).unwrap();
    for (answer, status, body) in [
        (&live, 200, r#"{\"status\":\"pass\"}"#),
        (&ready, 503, r#"{\"status\":\"fail\"}"#),
    ] {
        assert!(
            answer.starts_with(&format!(r#"{{"statusCode":{status},"#)),
            "{answer}"
        );
        assert!(
            answer.contains(r#""content-type":"application/health+json""#),
            "{answer}"
        );
        assert!(answer.contains(r#""cache-control":"no-store""#), "{answer}");
        assert!(answer.contains(&format!(r#""body":"{body}""#)), "{answer}");
    }
    let refused = invoked(&function, &request("GET", "/doctor", "")).unwrap();
    assert!(refused.starts_with(r#"{"statusCode":401,"#), "{refused}");
    assert!(
        refused.contains(r#""www-authenticate":"Bearer error=\"invalid_token\"""#),
        "{refused}"
    );
    let operator = format!("Bearer {}", operator_token(key));
    let asked = request("GET", "/doctor", "").replace("Bearer t0ken", &operator);
    let report = invoked(&function, &asked).unwrap();
    assert!(report.starts_with(r#"{"statusCode":503,"#), "{report}");
    assert!(
        report.contains(r#""content-type":"application/json""#),
        "{report}"
    );
    assert!(report.contains(r#"\"id\":\"table.reachable\""#), "{report}");
}

#[test]
fn each_invocation_is_stepped_through_the_runtime_api_to_its_answer() {
    let consumer = Consumer::new(
        crate::testing::chores(),
        |_: Received<Chore>| async { Ok::<(), Failed>(()) },
        Undrawn,
    );
    let queues = Queues::new().with(consumer).unwrap();
    let aws = Arc::new(ScriptedHttp::default());
    let fires = Fires::default();
    let function = Lambda::new(app(&fires))
        .unwrap()
        .deliveries(Deliveries::new(queues, sqs(Arc::clone(&aws))))
        .function();
    let sqs_event = [
        r#"{"Records":[{"messageId":"s-1","receiptHandle":"h-1","body":""#,
        crate::testing::quoted_event("m-1", "sweep").as_str(),
        r#"","attributes":{"ApproximateReceiveCount":"1"},"eventSource":"aws:sqs","eventSourceARN":"arn:aws:sqs:eu-west-1:123456789012:app-mail"}]}"#,
    ]
    .concat();
    let next = format!("{RUNTIME}/invocation/next");
    let api = ScriptedHttp::default()
        .answering(
            Get,
            next.clone(),
            handed("r-1", &request("GET", "/hello", "")),
        )
        .answering(Post, format!("{RUNTIME}/invocation/r-1/response"), taken())
        .answering(Get, next.clone(), handed("r-2", &sqs_event))
        .answering(Post, format!("{RUNTIME}/invocation/r-2/response"), taken())
        .answering(Get, next.clone(), handed("r-3", &fired("tidy")))
        .answering(Post, format!("{RUNTIME}/invocation/r-3/response"), taken())
        .answering(Get, next.clone(), handed("r-4", r#"{"hello":"world"}"#))
        .answering(Post, format!("{RUNTIME}/invocation/r-4/error"), taken())
        .answering(Get, next.clone(), Response::new(500, Headers::new(), ""));
    for _ in 0..4 {
        assert_eq!(answered(step(&runtime(), &api, &function)).unwrap(), Ok(()));
    }
    let stopped = answered(step(&runtime(), &api, &function)).unwrap();
    assert_eq!(stopped, Err(RunError::Refused(500)));
    let posted = posted(&api);
    let paths: Vec<&str> = posted.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/invocation/r-1/response",
            "/invocation/r-2/response",
            "/invocation/r-3/response",
            "/invocation/r-4/error",
        ]
    );
    let bodies: Vec<&str> = posted.iter().map(|(_, body)| body.as_str()).collect();
    assert!(bodies[0].contains(r#""body":"hello""#), "{}", bodies[0]);
    assert_eq!(bodies[1], r#"{"batchItemFailures":[]}"#);
    assert_eq!(bodies[2], "{}");
    assert_eq!(fires.lock().unwrap().len(), 1);
    assert_eq!(
        bodies[3],
        Failure::new(
            Failure::UNHANDLED_EVENT,
            "the function takes HTTP requests, SQS's messages and scheduled events alone"
        )
        .written()
    );
    api.finish().unwrap();
    aws.finish().unwrap();
}

#[test]
fn an_event_the_function_has_nothing_for_fails_as_unhandled_or_unreadable() {
    let function = Lambda::new(app(&Fires::default())).unwrap().function();
    let batch = r#"{"Records":[{"messageId":"s-1","receiptHandle":"h-1","body":"{}","eventSource":"aws:sqs","eventSourceARN":"arn:aws:sqs:eu-west-1:123456789012:app-mail"}]}"#;
    let unhandled = invoked(&function, batch).unwrap_err();
    assert_eq!(unhandled.kind(), Failure::UNHANDLED_EVENT);
    assert_eq!(
        unhandled.message(),
        "the function has no queues, and was handed SQS's messages"
    );
    let unread = invoked(&function, r#"{"Records":[{"eventSource":"aws:sqs"}]}"#).unwrap_err();
    assert_eq!(unread.kind(), Failure::UNREADABLE_EVENT);
    assert_eq!(
        unread.message(),
        "a message of the batch is not as SQS writes one"
    );
}

#[test]
fn a_rule_fires_the_job_of_its_name_for_the_instant_it_fired_at() {
    let fires = Fires::default();
    let function = Lambda::new(app(&fires))
        .unwrap()
        .rules("notes-")
        .unwrap()
        .function();
    assert_eq!(invoked(&function, &fired("notes-tidy")).unwrap(), "{}");
    // 2026-12-14T03:00:00Z, in whole hours after 1970 began.
    let three = UNIX_EPOCH.checked_add(Duration::from_hours(499_227));
    assert_eq!(*fires.lock().unwrap(), [three.unwrap()]);
    for rule in ["tidy", "notes-sweep", "other-tidy"] {
        let unknown = invoked(&function, &fired(rule)).unwrap_err();
        assert_eq!(unknown.kind(), UNKNOWN_JOB);
        assert_eq!(
            unknown.message(),
            format!("no job of the function is started by the rule or the schedule {rule}")
        );
    }
    let failed = invoked(&function, &fired("notes-stuck")).unwrap_err();
    assert_eq!(failed.kind(), JOB_FAILED);
    assert_eq!(failed.message(), "the job `stuck` failed");
    assert_eq!(fires.lock().unwrap().len(), 1);
}

#[test]
fn the_rule_of_a_job_of_a_moment_runs_it_for_its_moment_once_that_came() {
    // 2026-12-14T03:00:00Z, the instant the rule fires at in [`fired`].
    let three = UNIX_EPOCH
        .checked_add(Duration::from_hours(499_227))
        .unwrap();
    let held = Arc::new(Mutex::new(None));
    let named = Arc::clone(&held);
    let fires = Fires::default();
    let app = App::new(Arc::clone(&fires)).schedule_at(
        "post",
        move |_| {
            let moment = *named.lock().unwrap();
            async move { Ok::<_, io::Error>(moment) }
        },
        tidy,
    );
    let lambda = Lambda::new(app.unwrap()).unwrap();
    assert_eq!(lambda.rule_names().collect::<Vec<_>>(), ["post"]);
    let function = lambda.function();
    assert_eq!(invoked(&function, &fired("post")).unwrap(), "{}");
    let later = three.checked_add(Duration::from_secs(1)).unwrap();
    *held.lock().unwrap() = Some(later);
    assert_eq!(invoked(&function, &fired("post")).unwrap(), "{}");
    assert!(fires.lock().unwrap().is_empty(), "no moment came");
    let earlier = three.checked_sub(Duration::from_secs(90)).unwrap();
    *held.lock().unwrap() = Some(earlier);
    assert_eq!(invoked(&function, &fired("post")).unwrap(), "{}");
    assert_eq!(*fires.lock().unwrap(), [earlier]);
}

#[test]
fn every_job_is_one_a_rule_can_start_after_the_prefix() {
    let fires = Fires::default();
    let lambda = Lambda::new(app(&fires)).unwrap();
    assert_eq!(lambda.rule_names().collect::<Vec<_>>(), ["tidy", "stuck"]);
    let lambda = lambda.rules("notes-").unwrap();
    assert_eq!(
        lambda.rule_names().collect::<Vec<_>>(),
        ["notes-tidy", "notes-stuck"]
    );
    assert!(lambda.rules("").is_ok());
    let fits = Lambda::new(app(&fires)).unwrap().rules(&"p".repeat(59));
    assert!(fits.is_ok());
    let long = Lambda::new(app(&fires)).unwrap().rules(&"p".repeat(60));
    let long = long.unwrap_err();
    assert_eq!(long, RuleError::Job("stuck".to_owned()));
    assert_eq!(long.kind(), "job");
    assert_eq!(
        long.to_string(),
        "the job `stuck` cannot be started by a rule: a rule's name is 1 to 64 ASCII letters, \
         digits, `.`, `-` and `_`, the prefix among them"
    );
    let slashed = Lambda::new(app(&fires)).unwrap().rules("notes/");
    let slashed = slashed.unwrap_err();
    assert_eq!(slashed, RuleError::Prefix("notes/".to_owned()));
    assert_eq!(slashed.kind(), "prefix");
    assert_eq!(
        slashed.to_string(),
        "the prefix `notes/` holds a byte no rule's name may"
    );
    let spaced = app(&fires).schedule("tidy up", nightly(), tidy).unwrap();
    assert_eq!(
        Lambda::new(spaced).unwrap_err(),
        RuleError::Job("tidy up".to_owned())
    );
    let longest = app(&fires).schedule("j".repeat(64), nightly(), tidy);
    assert!(Lambda::new(longest.unwrap()).is_ok());
    let longer = app(&fires).schedule("j".repeat(65), nightly(), tidy);
    assert_eq!(
        Lambda::new(longer.unwrap()).unwrap_err(),
        RuleError::Job("j".repeat(65))
    );
}

#[test]
fn an_application_starts_its_steps_before_it_serves() {
    let started = App::new(()).starting("ready", async { Ok::<(), io::Error>(()) });
    let started = Lambda::new(started).unwrap();
    let started = answered(started.start()).unwrap().unwrap();
    // Its log is timed, as Lambda reads the time of each line.
    let line = started.app.host_line(lunarlight_log::Level::Info, "ready");
    assert!(line.time().is_some());
    let failing = App::new(()).starting("migrate", async {
        Err::<(), io::Error>(io::Error::other("the database is gone"))
    });
    let failing = Lambda::new(failing).unwrap();
    let error = answered(failing.start()).unwrap().unwrap_err();
    assert!(error.to_string().contains("migrate"), "{error}");
}

#[test]
fn an_application_that_keeps_its_consumers_from_its_deliveries_is_not_started() {
    let fires = Fires::default();
    let chores = |_: Received<Chore>| async { Ok::<(), Failed>(()) };
    let consumer = Consumer::new(crate::testing::chores(), chores, Undrawn);
    let mut app = app(&fires).queue(consumer).unwrap();
    let queues = app.take_queues().unwrap();
    assert_eq!(queues.names().count(), 1);
    let started = answered(Lambda::new(app).unwrap().start()).unwrap();
    assert!(started.is_ok(), "its jobs are the rules'");
    let chores = |_: Received<Chore>| async { Ok::<(), Failed>(()) };
    let consumer = Consumer::new(crate::testing::chores(), chores, Undrawn);
    let kept = App::new(()).queue(consumer).unwrap();
    let refused = answered(Lambda::new(kept).unwrap().start()).unwrap();
    assert_eq!(
        refused.unwrap_err().to_string(),
        "the application keeps what its host does not run: the consumers of its queues"
    );
}

/// What does the work the program hands itself.
struct Own;

impl Function for Own {
    fn invoked(
        &self,
        invocation: Invocation,
    ) -> impl Future<Output = Result<SecretText, Failure>> + Send {
        std::future::ready(match std::str::from_utf8(invocation.event()) {
            Ok(event) if event.contains("release") => Ok(SecretText::plain(event)),
            _ => Err(Failure::new("Own.Unknown", "the work is none it does")),
        })
    }
}

#[test]
fn an_event_of_the_program_s_own_is_its_own_function_s_and_no_other_is() {
    let fires = Fires::default();
    let lambda = Lambda::new(app(&fires)).unwrap().otherwise(Own);
    assert!(format!("{lambda:?}").contains("otherwise: true"));
    let function = lambda.function();
    let released = invoked(&function, r#"{"release":7}"#).unwrap();
    assert_eq!(released, r#"{"release":7}"#);
    // It is handed over as it came, to the byte.
    let spaced = " {\n\t\"release\" : 7.0,\r\n \"of\":\"\\u00e9 é\" } ";
    assert_eq!(invoked(&function, spaced).unwrap(), spaced);
    let unknown = invoked(&function, r#"{"hello":"world"}"#).unwrap_err();
    assert_eq!(unknown.kind(), "Own.Unknown");
    // What Lambda sends goes where it went.
    let hello = invoked(&function, &request("GET", "/hello", "release")).unwrap();
    assert!(hello.contains(r#""body":"hello""#), "{hello}");
    assert_eq!(invoked(&function, &fired("tidy")).unwrap(), "{}");
    assert_eq!(fires.lock().unwrap().len(), 1);
    let unread = r#"{"Records":[{"eventSource":"aws:sqs","release":1}]}"#;
    let unread = invoked(&function, unread).unwrap_err();
    assert_eq!(unread.kind(), Failure::UNREADABLE_EVENT);
}

#[test]
fn a_function_shows_its_routes_and_what_it_takes_and_never_its_context() {
    let fires = Fires::default();
    let lambda = Lambda::new(app(&fires)).unwrap().rules("notes-").unwrap();
    let shown = format!("{lambda:?}");
    for said in [
        "routes: 2",
        "deliveries: false",
        r#"prefix: "notes-""#,
        "otherwise: false",
    ] {
        assert!(shown.contains(said), "{shown}");
    }
    let function = format!("{:?}", lambda.function());
    for said in ["Answering", "Events", r#"prefix: "notes-""#] {
        assert!(function.contains(said), "{function}");
    }
}

#[test]
fn a_batch_reaches_sqs_through_the_deliveries_it_is_given() {
    let aws = Arc::new(ScriptedHttp::default().answering(Post, SQS, answer("{}")));
    let consumer = Consumer::new(
        crate::testing::chores(),
        |_: Received<Chore>| async { Err::<(), Failed>(Failed::again("later")) },
        Undrawn,
    );
    let queues = Queues::new().with(consumer).unwrap();
    let function = Lambda::new(app(&Fires::default()))
        .unwrap()
        .deliveries(Deliveries::new(queues, sqs(Arc::clone(&aws))))
        .function();
    let batch = [
        r#"{"Records":[{"messageId":"s-1","receiptHandle":"h-1","body":""#,
        crate::testing::quoted_event("m-1", "sweep").as_str(),
        r#"","eventSource":"aws:sqs","eventSourceARN":"arn:aws:sqs:eu-west-1:123456789012:app-mail"}]}"#,
    ]
    .concat();
    assert_eq!(
        invoked(&function, &batch).unwrap(),
        r#"{"batchItemFailures":[{"itemIdentifier":"s-1"}]}"#
    );
    aws.finish().unwrap();
}

const HOOK: &str = "https://billing.out-there/hooks";

/// The webhooks an application keeps in `S`, a database it brings: the
/// host's own store has no SQL.
type Hooks<S> = Webhooks<FakeSubscribers, Arc<ScriptedHttp>, FakeResolver, S, SystemClock, Undrawn>;

fn billing() -> SubscriberId {
    SubscriberId::new("billing").unwrap()
}

/// The webhooks kept in `sql` and sent through `http`.
fn hooks<S: Sql + Clone>(sql: S, http: &Arc<ScriptedHttp>) -> Arc<Hooks<S>> {
    let subscriber = Subscriber::new(HOOK, Secret::new("whsec_AAAA"));
    let subscribers = FakeSubscribers::default().with(billing(), subscriber);
    let resolver = FakeResolver::default().with("billing.out-there", [[192, 88, 99, 10]]);
    let client = Egress::new(Arc::clone(http), resolver, Policy::STANDARD);
    Arc::new(Webhooks::new(subscribers, client, sql, SystemClock, Undrawn).unwrap())
}

/// What an application that brings a database holds.
struct Shop {
    sql: Arc<SqliteSql>,
    hooks: Arc<Hooks<Arc<SqliteSql>>>,
}

impl Holds<Arc<Hooks<Arc<SqliteSql>>>> for Shop {
    fn part(&self) -> Arc<Hooks<Arc<SqliteSql>>> {
        Arc::clone(&self.hooks)
    }
}

/// What an application whose database is away holds: its webhooks alone.
struct Unbrought(Arc<Hooks<Away>>);

impl Holds<Arc<Hooks<Away>>> for Unbrought {
    fn part(&self) -> Arc<Hooks<Away>> {
        Arc::clone(&self.0)
    }
}

/// Writes a webhook in the application's database.
async fn tell(Sending(hooks): Sending<Hooks<Arc<SqliteSql>>>, shop: Arc<Shop>) -> &'static str {
    let id = MessageId::new("order-7").unwrap();
    let event = crate::testing::chores().outgoing(id, &Chore("tell".to_owned()));
    let statements = hooks.statements([&billing()], &event.unwrap()).unwrap();
    shop.sql.transaction(statements).await.unwrap();
    "told"
}

#[tokio::test]
async fn webhooks_in_a_database_the_application_brings_are_sent_by_their_rule() {
    let sql = Arc::new(SqliteSql::in_memory().unwrap());
    let taken = Response::new(200, Headers::new(), "");
    let http = Arc::new(ScriptedHttp::default().answering(Post, HOOK, taken));
    let hooks = hooks(Arc::clone(&sql), &http);
    let shop = Shop {
        sql,
        hooks: Arc::clone(&hooks),
    };
    let app = App::new(shop).post("/orders", tell).unwrap();
    let app = app
        .run_webhooks::<Hooks<Arc<SqliteSql>>>(nightly())
        .unwrap();
    let function = Lambda::new(app).unwrap().rules("notes-").unwrap();
    assert_eq!(
        function.rule_names().collect::<Vec<_>>(),
        ["notes-webhooks"]
    );
    let function = function.start().await.unwrap().function();
    let told = waited(&function, &request("POST", "/orders", "")).await;
    assert!(told.unwrap().contains("told"));
    assert_eq!(http.sent().len(), 0, "it waits for its rule");
    let fired = waited(&function, &fired("notes-webhooks")).await;
    assert_eq!(fired.unwrap(), "{}");
    let records = hooks.records(&billing(), 9).await.unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].state(), RecordState::Taken);
    http.finish().unwrap();
}

#[test]
fn an_application_that_writes_webhooks_and_has_no_database_for_them_is_not_started() {
    let sql = Arc::new(SqliteSql::in_memory().unwrap());
    let http = Arc::new(ScriptedHttp::default());
    let hooks = hooks(Arc::clone(&sql), &http);
    let app = App::new(Shop { sql, hooks }).post("/orders", tell).unwrap();
    let refused = answered(Lambda::new(app).unwrap().start()).unwrap();
    let refused = refused.unwrap_err();
    assert_eq!(refused.kind(), "unwired");
    assert!(
        refused.to_string().contains("the webhooks it sends"),
        "{refused}"
    );
    http.finish().unwrap();
}

/// A database that is not there.
#[derive(Clone)]
struct Away;

impl Sql for Away {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn transaction(
        &self,
        _: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        std::future::ready(Err(StoreError::unavailable("no database")))
    }
}

#[test]
fn an_application_whose_webhooks_database_is_away_is_not_started() {
    let http = Arc::new(ScriptedHttp::default());
    let app = App::new(Unbrought(hooks(Away, &http))).run_webhooks::<Hooks<Away>>(nightly());
    let refused = answered(Lambda::new(app.unwrap()).unwrap().start()).unwrap();
    assert_eq!(refused.unwrap_err().step(), Some(JOB));
    http.finish().unwrap();
}

#[test]
fn a_job_an_answer_or_a_job_wakes_is_not_run_and_the_application_says_so() {
    let wake = || Wake::at("tidy", UNIX_EPOCH);
    let fires = Fires::default();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::clone(&lines);
    let app = app(&fires)
        .get("/wake", move || async move {
            let mut answer = lunarlight_moth::Response::new(b"woken".to_vec());
            wake().on(&mut answer);
            answer
        })
        .unwrap()
        .schedule("waking", nightly(), move |_, _| async move {
            Ok::<_, io::Error>(wake())
        })
        .unwrap()
        .log(move |line: &lunarlight_log::Line| {
            written.lock().unwrap().push(line.text().to_owned());
        });
    let function = Lambda::new(app).unwrap().function();
    let answer = invoked(&function, &request("GET", "/wake", "")).unwrap();
    assert!(answer.contains(r#""statusCode":200"#), "{answer}");
    assert_eq!(invoked(&function, &fired("waking")).unwrap(), "{}");
    let unwoken = "the job `tidy` was to be woken, and is not: its host waits for no instant";
    let lines = lines.lock().unwrap();
    let said = lines.iter().filter(|line| *line == unwoken).count();
    assert_eq!(said, 2, "{lines:?}");
    assert!(fires.lock().unwrap().is_empty());
}
