use http::Request;
use jiff::tz::TimeZone;
use lunarlight_http::Listening;
use lunarlight_json::{New, Node};
use lunarlight_moth::{Feature, Fired, Limits};
use lunarlight_queue::{Consumer, Envelope, Message, Queue, QueueName, Received, Unfit, WorkError};
use lunarlight_rand::Undrawn;
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_testkit::answered;
use lunarlight_workflow::{Flow, Steps, StopError, Workflow, WorkflowName};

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
fn it_has_the_consumers_of_its_queues_where_it_consumes_any() {
    assert!(kept().queues().is_none());
    let mail = QueueName::new("mail").unwrap();
    let handler = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let consumer = Consumer::new(Queue::new(mail.clone(), notes()), handler, Undrawn);
    let app = App::new(()).queue(consumer).unwrap();
    let app: Box<dyn Application> = Box::new(app);
    let names: Vec<&QueueName> = app.queues().unwrap().names().collect();
    assert_eq!(names, [&mail]);
}

#[test]
fn it_has_its_workflows_and_none_where_it_keeps_none() {
    assert_eq!(kept().workflows().names().count(), 0);
    let flow: Flow<String> = Flow::new(WorkflowName::new("orders").unwrap());
    let body = |_: Steps, _: String| async { Ok::<(), StopError>(()) };
    let workflows = Workflows::new().with(Workflow::new(flow, body)).unwrap();
    let app: Box<dyn Application> = Box::new(App::new(()).keep_workflows(workflows));
    let workflows = app.workflows();
    let names: Vec<&str> = workflows.names().map(WorkflowName::as_str).collect();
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
    let handler = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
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
