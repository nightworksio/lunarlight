use std::time::{Duration, UNIX_EPOCH};

use jiff::tz::TimeZone;
use lunarlight_json::{New, Node};
use lunarlight_moth::{Fired, Limits};
use lunarlight_moth_queue::{Consumer, Failure, Message, Queue, QueueName, Received, Unfit};
use lunarlight_moth_workflow::{Flow, Steps, Stop, Workflow, WorkflowName};
use lunarlight_rand::Undrawn;
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_testkit::answered;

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
    let consumer = Consumer::new(Queue::new(mail.clone()), handler, Undrawn);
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
