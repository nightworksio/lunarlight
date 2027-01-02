//! An application that keeps its workflows, and one whose scheduled job
//! runs them over a store.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use lunarlight_log::{Level, Line};
use lunarlight_testkit::schedule::utc;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};
use lunarlight_workflow::{
    Attempt, Flow, InstanceId, Instances, LIFETIME, STANDARD_TRIES, Status, Steps, StopError,
    WorkError, Workflow, WorkflowName,
};

use super::*;

fn orders() -> Workflows {
    let body = |steps: Steps, input: String| async move {
        let echo = move |_: Attempt| {
            let input = input.clone();
            async move { Ok::<String, WorkError>(input) }
        };
        steps.run("echo", STANDARD_TRIES.once(), echo).await?;
        Ok::<(), StopError>(())
    };
    let flow = Flow::new(WorkflowName::new("orders").unwrap());
    Workflows::new().with(Workflow::new(flow, body)).unwrap()
}

#[test]
fn an_application_keeps_its_workflows_for_its_host() {
    let app = App::new(()).keep_workflows(orders());
    let names: Vec<&str> = app
        .workflows()
        .unwrap()
        .names()
        .map(WorkflowName::as_str)
        .collect();
    assert_eq!(names, ["orders"]);
    assert_eq!(app.jobs().count(), 0);
    let part = app.feature::<KeptWorkflows>().unwrap();
    assert_eq!(part.work(), Some("its workflows"));
    assert!(App::new(()).workflows().is_none());
}

#[test]
fn the_job_runs_each_instance_that_is_due_over_the_engine() {
    let kv = Arc::new(FakeKv::default());
    let engine = Engine::new(
        Arc::clone(&kv),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        "a",
        LIFETIME,
    )
    .unwrap();
    let id = InstanceId::new("o-1").unwrap();
    let name = WorkflowName::new("orders").unwrap();
    answered(engine.create(&name, &id, b"milk".to_vec()))
        .unwrap()
        .unwrap();
    let app = App::new(())
        .run_workflows(orders(), engine.clone(), utc("* * * * *").unwrap())
        .unwrap();
    let part = app.feature::<KeptWorkflows>().unwrap();
    assert_eq!(part.work(), None, "a job of the application's runs them");
    assert_eq!(app.workflows().unwrap().names().count(), 1);
    let due = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_mins(1))
        .unwrap();
    answered(app.fire(JOB, due)).unwrap().unwrap();
    assert_eq!(
        answered(engine.status(&name, &id)).unwrap(),
        Ok(Some(Status::Done))
    );
}

#[test]
fn an_instance_this_version_cannot_read_is_a_warning_of_the_job_s() {
    let engine = Engine::new(
        FakeKv::default(),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        "a",
        LIFETIME,
    )
    .unwrap();
    let id = InstanceId::new("o-1").unwrap();
    let name = WorkflowName::new("orders").unwrap();
    answered(engine.create(&name, &id, b"\xff".to_vec()))
        .unwrap()
        .unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&lines);
    let app = App::new(())
        .log(move |line: &Line| {
            kept.lock()
                .unwrap()
                .push((line.level(), line.text().to_owned()));
        })
        .run_workflows(orders(), engine, utc("* * * * *").unwrap())
        .unwrap();
    answered(app.fire(JOB, SystemTime::UNIX_EPOCH))
        .unwrap()
        .unwrap();
    let said =
        "the instance `o-1` of `orders` waits for a version that reads its input, after pass 1";
    let lines = lines.lock().unwrap();
    assert_eq!(*lines.first().unwrap(), (Level::Warning, said.to_owned()));
}

#[test]
fn a_firing_whose_store_does_not_answer_fails_and_a_second_job_is_refused() {
    let kv = Arc::new(FakeKv::default());
    let engine = Engine::new(
        Arc::clone(&kv),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        "a",
        LIFETIME,
    )
    .unwrap();
    let app = App::new(())
        .run_workflows(orders(), engine.clone(), utc("* * * * *").unwrap())
        .unwrap();
    kv.fail_next(lunarlight_store::StoreError::unavailable("down"));
    let failed = answered(app.fire(JOB, SystemTime::UNIX_EPOCH)).unwrap();
    assert_eq!(failed.unwrap_err().kind(), "failed");
    let again = app.run_workflows(orders(), engine, utc("* * * * *").unwrap());
    assert!(matches!(again, Err(JobError::Repeated { .. })));
}
