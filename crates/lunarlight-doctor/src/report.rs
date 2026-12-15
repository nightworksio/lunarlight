//! What a doctor found, check by check.

use std::future::Future;

use serde::Serialize;

use crate::check::Check;
use crate::finding::Finding;
use crate::render::{Json, Text};
#[cfg(feature = "ci")]
use crate::render::{CodeQuality, Github, Markdown, Sarif};
use crate::status::Status;

/// One line of a report: a check, named, and what it found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(transform = crate::schema::every_key))]
pub struct Checked {
    /// What names the check, the same in every run. A check that looks at
    /// several things of one kind answers once for each, so an id may be in
    /// a report more than once.
    id: String,
    /// What was checked, in a few words a person reads.
    title: String,
    /// What it found.
    #[serde(flatten)]
    finding: Finding,
}

impl Checked {
    /// What names the check.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What was checked.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What it found.
    #[must_use]
    pub const fn finding(&self) -> &Finding {
        &self.finding
    }
}

/// The exit code a doctor ends its process with, for each status a report
/// can have.
///
/// Doctors do not agree on this, so it is the caller's to say: one leaves
/// with 0 on a warning, and another leaves with 1 on a warning and 2 on a
/// failure. A report that holds, and one whose every check was skipped, is
/// 0 for all of them.
///
/// A doctor may also leave with a code of its own where it could not look
/// at all, such as a config that cannot be read. That is not a report's
/// status: no check ran. An application keeps such a code for itself and
/// chooses these two around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitCodes {
    /// The code of a report with a warning and no failure.
    pub warn: u8,
    /// The code of a report with a failure.
    pub fail: u8,
}

impl ExitCodes {
    /// 1 on a failure and 0 otherwise: a warning is read, and does not
    /// stop a pipeline.
    pub const FAILURES: Self = Self { warn: 0, fail: 1 };

    /// 1 on a warning and 2 on a failure: a pipeline tells the two apart,
    /// and stops on either.
    pub const GRADED: Self = Self { warn: 1, fail: 2 };
}

/// What a doctor found: every check it ran, in the order it ran them, under
/// the doctor's name.
///
/// A report is made by running checks ([`run`](Self::run)), by adding what
/// was found some other way ([`push`](Self::push)), or by both. It renders
/// as lines for a person ([`text`](Self::text)), as JSON for a program
/// ([`json`](Self::json)), and, with the `ci` feature, for a CI: as
/// annotations on a GitHub Actions run ([`github`](Self::github)), as the
/// Markdown of a step's summary ([`markdown`](Self::markdown)), as SARIF
/// for code scanning ([`sarif`](Self::sarif)) and as GitLab's Code Quality
/// report ([`code_quality`](Self::code_quality)). No renderer prints: each is a
/// `Display`, and where its output goes is the application's choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    name: String,
    checks: Vec<Checked>,
}

impl Report {
    /// A report with nothing in it yet, under the doctor's `name`, such as
    /// `acme doctor`. The name is what a reader of several reports tells
    /// them apart by, and what an annotation is titled with.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            checks: Vec::new(),
        }
    }

    /// Runs each of `checks` and reports what they found, in their order.
    ///
    /// The checks run one after another, never at once. Running them at
    /// once needs something to spawn onto, and no component names a runtime
    /// (ADR-0002); and one at a time, a check that changes what the next
    /// one sees behaves the same on every run. A doctor that wants them at
    /// once runs them on its own executor and adds each finding with
    /// [`push`](Self::push).
    ///
    /// `checks` is a slice of any one type of check, which a list of
    /// different checks is as `&[Box<dyn DynCheck>]` or `&[&dyn DynCheck]`
    /// ([`DynCheck`](crate::DynCheck)).
    pub fn run<C: Check>(
        name: impl Into<String>,
        checks: &[C],
    ) -> impl Future<Output = Self> + Send {
        let mut report = Self::new(name);
        async move {
            for check in checks {
                let finding = check.run().await;
                report.push(check.id(), check.title(), finding);
            }
            report
        }
    }

    /// Adds what was found under the check `id`, titled `title`, after
    /// everything already in the report.
    ///
    /// This is how a doctor reports what it did not find through a
    /// [`Check`]: a pass over a whole config that yields many findings, or
    /// checks it ran at once on its own executor.
    pub fn push(&mut self, id: impl Into<String>, title: impl Into<String>, finding: Finding) {
        self.checks.push(Checked {
            id: id.into(),
            title: title.into(),
            finding,
        });
    }

    /// The doctor's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Every check and what it found, in the order they were added.
    #[must_use]
    pub fn checks(&self) -> &[Checked] {
        &self.checks
    }

    /// The report's own status: the worst of its checks'
    /// ([`Status::worst`]).
    ///
    /// A report with no check in it, or with every check skipped, is
    /// [`Status::Skip`] and not [`Status::Ok`]: nothing was found wrong
    /// because nothing was looked at, and a reader should not take that for
    /// a pass.
    #[must_use]
    pub fn status(&self) -> Status {
        self.checks
            .iter()
            .map(|checked| checked.finding.status())
            .fold(Status::Skip, Status::worst)
    }

    /// How many checks came out as `status`.
    #[must_use]
    pub fn count(&self, status: Status) -> usize {
        self.checks
            .iter()
            .filter(|checked| checked.finding.status() == status)
            .count()
    }

    /// The exit code the report calls for, as `codes` gives one to a
    /// warning and to a failure. A report that holds or was skipped is 0.
    #[must_use]
    pub fn exit_code(&self, codes: ExitCodes) -> u8 {
        match self.status() {
            Status::Ok | Status::Skip => 0,
            Status::Warn => codes.warn,
            Status::Fail => codes.fail,
        }
    }

    /// The report as lines for a person to read.
    #[must_use]
    pub const fn text(&self) -> Text<'_> {
        Text::of(self)
    }

    /// The report as one JSON document, as
    /// `schemas/doctor-report.schema.json` describes it.
    #[must_use]
    pub const fn json(&self) -> Json<'_> {
        Json::of(self)
    }

    /// The report as GitHub Actions workflow commands, one annotation for
    /// each check that did not simply hold.
    #[must_use]
    #[cfg(feature = "ci")]
    pub const fn github(&self) -> Github<'_> {
        Github::of(self)
    }

    /// The report as the Markdown of a CI step's summary, within the size
    /// GitHub Actions takes for one.
    #[must_use]
    #[cfg(feature = "ci")]
    pub const fn markdown(&self) -> Markdown<'_> {
        Markdown::of(self)
    }

    /// The report as a SARIF 2.1.0 log, a result for each check that did
    /// not simply hold.
    #[must_use]
    #[cfg(feature = "ci")]
    pub const fn sarif(&self) -> Sarif<'_> {
        Sarif::of(self)
    }

    /// The report as GitLab's Code Quality report, an issue for each check
    /// that did not simply hold.
    #[must_use]
    #[cfg(feature = "ci")]
    pub const fn code_quality(&self) -> CodeQuality<'_> {
        CodeQuality::of(self)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::task::Poll;

    use lunarlight_testkit::{answered, poll_once, sendable};

    use super::*;
    use crate::check::DynCheck;
    use crate::check::testing::{Fixed, Never};

    fn ran<C: Check>(checks: &[C]) -> Report {
        answered(Report::run("doctor", checks)).unwrap()
    }

    fn held() -> Fixed {
        Fixed::new("config", "The config", Finding::ok("It reads."))
    }

    fn warned() -> Fixed {
        Fixed::new(
            "cache.attempts",
            "The cache's attempts",
            Finding::warn("what warned", "means warned", "todo warned"),
        )
    }

    fn failed() -> Fixed {
        Fixed::new(
            "cache.kind",
            "The cache",
            Finding::fail("what failed", "means failed", "todo failed"),
        )
    }

    fn skipped() -> Fixed {
        Fixed::new("cache.key", "The cache's key", Finding::skip("Not set."))
    }

    fn pushed(findings: &[Finding]) -> Report {
        let mut report = Report::new("doctor");
        for finding in findings {
            report.push("id", "title", finding.clone());
        }
        report
    }

    #[test]
    fn a_report_holds_what_each_check_found_in_the_order_they_ran() {
        let checks = [held(), failed(), skipped()];
        let report = ran(&checks);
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
            checks.iter().map(Fixed::asked).collect::<Vec<_>>(),
            [1, 1, 1]
        );
    }

    #[test]
    fn a_report_runs_a_list_of_different_checks_as_trait_objects() {
        let (config, cache) = (held(), failed());
        let borrowed: [&dyn DynCheck; 2] = [&config, &cache];
        assert_eq!(ran(&borrowed).checks().len(), 2);
        let boxed: Vec<Box<dyn DynCheck + Send>> = vec![Box::new(held()), Box::new(failed())];
        assert_eq!(ran(&boxed), ran(&borrowed));
        let shared: Vec<Arc<dyn DynCheck + Send>> = vec![Arc::new(held()), Arc::new(failed())];
        assert_eq!(ran(&shared), ran(&borrowed));
        assert_eq!((config.asked(), cache.asked()), (3, 3));
    }

    #[test]
    fn a_report_waits_for_a_check_and_runs_none_after_it_meanwhile() {
        let last = held();
        let checks: [&dyn DynCheck; 2] = [&Never, &last];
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
        let mut report = ran(&[held()]);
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
    fn a_reports_status_is_the_worst_of_its_checks() {
        let (ok, skip) = (Finding::ok("ok"), Finding::skip("skip"));
        let warn = Finding::warn("warn", "means", "todo");
        let fail = Finding::fail("fail", "means", "todo");
        assert_eq!(pushed(&[]).status(), Status::Skip);
        assert_eq!(pushed(&[skip.clone(), skip.clone()]).status(), Status::Skip);
        assert_eq!(pushed(&[skip.clone(), ok.clone()]).status(), Status::Ok);
        assert_eq!(pushed(&[ok.clone(), skip.clone()]).status(), Status::Ok);
        assert_eq!(
            pushed(&[ok.clone(), warn.clone(), skip.clone()]).status(),
            Status::Warn
        );
        assert_eq!(
            pushed(&[fail.clone(), warn.clone(), ok.clone()]).status(),
            Status::Fail
        );
        assert_eq!(pushed(&[warn, ok, skip, fail]).status(), Status::Fail);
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
        ]);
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
        assert_eq!(codes(&ran(&[skipped()])), (0, 0, 0));
        assert_eq!(codes(&ran(&[held(), skipped()])), (0, 0, 0));
        assert_eq!(codes(&ran(&[held(), warned()])), (0, 1, 7));
        assert_eq!(codes(&ran(&[warned(), failed()])), (1, 2, 9));
    }
}
