//! A report run over checks: what each found in the order they ran, a list
//! of trait objects, a check that has not answered, what is added after,
//! the counts, the exit code and an application's own object. The checks are
//! testkit's fake, which implements this crate's `Check` as it is built for
//! every caller; a unit test's would be another type.

use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_doctor::{Check, DynCheck, ExitCodes, Finding, Report, Status};
use lunarlight_port::poll_once;
use lunarlight_said::Said;
use lunarlight_testkit::{FakeCheck, StillWaiting, answered, sendable};

fn ran<C: Check>(checks: &[C]) -> Result<Report, StillWaiting> {
    answered(Report::run("doctor", checks))
}

fn held() -> FakeCheck {
    FakeCheck::new("config", "The config", Finding::ok("It reads."))
}

fn warned() -> FakeCheck {
    FakeCheck::new(
        "cache.attempts",
        "The cache's attempts",
        Finding::warn("what warned", "means warned", "todo warned"),
    )
}

fn failed() -> FakeCheck {
    FakeCheck::new(
        "cache.kind",
        "The cache",
        Finding::fail("what failed", "means failed", "todo failed"),
    )
}

fn skipped() -> FakeCheck {
    FakeCheck::new("cache.key", "The cache's key", Finding::skip("Not set."))
}

/// A timer whose wait ends at once, and one whose wait never ends.
struct Now;
struct Ever;

impl Timer for Now {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

impl Timer for Ever {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        std::future::pending()
    }
}

#[test]
fn a_report_holds_what_each_check_found_in_the_order_they_ran() {
    let checks = [held(), failed(), skipped()];
    let report = ran(&checks).unwrap();
    assert_eq!(report.name(), "doctor");
    let listed: Vec<(&str, &str, &Finding)> = report
        .checks()
        .iter()
        .map(|checked| (checked.id(), checked.title(), checked.finding()))
        .collect();
    assert_eq!(
        listed,
        [
            ("config", "The config", &Finding::ok("It reads.")),
            (
                "cache.kind",
                "The cache",
                &Finding::fail("what failed", "means failed", "todo failed")
            ),
            ("cache.key", "The cache's key", &Finding::skip("Not set.")),
        ]
    );
    assert_eq!(
        checks.iter().map(FakeCheck::asked).collect::<Vec<_>>(),
        [1, 1, 1]
    );
}

#[test]
fn a_report_runs_a_list_of_different_checks_as_trait_objects() {
    let (config, cache) = (held(), failed());
    let borrowed: [&dyn DynCheck; 2] = [&config, &cache];
    assert_eq!(ran(&borrowed).unwrap().checks().len(), 2);
    let boxed: Vec<Box<dyn DynCheck + Send>> = vec![Box::new(held()), Box::new(failed())];
    assert_eq!(ran(&boxed).unwrap(), ran(&borrowed).unwrap());
    let shared: Vec<Arc<dyn DynCheck + Send>> = vec![Arc::new(held()), Arc::new(failed())];
    assert_eq!(ran(&shared).unwrap(), ran(&borrowed).unwrap());
    assert_eq!((config.asked(), cache.asked()), (3, 3));
}

#[test]
fn a_report_waits_for_a_check_and_runs_none_after_it_meanwhile() {
    let (never, last) = (FakeCheck::never(), held());
    let checks: [&dyn DynCheck; 2] = [&never, &last];
    assert_eq!(poll_once(Report::run("doctor", &checks)), Poll::Pending);
    assert_eq!(last.asked(), 0);
}

#[test]
fn a_report_is_run_in_a_future_another_thread_may_take() {
    let checks: Vec<Box<dyn DynCheck + Send>> = vec![Box::new(held())];
    let report = poll_once(sendable(Report::run(String::from("doctor"), &checks)));
    assert_eq!(
        report.map(|report| report.status()),
        Poll::Ready(Status::Ok)
    );
}

#[test]
fn what_was_found_some_other_way_is_added_after_what_is_there() {
    let mut report = ran(&[held()]).unwrap();
    report.push("disk.free", "A route's pin", Finding::skip("first"));
    report.push("disk.free", "A route's pin", Finding::skip("second"));
    let listed: Vec<(&str, &str)> = report
        .checks()
        .iter()
        .map(|checked| (checked.id(), checked.finding().what()))
        .collect();
    assert_eq!(
        listed,
        [
            ("config", "It reads."),
            ("disk.free", "first"),
            ("disk.free", "second"),
        ]
    );
}

#[test]
fn a_report_counts_its_checks_by_how_they_came_out() {
    let report = ran(&[
        held(),
        warned(),
        failed(),
        skipped(),
        warned(),
        held(),
        held(),
    ])
    .unwrap();
    let counted: Vec<(Status, usize)> = Status::ALL
        .iter()
        .map(|status| (*status, report.count(*status)))
        .collect();
    assert_eq!(
        counted,
        [
            (Status::Fail, 1),
            (Status::Warn, 2),
            (Status::Ok, 3),
            (Status::Skip, 1),
        ]
    );
    assert_eq!(Report::new("doctor").count(Status::Ok), 0);
}

#[test]
fn the_exit_code_is_the_callers_for_a_warning_and_a_failure() {
    let codes = |report: &Report| {
        (
            report.exit_code(ExitCodes::FAILURES),
            report.exit_code(ExitCodes::GRADED),
            report.exit_code(ExitCodes { warn: 7, fail: 9 }),
        )
    };
    assert_eq!(codes(&Report::new("doctor")), (0, 0, 0));
    assert_eq!(codes(&ran(&[skipped()]).unwrap()), (0, 0, 0));
    assert_eq!(codes(&ran(&[held(), skipped()]).unwrap()), (0, 0, 0));
    assert_eq!(codes(&ran(&[held(), warned()]).unwrap()), (0, 1, 7));
    assert_eq!(codes(&ran(&[warned(), failed()]).unwrap()), (1, 2, 9));
}

#[test]
fn an_application_s_object_is_kept_as_it_was_written_without_its_space() {
    let mut report = ran(&[held()]).unwrap();
    assert_eq!(report.extension(), None);
    report
        .set_extension(
            "{\n  \"zone\": \"eu west\",\r\n\t\"peers\": [ 2 , 1.50, 1e3 ],\n  \"said\": \"a \\\" b\\\\\" , \"none\" : {} }",
        )
        .unwrap();
    assert_eq!(
        report.extension(),
        Some(r#"{"zone":"eu west","peers":[2,1.50,1e3],"said":"a \" b\\","none":{}}"#)
    );
    report.set_extension("{}").unwrap();
    assert_eq!(report.extension(), Some("{}"));
    report
        .set_extension("\u{feff} {\"a\": \"\u{feff}\"}")
        .unwrap();
    assert_eq!(report.extension(), Some("{\"a\":\"\u{feff}\"}"));
    let line = report.json().to_string();
    assert!(
        line.ends_with(",\"extension\":{\"a\":\"\u{feff}\"}}"),
        "{line}"
    );
    #[cfg(feature = "ci")]
    assert!(
        report
            .sarif()
            .to_string()
            .contains("{\"extension\":{\"a\":\"\u{feff}\"}}")
    );
    assert_eq!(report.checks().len(), 1);
}

#[test]
fn a_check_that_gives_no_answer_in_time_fails_and_the_next_runs() {
    let (never, last) = (FakeCheck::never(), held());
    let checks: [&dyn DynCheck; 2] = [&never, &last];
    let within = Duration::from_millis(2_500);
    let report = answered(Report::run_within("doctor", &checks, &Now, within)).unwrap();
    let late = report.checks()[0].finding();
    assert_eq!(late.status(), Status::Fail);
    assert_eq!(late.what(), "The check gave no answer within 2500 ms.");
    assert_eq!(
        late.means(),
        Some(
            "What it looks at may wait on a service that does not answer, so what it would have found is not known."
        )
    );
    assert_eq!(
        late.todo(),
        Some("Find out what it waits on, or give it more time.")
    );
    let ids = [late.what_said(), late.means_said(), late.todo_said()];
    assert_eq!(
        ids.map(|said| said.map(Said::id)),
        [
            Some("doctor.late.what"),
            Some("doctor.late.means"),
            Some("doctor.late.todo"),
        ]
    );
    assert_eq!(report.checks()[0].id(), never.id());
    assert_eq!(report.checks()[1].finding(), &Finding::ok("It reads."));
    assert_eq!(last.asked(), 1);
}

#[test]
fn a_check_that_answers_in_time_is_reported_as_it_answered() {
    let checks = [held(), failed()];
    let report = answered(Report::run_within("doctor", &checks, &Now, Duration::ZERO)).unwrap();
    assert_eq!(report, ran(&checks).unwrap());
    let report = answered(Report::run_within(
        "doctor",
        &checks,
        &Ever,
        Duration::from_secs(1),
    ))
    .unwrap();
    assert_eq!(report, ran(&checks).unwrap());
}

#[test]
fn a_report_with_a_bound_waits_while_neither_answers() {
    let (never, last) = (FakeCheck::never(), held());
    let checks: [&dyn DynCheck; 2] = [&never, &last];
    let run = Report::run_within("doctor", &checks, &Ever, Duration::from_secs(1));
    assert_eq!(poll_once(sendable(run)), Poll::Pending);
    assert_eq!(last.asked(), 0);
}
