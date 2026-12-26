use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use jiff::tz::TimeZone;
use lunarlight_http::Listening;
use lunarlight_json::{New, Node};
use lunarlight_moth::{After, Feature, Fired, Limits};
use lunarlight_queue::{Consumer, Envelope, Failure, Message, Queue, QueueName, Received, Unfit};
use lunarlight_rand::Undrawn;
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_testkit::answered;
use lunarlight_workflow::{Flow, Steps, Stop, Workflow, WorkflowName};

use super::*;

async fn hello() -> &'static str {
    "hello"
}

async fn swept(_: std::sync::Arc<()>, _: Fired) -> Result<(), std::io::Error> {
    Ok(())
}

/// An application of one route, a body limit of 8 bytes and a job every
/// five minutes, as a Worker keeps it.
fn kept() -> Box<dyn Application> {
    let every = Schedule::new(Cron::parse("*/5 * * * *").unwrap(), TimeZone::UTC);
    let app = App::new(())
        .limits(Limits::new().body(8))
        .get("/hello", hello)
        .unwrap()
        .schedule("sweep", every, swept)
        .unwrap();
    Box::new(app)
}

#[test]
fn it_reads_the_limit_and_answers_as_the_application_does() {
    let app = kept();
    let mut taken = app.taken(&http::HeaderMap::new());
    assert_eq!(taken.wanted(), Some(9));
    taken.took(b"0123456789");
    assert_eq!(taken.wanted(), None);
    assert_eq!(taken.into_body(), b"012345678");
    let request = Request::get("/hello").body(Vec::new()).unwrap();
    let response = answered(app.answer(request)).unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.body(), b"hello");
}

#[test]
fn a_body_the_host_could_not_read_is_refused_by_the_application() {
    let app = kept();
    let head = || Request::post("/hello").body(()).unwrap();
    let broken = answered(app.answer_unread(head(), Unread::Broken)).unwrap();
    assert_eq!(broken.status(), 400);
    assert_eq!(broken.headers()["content-type"], "application/problem+json");
    let late = answered(app.answer_unread(head(), Unread::Late)).unwrap();
    assert_eq!(late.status(), 408);
}

#[test]
fn a_request_handed_past_the_router_is_held_to_the_application_s_guards() {
    let app: Box<dyn Application> = Box::new(App::new(()).listening(Listening::here(80)));
    let head = |origin: &str| {
        let request = Request::get("/rooms/lobby/socket")
            .header("host", "localhost")
            .header("origin", origin)
            .body(())
            .unwrap();
        request.into_parts().0
    };
    let mut admitted = head("http://localhost");
    let carried = answered(app.admit(&mut admitted)).unwrap().unwrap();
    assert!(carried.contains_key("x-request-id"));
    let refused = app.refuse(&admitted, Refusal::NotFound);
    assert_eq!(refused.status(), 404);
    assert_eq!(refused.headers()["x-request-id"], carried["x-request-id"]);
    let refused = answered(app.admit(&mut head("https://evil.example")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.status(), 403);
}

#[test]
fn a_line_of_the_host_s_own_passes_through_the_application_s_redactor() {
    let line = kept().host_line(Level::Warning, "the job sync failed: password=hunter2");
    assert_eq!(line.level(), Level::Warning);
    assert!(line.text().starts_with("the job sync failed: password="));
    assert!(!line.text().contains("hunter2"));
}

#[test]
fn its_jobs_are_due_and_fired_by_their_names() {
    let app = kept();
    let at = |minutes: u64| {
        let seconds = minutes.saturating_mul(60).saturating_add(1_800_000_000);
        UNIX_EPOCH
            .checked_add(Duration::from_secs(seconds))
            .unwrap()
    };
    let due = [("sweep".to_owned(), at(5)), ("sweep".to_owned(), at(10))];
    assert_eq!(app.due(at(0), at(10)), due);
    assert!(answered(app.fire("sweep", at(5))).unwrap().is_ok());
    let unknown = answered(app.fire("report", at(5))).unwrap().unwrap_err();
    assert_eq!(unknown.kind(), "unknown");
}

#[test]
fn it_has_the_consumers_of_its_queues_where_it_consumes_any() {
    assert!(kept().queues().is_none());
    let mail = QueueName::new("mail").unwrap();
    let handler = |_: Received<Note>| async { Ok::<(), Failure>(()) };
    let consumer = Consumer::new(Queue::new(mail.clone(), notes()), handler, Undrawn);
    let app = App::new(()).queue(consumer).unwrap();
    let app: Box<dyn Application> = Box::new(app);
    let names: Vec<&QueueName> = app.queues().unwrap().names().collect();
    assert_eq!(names, [&mail]);
}

#[test]
fn it_has_its_workflows_where_it_keeps_any() {
    assert!(kept().workflows().is_none());
    let flow: Flow<String> = Flow::new(WorkflowName::new("orders").unwrap());
    let body = |_: Steps, _: String| async { Ok::<(), Stop>(()) };
    let workflows = Workflows::new().with(Workflow::new(flow, body)).unwrap();
    let app: Box<dyn Application> = Box::new(App::new(()).keep_workflows(workflows));
    let names: Vec<&str> = app
        .workflows()
        .unwrap()
        .names()
        .map(WorkflowName::as_str)
        .collect();
    assert_eq!(names, ["orders"]);
}

/// What the notes say of themselves as events.
fn notes() -> Envelope {
    Envelope::new("/notes", "example.note.sent").unwrap()
}

/// A part of an application no Worker runs.
struct Other;

impl Feature for Other {
    fn work(&self) -> Option<&'static str> {
        Some("its tapes")
    }
}

#[test]
fn a_worker_runs_the_jobs_the_consumers_and_the_workflows_of_an_application() {
    let mail = Queue::new(QueueName::new("mail").unwrap(), notes());
    let handler = |_: Received<Note>| async { Ok::<(), Failure>(()) };
    let every = Schedule::new(Cron::parse("*/5 * * * *").unwrap(), TimeZone::UTC);
    let app = App::new(())
        .queue(Consumer::new(mail, handler, Undrawn))
        .unwrap()
        .keep_workflows(Workflows::new())
        .schedule("sweep", every, swept)
        .unwrap();
    let app = answered(app.start(runs())).unwrap().unwrap();
    let refused = answered(app.keep(Other).start(runs())).unwrap();
    assert_eq!(
        refused.unwrap_err().to_string(),
        "the application keeps what its host does not run: its tapes"
    );
}

/// A message of no fields.
struct Note;

impl Message for Note {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Object(Vec::new()))
    }

    fn read(_: Node<'_>) -> Result<Self, Unfit> {
        Ok(Self)
    }
}

/// What counts the times its work was done where the isolate may stop.
struct Counted(Arc<AtomicUsize>);

impl After for Counted {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let counted = Arc::clone(&self.0);
        (then == Then::Stops).then(|| -> Boxed<'static, ()> {
            Box::pin(async move {
                counted.fetch_add(1, Ordering::SeqCst);
            })
        })
    }
}

#[test]
fn the_work_after_an_answer_is_the_application_s() {
    assert!(kept().afterwards(Then::Stops).is_none());
    let counted = Arc::<AtomicUsize>::default();
    let app = App::new(()).after(Counted(Arc::clone(&counted)));
    let app = answered(app.start(runs())).unwrap().unwrap();
    let app: Box<dyn Application> = Box::new(app);
    assert!(app.afterwards(Then::Runs).is_none());
    answered(app.afterwards(Then::Stops).unwrap()).unwrap();
    assert_eq!(counted.load(Ordering::SeqCst), 1);
}

#[test]
fn a_held_connection_s_route_answers_once_the_connections_let_it_in() {
    let app: Box<dyn Application> =
        Box::new(App::new(()).get("/rooms/private/stream", hello).unwrap());
    let refused = |_: &Parts| Err(Refusal::Unwritten);
    let request = || {
        Request::get("/rooms/private/stream")
            .body(Vec::new())
            .unwrap()
    };
    let shut = answered(app.answer_admitting(request(), &refused)).unwrap();
    assert_eq!(shut.status(), 500, "refused in the handler's place");
    let open = answered(app.answer_admitting(request(), &|_: &Parts| Ok(()))).unwrap();
    assert_eq!(
        (open.status().as_u16(), open.body().as_slice()),
        (200, &b"hello"[..])
    );
}

#[test]
fn what_a_worker_answers_is_left_for_the_edge_to_pack() {
    let long = || async { "a line\n".repeat(400) };
    let app = App::new(()).get("/", long).unwrap();
    let app = answered(app.start(runs())).unwrap().unwrap();
    let request = Request::get("/").header("accept-encoding", "gzip");
    let response = answered(app.answer(request.body(Vec::<u8>::new()).unwrap())).unwrap();
    assert!(!response.headers().contains_key("content-encoding"));
    assert_eq!(response.body().len(), 2800);
}

/// A body handed over a piece at a time.
struct Handed(Vec<&'static str>);

impl BodySource for Handed {
    fn poll_piece(
        &mut self,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<Vec<u8>, Unread>>> {
        std::task::Poll::Ready(self.0.pop().map(|piece| Ok(piece.into())))
    }
}

#[test]
fn a_body_its_handler_asks_for_is_handed_over_as_it_asks() {
    async fn measured(mut body: lunarlight_moth::BodyStream) -> String {
        while let Ok(Some(_)) = body.piece().await {}
        format!("{} bytes", body.read())
    }
    let app = App::new(()).post("/measured", measured).unwrap();
    let app = answered(app.start(runs())).unwrap().unwrap();
    let app: Box<dyn Application> = Box::new(app);
    let head = |path: &str| Request::post(path).body(()).unwrap().into_parts().0;
    assert!(app.reads_pieces(&head("/measured")));
    assert!(!app.reads_pieces(&head("/other")));
    let body: Box<dyn BodySource> = Box::new(Handed(vec!["cd", "ab", "e"]));
    let request = Request::from_parts(head("/measured"), body);
    let timer = Box::new(lunarlight_testkit::FakeTimer::default());
    let response = answered(app.answer_pieces(request, timer, None)).unwrap();
    assert_eq!(response.body(), b"5 bytes");
}
