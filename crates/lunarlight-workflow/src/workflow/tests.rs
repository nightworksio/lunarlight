//! The workflows of an application: each by its name, a run handed its
//! input read back as its type, and an instance started through a typed
//! flow.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use lunarlight_rand::Undrawn;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};

use super::*;
use crate::STANDARD_TRIES;
use crate::WorkError;
use crate::engine::{Engine, LIFETIME};
use crate::journal::{Journal, Work};
use crate::stop::StopKind;

/// A journal that does each step's work and records nothing but the sleeps
/// asked of it, none of which is over.
#[derive(Clone, Default)]
struct Forgetful {
    slept: Arc<Mutex<Vec<(String, Duration)>>>,
}

impl Journal for Forgetful {
    fn start(&self) -> &'static str {
        "s1"
    }

    async fn record(&self, _: &str, work: Work) -> Result<Vec<u8>, StopError> {
        Ok(work.done().await)
    }

    fn sleep(
        &self,
        step: &str,
        wait: Duration,
    ) -> impl Future<Output = Result<(), StopError>> + Send {
        self.slept.lock().unwrap().push((step.to_owned(), wait));
        std::future::ready(Err(StopError::asleep(SystemTime::UNIX_EPOCH)))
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
                .run("see", STANDARD_TRIES.once(), move |_| {
                    let input = input.clone();
                    async move { Ok::<String, WorkError>(input) }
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
    let running = workflows.run(
        orders().name(),
        &id(),
        b"milk",
        Forgetful::default(),
        Undrawn,
    );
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

/// What the first wait of a run of the instance `o-1` of `workflow` is, which
/// `workflows` cannot run, by its step.
fn waited(workflows: &Workflows, workflow: &WorkflowName) -> (String, Duration) {
    let journal = Forgetful::default();
    let running = workflows.run(workflow, &id(), b"\xff", journal.clone(), Undrawn);
    let stopped = answered(running).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Asleep);
    let slept = std::mem::take(&mut *journal.slept.lock().unwrap());
    let [slept] = <[_; 1]>::try_from(slept).unwrap();
    slept
}

#[test]
fn an_input_that_is_none_of_the_workflows_and_a_workflow_there_is_not_are_waited_for() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let workflows = Workflows::new().with(seeing(&seen)).unwrap();
    let minute = Duration::from_mins(1);
    let input = ("input/unread/1/wait".to_owned(), minute);
    assert_eq!(waited(&workflows, orders().name()), input);
    let other = WorkflowName::new("refunds").unwrap();
    let workflow = ("workflow/unread/1/wait".to_owned(), minute);
    assert_eq!(waited(&workflows, &other), workflow);
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn the_waits_chosen_are_kept_as_a_workflow_is_added() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let second = Duration::from_secs(1);
    let workflows = Workflows::new().unread(Backoff::new(second, second));
    let workflows = workflows.with(seeing(&seen)).unwrap();
    assert_eq!(waited(&workflows, orders().name()).1, second);
}

#[test]
fn a_wait_for_a_version_is_as_long_as_those_before_it_up_to_six_hours() {
    // A draw moves none of them.
    let waits = [0, 1, 8, 9, 1_000].map(|before| Workflows::UNREAD.wait(before, Some(0)));
    assert_eq!(waits, [1, 2, 256, 360, 360].map(Duration::from_mins));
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
    assert_eq!(
        lunarlight_said::Says::said(&doubled).json(),
        r#"{"id":"workflow.doubled","arguments":{"name":"orders"}}"#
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
        StoppedClock::default(),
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
        StoppedClock::default(),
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
    let steps = Steps::new(
        orders().name(),
        &id(),
        Forgetful::default(),
        Undrawn,
        Workflows::UNREAD,
    );
    let running = Body::run(&body, steps, String::new());
    assert_eq!(format!("{running:?}"), "Running { .. }");
    assert_eq!(answered(running).unwrap(), Ok(()));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
