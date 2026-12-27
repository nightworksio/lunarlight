//! What a sign-in keeps, swept from a job of the application.

use std::time::SystemTime;

use lunarlight_store::StoreError;
use lunarlight_testkit::schedule::utc;

use super::*;

/// The application, sweeping what `ports` hold one record at a time.
fn sweeping(ports: &Ports) -> App<()> {
    let every = (utc("7 * * * *").unwrap(), PageSize::new(1).unwrap());
    let (kv, clock) = (Arc::clone(&ports.kv), ports.clock.clone());
    App::new(())
        .sweep_sign_ins(Sessions::new(), kv, clock, every)
        .unwrap()
}

#[test]
fn what_a_sign_in_keeps_is_swept_from_a_job_page_after_page() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    for subject in ["account-7", "account-8", "account-9"] {
        ports.started(&sessions, subject);
    }
    let kept = || run(ports.kv.list(&["auth".to_owned()])).unwrap().len();
    let app = sweeping(&ports);
    let fire = || run(app.fire(SWEEP_JOB, SystemTime::UNIX_EPOCH));
    assert!(fire().is_ok());
    assert_eq!(kept(), 3);
    ports.later(24 * 3600);
    assert!(fire().is_ok());
    assert_eq!(kept(), 0);
}

#[test]
fn a_sweep_the_store_cut_short_is_a_job_that_failed() {
    let ports = Ports::seeded(1);
    let app = sweeping(&ports);
    ports.kv.fail_next(StoreError::unavailable("down"));
    let failed = run(app.fire(SWEEP_JOB, SystemTime::UNIX_EPOCH));
    assert_eq!(failed.unwrap_err().kind(), "failed");
}

#[test]
fn an_application_sweeps_its_sign_ins_by_one_job() {
    let ports = Ports::seeded(1);
    let every = (utc("7 * * * *").unwrap(), PageSize::new(1).unwrap());
    let (kv, clock) = (Arc::clone(&ports.kv), ports.clock.clone());
    let again = sweeping(&ports).sweep_sign_ins(Sessions::new(), kv, clock, every);
    assert!(matches!(again, Err(JobError::Repeated { name }) if name == SWEEP_JOB));
}
