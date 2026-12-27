//! The workflows of an application: each by its name, a run handed its
//! input read back as its type, and an instance started through a typed
//! flow.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_rand::Undrawn;
use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom, answered};

use super::*;
use crate::Failure;
use crate::engine::{Engine, LIFETIME};
use crate::journal::{Journal, Work};
use crate::stop::StopKind;
use crate::tries::Tries;

/// A journal that does each step's work and records nothing.
struct Forgetful;

impl Journal for Forgetful {
    fn start(&self) -> &'static str {
        "s1"
    }

    async fn record(&self, _: &str, work: Work) -> Result<Vec<u8>, Stop> {
        Ok(work.done().await)
    }

    fn sleep(&self, _: &str, _: Duration) -> impl Future<Output = Result<(), Stop>> + Send {
        std::future::ready(Ok(()))
    }
}

fn orders() -> Flow<String> {
    Flow::new(WorkflowName::new("orders").unwrap())
}

fn id() -> InstanceId {
    InstanceId::new("o-1").unwrap()
}

/// A workflow that keeps the input it was handed in `seen`.
fn seeing(seen: &Arc<Mutex<Vec<String>>>) -> Workflow<String, impl Body<String> + use<>> {
    let seen = Arc::clone(seen);
    let body = move |steps: Steps, input: String| {
        let seen = Arc::clone(&seen);
        async move {
            let kept: String = steps
                .run("see", Tries::ONCE, move |_| {
                    let input = input.clone();
                    async move { Ok::<String, Failure>(input) }
                })
                .await?;
            seen.lock().unwrap().push(kept);
            Ok(())
        }
    };
    Workflow::new(orders(), body)
}

#[test]
fn a_run_is_handed_its_input_read_back_as_its_type() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let workflows = Workflows::new().with(seeing(&seen)).unwrap();
    let running = workflows.run(orders().name(), &id(), b"milk", Forgetful, Undrawn);
    answered(running).unwrap().unwrap();
    assert_eq!(*seen.lock().unwrap(), ["milk"]);
    assert_eq!(
        workflows
            .names()
            .map(WorkflowName::as_str)
            .collect::<Vec<_>>(),
        ["orders"]
    );
}

#[test]
fn an_input_that_is_none_of_the_workflows_stops_the_run_as_unreadable() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let workflows = Workflows::new().with(seeing(&seen)).unwrap();
    let running = workflows.run(orders().name(), &id(), b"\xff", Forgetful, Undrawn);
    let stopped = answered(running).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreadable);
    assert!(
        stopped
            .said()
            .starts_with("the instance's input cannot be read: ")
    );
    assert!(stopped.said().ends_with(", on pass 10 of 10"), "{stopped}");
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_run_of_a_workflow_the_application_has_not_stops_as_unknown() {
    let workflows = Workflows::new();
    let other = WorkflowName::new("refunds").unwrap();
    let stopped = answered(workflows.run(&other, &id(), b"", Forgetful, Undrawn))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unknown);
    assert_eq!(
        stopped.said(),
        "the application has no workflow `refunds`, on pass 10 of 10"
    );
}

#[test]
fn what_cannot_be_read_fails_at_once_where_the_workflows_come_back_to_nothing() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    // What was chosen is kept as a workflow is added.
    let workflows = Workflows::new().unread(Tries::ONCE);
    let workflows = workflows.with(seeing(&seen)).unwrap();
    let running = workflows.run(orders().name(), &id(), b"\xff", Forgetful, Undrawn);
    let stopped = answered(running).unwrap().unwrap_err();
    assert!(stopped.said().ends_with(", on pass 1 of 1"), "{stopped}");
}

#[test]
fn a_second_workflow_of_one_name_is_refused() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let workflows = Workflows::new().with(seeing(&seen)).unwrap();
    let doubled = workflows.clone().with(seeing(&seen)).unwrap_err();
    assert_eq!(
        (doubled.kind(), doubled.name().as_str()),
        ("doubled", "orders")
    );
    assert_eq!(
        doubled.to_string(),
        "the application has a workflow `orders` already"
    );
    assert_eq!(format!("{workflows:?}"), r#"{WorkflowName("orders")}"#);
    let declared = seeing(&seen);
    assert_eq!(declared.flow().name().as_str(), "orders");
    assert_eq!(
        format!("{declared:?}"),
        r#"Workflow { flow: Flow(WorkflowName("orders")), .. }"#
    );
}

#[test]
fn an_instance_is_started_through_its_flow_once_under_its_id() {
    let engine = Engine::new(
        FakeKv::default(),
        FakeClock::default(),
        FakeRandom::seeded(1),
        "a",
        LIFETIME,
    )
    .unwrap();
    let flow = orders();
    let started = answered(flow.start(&engine, &id(), &String::from("milk"))).unwrap();
    assert_eq!(started, Ok(Started::Created));
    let again = answered(flow.clone().start(&engine, &id(), &String::from("eggs"))).unwrap();
    assert_eq!(again, Ok(Started::Already));
    let status = answered(flow.status(&engine, &id())).unwrap();
    assert_eq!(status, Ok(Some(Status::Running)));
    assert_eq!(format!("{flow:?}"), r#"Flow(WorkflowName("orders"))"#);
}

/// An input that cannot be written.
struct Unwritable;

impl Record for Unwritable {
    fn to_bytes(&self) -> Result<Vec<u8>, lunarlight_store::Unfit> {
        Err(lunarlight_store::Unfit::new("it holds a cycle"))
    }

    fn from_bytes(_: &[u8]) -> Result<Self, lunarlight_store::Unfit> {
        Ok(Self)
    }
}

#[test]
fn an_input_that_cannot_be_written_starts_nothing() {
    let engine = Engine::new(
        FakeKv::default(),
        FakeClock::default(),
        FakeRandom::seeded(1),
        "a",
        LIFETIME,
    )
    .unwrap();
    let flow: Flow<Unwritable> = Flow::new(WorkflowName::new("orders").unwrap());
    let refused = answered(flow.start(&engine, &id(), &Unwritable))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.kind(), "unfit");
    assert_eq!(answered(flow.status(&engine, &id())).unwrap(), Ok(None));
}

#[test]
fn a_body_is_any_closure_and_its_run_shows_nothing() {
    let runs = Arc::new(AtomicU32::new(0));
    let body = {
        let runs = Arc::clone(&runs);
        move |_: Steps, _: String| {
            runs.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Ok(()))
        }
    };
    let steps = Steps::new(orders().name(), &id(), Forgetful, Undrawn, Tries::UNREAD);
    let running = Body::run(&body, steps, String::new());
    assert_eq!(format!("{running:?}"), "Running { .. }");
    assert_eq!(answered(running).unwrap(), Ok(()));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
