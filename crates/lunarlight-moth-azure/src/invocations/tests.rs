use std::io;
use std::sync::Mutex;

use jiff::tz::TimeZone;
use lunarlight_clock::SystemClock;
use lunarlight_json::{Value, quoted};
use lunarlight_moth::{Fired, Runs, Unheld};
use lunarlight_moth_hyper::testing::{Errand, Kept, errand_queue, kept, redacted, said};
use lunarlight_moth_queue::{AppQueues as _, Consumers};
use lunarlight_queue::{
    AsideKind, Consumer, DEAD_ASIDE, DEAD_ATTEMPTS, DEAD_QUEUE, Received, UNREAD, WorkError,
};
use lunarlight_rand::{SystemRandom, Undrawn};
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_testkit::answered;

use super::*;

/// The instants the tests' job was due at, each time it ran.
type Fires = Arc<Mutex<Vec<SystemTime>>>;

/// A job that writes down the instant it was due at, once it is sure it
/// is the one fired.
async fn tidy(fires: Arc<Fires>, job: Fired) -> Result<(), io::Error> {
    assert_eq!(job.name(), "tidy");
    fires.lock().unwrap().push(job.due());
    Ok(())
}

/// A job that fails, saying what it could not reach.
async fn stuck(_: Arc<Fires>, _: Fired) -> Result<(), io::Error> {
    Err(io::Error::other("mysql://root:hunter2@db timed out"))
}

/// Each errand's work: 1 is done, 2 may pass if tried again, and any other
/// never will.
async fn work(received: Received<Errand>) -> Result<(), WorkError> {
    match received.message().0 {
        1 => Ok(()),
        2 => Err(WorkError::again("the service is down")),
        _ => Err(WorkError::never("there is no such errand")),
    }
}

/// Three in the morning, on the wall clock of `zone`.
fn at_three(zone: TimeZone) -> Schedule {
    Schedule::new(Cron::parse("0 3 * * *").unwrap(), zone)
}

/// The invocations of an application of two jobs and a queue of errands,
/// whose runs write into `fires`, its lines into `notes`.
fn invocations(fires: &Fires, notes: Notes) -> Invocations<Fires, Unheld> {
    let app = App::new(Arc::clone(fires))
        .get("/api/hello", || async { "hello" })
        .unwrap()
        .schedule("tidy", at_three(TimeZone::UTC), tidy)
        .unwrap()
        .schedule("stuck", at_three(TimeZone::UTC), stuck)
        .unwrap()
        .queue(Consumer::new(errand_queue().unwrap(), work, Undrawn))
        .unwrap()
        .random(SystemRandom)
        .clock(SystemClock);
    let runs = Runs::nothing().jobs().afterwards().feature::<Consumers>();
    let mut app = answered(app.start(runs)).unwrap().unwrap();
    let queues = app.take_queues();
    Invocations::new(Arc::new(app), queues, Wakes::none(), notes)
}

/// The invocations of the tests' application, and the lines it says.
fn functions() -> (Invocations<Fires, Unheld>, Fires, Kept) {
    let fires = Arc::new(Mutex::new(Vec::new()));
    let (notes, lines) = redacted();
    (invocations(&fires, notes), fires, lines)
}

/// The answer of `invocations` to `body` posted to `path`: its status, and
/// its body as text.
fn invoked(invocations: &Invocations<Fires, Unheld>, path: &str, body: &str) -> (u16, String) {
    let request = Request::post(path).body(body.as_bytes().to_vec()).unwrap();
    assert!(invocations.takes(request.method(), request.uri().path()));
    let answer = answered(invocations.answer(request)).unwrap();
    assert_eq!(answer.headers()[CONTENT_TYPE], "application/json");
    let status = answer.status().as_u16();
    (status, String::from_utf8(answer.into_body()).unwrap())
}

/// The invocation of a timer's function, invoked at `now`.
fn timer(now: &str) -> String {
    format!(
        r#"{{"Data":{{"timer":{{"IsPastDue":false}}}},"Metadata":{{"sys":{{"MethodName":"tidy","UtcNow":"{now}"}}}}}}"#
    )
}

/// The invocation of the queue's function, of `message` written as JSON,
/// and the metadata `metadata`.
fn queued(message: &str, metadata: &str) -> String {
    format!(r#"{{"Data":{{"{MESSAGE}":{message}}},"Metadata":{metadata}}}"#)
}

/// The event the errand `n` is sent as under `id`.
fn event(id: &str, n: u64) -> String {
    let queue = errand_queue().unwrap();
    let outgoing = queue.outgoing(MessageId::new(id).unwrap(), &Errand(n));
    outgoing.unwrap().envelope()
}

/// The letter an answer sets aside, read: each of `names` as it is written.
fn aside(answer: &str, names: &[&str]) -> Vec<String> {
    let document = lunarlight_json::parse(answer, &Options::new()).unwrap();
    let outputs = document.root().get(Step::Key("Outputs")).unwrap();
    let letter = outputs.get(Step::Key(ASIDE)).unwrap().as_str().unwrap();
    let letter = lunarlight_json::parse(letter, &Options::new()).unwrap();
    let root = letter.root();
    names
        .iter()
        .map(|name| root.get(Step::Key(name)).unwrap().raw().to_owned())
        .collect()
}

/// An instant as RFC 3339 writes it.
fn instant(written: &str) -> SystemTime {
    SystemTime::try_from(written.parse::<Timestamp>().unwrap()).unwrap()
}

const DONE: &str = r#"{"Outputs":{},"Logs":[],"ReturnValue":null}"#;

#[test]
fn a_timer_fires_its_job_for_the_instant_of_its_schedule() {
    let (invocations, fires, _) = functions();
    // Late by a moment, as a timer often is.
    let answer = invoked(&invocations, "/tidy", &timer("2026-12-14T03:00:02.5Z"));
    assert_eq!(answer, (200, DONE.to_owned()));
    // A moment early, as the Functions host's clock may be.
    let early = invoked(&invocations, "/tidy", &timer("2026-12-15T02:59:59.5Z"));
    assert_eq!(early.0, 200);
    assert_eq!(
        *fires.lock().unwrap(),
        [
            instant("2026-12-14T03:00:00Z"),
            instant("2026-12-15T03:00:00Z")
        ]
    );
}

#[test]
fn a_timer_far_from_its_schedule_is_run_for_the_instant_it_was_invoked_at() {
    let (invocations, fires, _) = functions();
    // An hour and a second after its instant, which is past `DUE_BEFORE`.
    invoked(&invocations, "/tidy", &timer("2026-12-14T04:00:01Z"));
    // Two seconds before its instant, which is past `DUE_AFTER`.
    invoked(&invocations, "/tidy", &timer("2026-12-14T02:59:58Z"));
    assert_eq!(
        *fires.lock().unwrap(),
        [
            instant("2026-12-14T04:00:01Z"),
            instant("2026-12-14T02:59:58Z")
        ]
    );
}

#[test]
fn the_window_a_due_instant_is_looked_for_in_is_an_hour_before_and_a_second_after() {
    assert_eq!(DUE_BEFORE, Duration::from_secs(3_600));
    assert_eq!(DUE_AFTER, Duration::from_secs(1));
    let (invocations, fires, _) = functions();
    // An hour after its instant, the edge of `DUE_BEFORE`, which is not in it.
    invoked(&invocations, "/tidy", &timer("2026-12-14T04:00:00Z"));
    // A second before it, the edge of `DUE_AFTER`, which is.
    invoked(&invocations, "/tidy", &timer("2026-12-15T02:59:59Z"));
    assert_eq!(
        *fires.lock().unwrap(),
        [
            instant("2026-12-14T04:00:00Z"),
            instant("2026-12-15T03:00:00Z")
        ]
    );
}

#[test]
fn a_timer_is_run_for_its_own_job_s_instant_and_not_another_s() {
    let fires = Arc::new(Mutex::new(Vec::new()));
    let half_past = Schedule::new(Cron::parse("30 3 * * *").unwrap(), TimeZone::UTC);
    let app = App::new(Arc::clone(&fires))
        .schedule("tidy", at_three(TimeZone::UTC), tidy)
        .unwrap()
        .schedule("later", half_past, stuck)
        .unwrap()
        .random(SystemRandom)
        .clock(SystemClock);
    let app = answered(app.start(Runs::nothing().jobs()))
        .unwrap()
        .unwrap();
    let invocations = Invocations::new(Arc::new(app), None, Wakes::none(), kept(None).0);
    // Half past three, the other job's instant, which is not this one's.
    invoked(&invocations, "/tidy", &timer("2026-12-14T03:30:00.5Z"));
    assert_eq!(*fires.lock().unwrap(), [instant("2026-12-14T03:00:00Z")]);
}

#[test]
fn a_timer_that_names_no_instant_is_refused() {
    let (invocations, fires, lines) = functions();
    let no_time = r#"{"Data":{},"Metadata":{"sys":{"MethodName":"tidy"}}}"#;
    let (status, body) = invoked(&invocations, "/tidy", no_time);
    assert_eq!(status, 400);
    assert!(body.contains("names no instant"), "{body}");
    let bad_time = r#"{"Data":{},"Metadata":{"sys":{"UtcNow":"today"}}}"#;
    assert_eq!(invoked(&invocations, "/tidy", bad_time).0, 400);
    assert!(fires.lock().unwrap().is_empty());
    assert_eq!(
        said(&lines),
        [
            "warning the invocation of a timer names no instant it was invoked at",
            "warning the invocation of a timer names no instant it was invoked at"
        ]
    );
}

#[test]
fn a_job_that_fails_is_answered_so_and_its_fault_is_not_said() {
    let (invocations, _, _) = functions();
    let (status, body) = invoked(&invocations, "/stuck", &timer("2026-12-14T03:00:00Z"));
    assert_eq!(status, 500);
    assert!(body.contains("stuck"), "{body}");
    assert!(!body.contains("hunter2"), "{body}");
}

#[test]
fn an_invocation_that_is_no_json_object_is_refused() {
    let (invocations, fires, lines) = functions();
    for body in [
        "not json",
        "[1]",
        r#"{"Metadata":{}}"#,
        r#"{"Data":{},"Data":{}}"#,
    ] {
        let (status, answer) = invoked(&invocations, "/tidy", body);
        assert_eq!(status, 400, "{body}");
        assert!(answer.contains("not a JSON object"), "{answer}");
    }
    let bytes = Request::post("/tidy").body(vec![0xff]).unwrap();
    let answer = answered(invocations.answer(bytes)).unwrap();
    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
    assert!(fires.lock().unwrap().is_empty());
    assert_eq!(said(&lines).len(), 5);
}

#[test]
fn a_request_is_an_invocation_where_it_posts_to_a_function_s_name() {
    let (invocations, _, _) = functions();
    let takes = |method: Method, path: &str| invocations.takes(&method, path);
    assert!(takes(Method::POST, "/tidy"));
    assert!(takes(Method::POST, "/errands"));
    assert!(!takes(Method::GET, "/tidy"));
    assert!(!takes(Method::PUT, "/errands"));
    // A client's request, forwarded under the route prefix.
    assert!(!takes(Method::POST, "/api/tidy"));
    assert!(!takes(Method::POST, "/tidy/"));
    assert!(!takes(Method::POST, "tidy"));
    assert!(!takes(Method::POST, "/hello"));
    assert!(!takes(Method::POST, "/"));
}

#[test]
fn a_path_that_names_no_function_is_not_found() {
    let (invocations, _, _) = functions();
    let request = Request::post("/mop").body(Vec::new()).unwrap();
    let answer = answered(invocations.answer(request)).unwrap();
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
}

#[test]
fn an_application_with_no_queue_takes_only_its_jobs() {
    let fires = Arc::new(Mutex::new(Vec::new()));
    let app = App::new(Arc::clone(&fires))
        .schedule("tidy", at_three(TimeZone::UTC), tidy)
        .unwrap()
        .random(SystemRandom)
        .clock(SystemClock);
    let app = answered(app.start(Runs::nothing().jobs()))
        .unwrap()
        .unwrap();
    let invocations = Invocations::new(Arc::new(app), None, Wakes::none(), kept(None).0);
    assert!(invocations.takes(&Method::POST, "/tidy"));
    assert!(!invocations.takes(&Method::POST, "/errands"));
    assert!(format!("{invocations:?}").starts_with("Invocations { queues: None"));
}

#[test]
fn a_message_that_is_done_is_let_go_of() {
    let (invocations, _, _) = functions();
    let message = quoted(&event("m-1", 1));
    let answer = invoked(&invocations, "/errands", &queued(&message, "{}"));
    assert_eq!(answer, (200, DONE.to_owned()));
}

#[test]
fn a_message_handed_over_as_json_is_read_as_it_is_written() {
    let (invocations, _, _) = functions();
    let answer = invoked(&invocations, "/errands", &queued(&event("m-1", 1), "{}"));
    assert_eq!(answer, (200, DONE.to_owned()));
}

#[test]
fn a_message_to_try_again_fails_its_invocation() {
    let (invocations, _, _) = functions();
    let message = quoted(&event("m-2", 2));
    let (status, body) = invoked(&invocations, "/errands", &queued(&message, "{}"));
    assert_eq!(status, 500);
    assert!(body.contains("tried again"), "{body}");
    assert!(body.contains(r#""Outputs":{}"#), "{body}");
}

#[test]
fn a_message_set_aside_is_sent_on_as_its_letter() {
    let (invocations, _, _) = functions();
    let message = quoted(&event("m-3", 3));
    let metadata = r#"{"DequeueCount":2,"Id":"q-3"}"#;
    let (status, body) = invoked(&invocations, "/errands", &queued(&message, metadata));
    assert_eq!(status, 200);
    let letter = aside(&body, &["id", DEAD_QUEUE, DEAD_ATTEMPTS, DEAD_ASIDE]);
    let refused = quoted(AsideKind::Refused.name());
    assert_eq!(
        letter,
        [
            r#""m-3""#.to_owned(),
            quoted("errands"),
            "2".to_owned(),
            refused
        ]
    );
}

#[test]
fn a_message_s_try_is_counted_as_a_number_or_its_digits() {
    let (invocations, _, _) = functions();
    let message = quoted(&event("m-3", 3));
    for (metadata, attempt) in [
        (r#"{"DequeueCount":"4"}"#, "4"),
        (r#"{"DequeueCount":5}"#, "5"),
        ("{}", "1"),
        (r#"{"DequeueCount":"many"}"#, "1"),
        (r#"{"DequeueCount":0}"#, "1"),
        (r#"{"DequeueCount":4294967296}"#, "1"),
    ] {
        let (_, body) = invoked(&invocations, "/errands", &queued(&message, metadata));
        assert_eq!(aside(&body, &[DEAD_ATTEMPTS]), [attempt], "{metadata}");
    }
}

#[test]
fn a_message_that_is_no_event_is_set_aside_by_the_queue_s_id_of_it() {
    let (invocations, _, _) = functions();
    let metadata = r#"{"DequeueCount":1,"Id":"q-9"}"#;
    let (status, body) = invoked(&invocations, "/errands", &queued(r#""mop""#, metadata));
    assert_eq!(status, 200);
    let letter = aside(&body, &["id", "type", DEAD_ASIDE]);
    let unreadable = quoted(AsideKind::Unreadable.name());
    assert_eq!(letter, [quoted("q-9"), quoted(UNREAD), unreadable]);
}

#[test]
fn a_message_that_is_no_event_and_has_no_id_fails_its_invocation() {
    let (invocations, _, lines) = functions();
    for metadata in ["{}", r#"{"Id":""}"#, r#"{"Id":7}"#] {
        let (status, body) = invoked(&invocations, "/errands", &queued(r#""mop""#, metadata));
        assert_eq!(status, 500, "{metadata}");
        assert!(body.contains("no id"), "{body}");
    }
    let lost = "error a message that is no event has no id it can be set aside by";
    assert_eq!(said(&lines), [lost, lost, lost]);
}

#[test]
fn a_queue_s_invocation_that_names_no_message_is_refused() {
    let (invocations, _, lines) = functions();
    let (status, body) = invoked(&invocations, "/errands", r#"{"Data":{},"Metadata":{}}"#);
    assert_eq!(status, 400);
    assert!(body.contains("names no message"), "{body}");
    assert_eq!(
        said(&lines),
        ["warning the invocation of a queue's trigger names no message"]
    );
}

#[test]
fn an_answer_is_written_as_the_functions_host_reads_one() {
    let written = answer(StatusCode::OK, Some(r#"{"id":"m"}"#), &["one", "two"]);
    assert_eq!(written.status(), StatusCode::OK);
    let body = String::from_utf8(written.into_body()).unwrap();
    assert_eq!(
        body,
        r#"{"Outputs":{"aside":"{\"id\":\"m\"}"},"Logs":["one","two"],"ReturnValue":null}"#
    );
    let document = lunarlight_json::parse(&body, &Options::new()).unwrap();
    let returned = document.root().get(Step::Key("ReturnValue")).unwrap();
    assert!(matches!(returned.value(), Value::Null));
}

#[test]
fn the_bindings_have_the_names_a_function_s_json_gives_them() {
    assert_eq!(MESSAGE, "message");
    assert_eq!(ASIDE, "aside");
}

#[test]
fn a_timer_looks_at_a_job_of_a_moment_and_runs_it_once_that_has_come() {
    let moment = instant("2026-12-14T03:00:00Z");
    let held = Arc::new(Mutex::new(Some(moment)));
    let (asked, posted) = (Arc::clone(&held), Arc::clone(&held));
    let runs = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&runs);
    let app = App::new(())
        .schedule_at(
            "post",
            move |_| {
                let earliest = *asked.lock().unwrap();
                async move { Ok::<_, io::Error>(earliest) }
            },
            move |_, fired: Fired| {
                noted.lock().unwrap().push(fired.due());
                *posted.lock().unwrap() = None;
                async { Ok::<(), io::Error>(()) }
            },
        )
        .unwrap();
    let app = answered(app.start(Runs::nothing().jobs()))
        .unwrap()
        .unwrap();
    let (lines, _) = redacted();
    let invocations = Invocations::new(Arc::new(app), None, Wakes::none(), lines);
    for (now, ran) in [
        ("2026-12-14T02:59:59Z", 0),
        ("2026-12-14T03:00:30Z", 1),
        ("2026-12-14T03:01:30Z", 1),
    ] {
        let request = Request::post("/post").body(timer(now).into_bytes());
        let request = request.unwrap();
        assert!(invocations.takes(request.method(), request.uri().path()));
        let answer = answered(invocations.answer(request)).unwrap();
        assert_eq!(answer.status(), StatusCode::OK, "{now}");
        assert_eq!(runs.lock().unwrap().len(), ran, "{now}");
    }
    assert_eq!(*runs.lock().unwrap(), [moment]);
}
