//! What a doctor found, check by check.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use lunarlight_clock::Timer;

use serde::Serialize;
use serde_json::value::RawValue;

use crate::check::Check;
use crate::finding::Finding;
#[cfg(feature = "ci")]
use crate::render::{Annotated, CodeQuality, Github, Markdown, Sarif};
use crate::render::{Json, Text};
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
///
/// # An application's own section
///
/// An application keeps a section of its own in the one report, such as
/// the state of a federation it belongs to, as a JSON object beside the
/// checks ([`set_extension`](Self::set_extension)). The JSON report carries
/// it as `extension`, and the SARIF log as its run's `properties.extension`.
/// The text, the annotations and the step's summary are for a person, who
/// reads the checks; and GitLab's Code Quality report and the annotations
/// of a check run are lists of what the checks found, with no place for
/// anything beside them. So none of those five writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    name: String,
    checks: Vec<Checked>,
    extension: Option<Extension>,
}

/// An application's own object, held as the text every renderer writes.
///
/// It is held as `serde_json`'s raw text, made once when the report takes
/// it, so a renderer writes it as it is and has nothing to read again or
/// refuse.
#[derive(Debug, Clone)]
pub(crate) struct Extension(Box<RawValue>);

impl Extension {
    /// The object, as every renderer writes it.
    pub(crate) fn raw(&self) -> &RawValue {
        &self.0
    }
}

impl PartialEq for Extension {
    fn eq(&self, other: &Self) -> bool {
        self.0.get() == other.0.get()
    }
}

impl Eq for Extension {}

impl Report {
    /// A report with nothing in it yet, under the doctor's `name`, such as
    /// `acme doctor`. The name is what a reader of several reports tells
    /// them apart by, and what an annotation is titled with.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            checks: Vec::new(),
            extension: None,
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

    /// Runs each of `checks` as [`run`](Self::run) does, and gives each
    /// `within` to answer, as `timer` counts it.
    ///
    /// A doctor is run when something is wrong, which is when a service
    /// does not answer, so a check that waits on one must not hang the
    /// doctor. A check that has not answered once `within` has passed is
    /// given up, its future dropped, and reported as failed: it says it
    /// gave no answer within that many milliseconds, and the next check
    /// runs. The checks still run one after another, so the doctor takes at
    /// most `within` for each.
    ///
    /// The wait is `timer`'s, the clock crate's port, so no runtime is named
    /// here (ADR-0002): a host hands the timer of its own executor, and a
    /// test one that waits no real time.
    pub fn run_within<C: Check, T: Timer>(
        name: impl Into<String>,
        checks: &[C],
        timer: &T,
        within: Duration,
    ) -> impl Future<Output = Self> + Send {
        let mut report = Self::new(name);
        async move {
            for check in checks {
                let finding = in_time(check.run(), timer.sleep(within))
                    .await
                    .unwrap_or_else(|| late(within));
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

    /// Keeps `object`, the JSON text of an application's own object, as the
    /// report's extension, in place of any it held.
    ///
    /// The object is written as the application wrote it, with the space
    /// between its tokens taken out: its keys in their order, each number
    /// and each escape as it is spelt. The report does not read what it
    /// says, so it writes the same bytes in every language, which a writer
    /// that builds values and prints them again would not. It is read as
    /// `lunarlight-json` reads a stranger's object, within its default
    /// limits and with each key once, since a reader that meets a key twice
    /// may take either value.
    ///
    /// A byte order mark before the object is passed over, as
    /// `lunarlight-json` passes over one, and is not written: it marks the
    /// text, and is no part of the object. The text the renderers write is
    /// then taken by `serde_json` too, which writes it, so what one reader
    /// takes and the other would not is refused here, never met by a
    /// renderer.
    ///
    /// The object is the application's to word, as the sentences of a
    /// finding are a check's: nothing in it is redacted, so an application
    /// writes no credential into it. The JSON report and the SARIF log
    /// write it, and a SARIF log is uploaded to code scanning, so an
    /// application that writes what it was configured with there keeps it
    /// with `set_extension_checked` (the `redact` feature), which refuses
    /// an object that holds one of its secrets.
    ///
    /// # Errors
    ///
    /// The `lunarlight_json::Error` of the text, where it is not one JSON
    /// object, has a key twice in an object, or is larger or deeper than
    /// the default limits; and `unexpected`, at its start, where
    /// `serde_json` would not take what `lunarlight-json` took. The report
    /// is then as it was.
    pub fn set_extension(&mut self, object: &str) -> Result<(), lunarlight_json::Error> {
        lunarlight_json::parse_object(object.as_bytes(), &lunarlight_json::Options::new())?;
        let unmarked = object.strip_prefix('\u{feff}').unwrap_or(object);
        self.extension = Some(Extension(raw(object, unmarked)?));
        Ok(())
    }

    /// Keeps `object` as [`set_extension`](Self::set_extension) does, once
    /// `gate` finds none of the secrets it holds in it, however it is
    /// written there: as it is, escaped as JSON escapes it, percent-encoded,
    /// in Base64 or in hexadecimal.
    ///
    /// The object is published with the JSON report and the SARIF log, so
    /// an application that writes what it was configured with into it hands
    /// the gate of its credentials here, and an object that would publish
    /// one is never kept.
    ///
    /// # Errors
    ///
    /// [`ExtensionError::Leak`] where the gate finds a secret in the text,
    /// which says nothing of which or where; [`ExtensionError::Json`] where
    /// [`set_extension`](Self::set_extension) refuses it. The report is then
    /// as it was.
    #[cfg(feature = "redact")]
    pub fn set_extension_checked(
        &mut self,
        gate: &lunarlight_redact::Gate,
        object: &str,
    ) -> Result<(), ExtensionError> {
        let checked = gate.check(object).map_err(ExtensionError::Leak)?;
        self.set_extension(checked.as_str())
            .map_err(ExtensionError::Json)
    }

    /// The application's own object, as the reports write it, where it
    /// keeps one.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        self.extension
            .as_ref()
            .map(|extension| extension.raw().get())
    }

    /// The application's own object, as a renderer writes it.
    pub(crate) fn raw_extension(&self) -> Option<&RawValue> {
        self.extension.as_ref().map(Extension::raw)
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

    /// The report as the annotations of a check run on a forge, one for
    /// each check that did not simply hold and points at a file, and the
    /// checks that are none.
    #[must_use]
    #[cfg(feature = "ci")]
    pub const fn annotated(&self) -> Annotated<'_> {
        Annotated::of(self)
    }
}

/// Why [`Report::set_extension_checked`] kept no object.
#[cfg(feature = "redact")]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExtensionError {
    /// The gate found one of its secrets in the text. Which, and where, is
    /// not said: saying it would print the secret.
    Leak(lunarlight_redact::Leak),
    /// The text is no JSON object the report keeps, as
    /// [`Report::set_extension`] refuses it.
    Json(lunarlight_json::Error),
}

#[cfg(feature = "redact")]
impl ExtensionError {
    /// The kind of the error, in `snake_case`: `leak`, or the kind of the
    /// JSON's refusal, such as `not_an_object`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Leak(leak) => leak.kind(),
            Self::Json(refused) => refused.kind(),
        }
    }
}

/// What the gate or the JSON's reader says, as it says it.
#[cfg(feature = "redact")]
impl std::fmt::Display for ExtensionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Leak(leak) => std::fmt::Display::fmt(leak, f),
            Self::Json(refused) => std::fmt::Display::fmt(refused, f),
        }
    }
}

#[cfg(feature = "redact")]
impl std::error::Error for ExtensionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Leak(leak) => Some(leak),
            Self::Json(refused) => Some(refused),
        }
    }
}

/// What a check that gave no answer in time is found to be: its `what`,
/// with `{ms}` for how many milliseconds it was given, its `means` and its
/// `todo`. The twins read them from `tables.json`, so every language says
/// the same.
pub(crate) const LATE: [&str; 3] = [
    "The check gave no answer within {ms} ms.",
    "What it looks at may wait on a service that does not answer, so what it would have found is not known.",
    "Find out what it waits on, or give it more time.",
];

/// The finding of a check that gave no answer within `within`.
fn late(within: Duration) -> Finding {
    let [what, means, todo] = LATE;
    Finding::fail(
        what.replace("{ms}", &within.as_millis().to_string()),
        means,
        todo,
    )
}

/// What `check` answers, or nothing where `late` completes first. A check
/// that answers in the same poll as the wait ends has answered in time.
async fn in_time(
    check: impl Future<Output = Finding>,
    late: impl Future<Output = ()>,
) -> Option<Finding> {
    let mut check = pin!(check);
    let mut late = pin!(late);
    poll_fn(|context| {
        if let Poll::Ready(finding) = check.as_mut().poll(context) {
            return Poll::Ready(Some(finding));
        }
        late.as_mut().poll(context).map(|()| None)
    })
    .await
}

/// `json`, which is JSON, with the space between its tokens taken out and
/// every other character kept: inside a string a space is part of the
/// value, and a quote that a backslash escapes does not end it.
/// `unmarked`, the object of `object` without its byte order mark, as the
/// raw text every renderer writes: compacted, and taken by `serde_json`,
/// or refused as `unexpected` at the start of `object` where it is not.
///
/// What `lunarlight-json` took, `serde_json` takes too, so the refusal is
/// a guard: should the two readers ever part, a renderer still never meets
/// a text it would write wrongly.
fn raw(object: &str, unmarked: &str) -> Result<Box<RawValue>, lunarlight_json::Error> {
    RawValue::from_string(compacted(unmarked))
        .map_err(|_| lunarlight_json::Error::new(lunarlight_json::Kind::Unexpected, object, 0))
}

fn compacted(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut quoted, mut escaped) = (false, false);
    for character in json.chars() {
        if quoted {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                quoted = false;
            }
            out.push(character);
        } else if !matches!(character, ' ' | '\t' | '\n' | '\r') {
            quoted = character == '"';
            out.push(character);
        }
    }
    out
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
    fn a_check_that_gives_no_answer_in_time_fails_and_the_next_runs() {
        let last = held();
        let checks: [&dyn DynCheck; 2] = [&Never, &last];
        let within = Duration::from_millis(2_500);
        let report = answered(Report::run_within("doctor", &checks, &Now, within)).unwrap();
        let [what, means, todo] = LATE;
        assert_eq!(
            report.checks()[0].finding(),
            &Finding::fail(what.replace("{ms}", "2500"), means, todo)
        );
        assert_eq!(
            report.checks()[0].finding().what(),
            "The check gave no answer within 2500 ms."
        );
        assert_eq!(report.checks()[0].id(), Never.id());
        assert_eq!(report.checks()[1].finding(), &Finding::ok("It reads."));
        assert_eq!(last.asked(), 1);
    }

    #[test]
    fn a_check_that_answers_in_time_is_reported_as_it_answered() {
        let checks = [held(), failed()];
        let report = answered(Report::run_within("doctor", &checks, &Now, Duration::ZERO)).unwrap();
        assert_eq!(report, ran(&checks));
        let report = answered(Report::run_within(
            "doctor",
            &checks,
            &Ever,
            Duration::from_secs(1),
        ))
        .unwrap();
        assert_eq!(report, ran(&checks));
    }

    #[test]
    fn a_report_with_a_bound_waits_while_neither_answers() {
        let last = held();
        let checks: [&dyn DynCheck; 2] = [&Never, &last];
        let run = Report::run_within("doctor", &checks, &Ever, Duration::from_secs(1));
        assert_eq!(poll_once(sendable(run)), Poll::Pending);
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

    #[test]
    fn an_application_s_object_is_kept_as_it_was_written_without_its_space() {
        let mut report = ran(&[held()]);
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
    fn what_is_no_object_or_says_a_key_twice_is_refused_and_the_report_kept() {
        let mut report = Report::new("doctor");
        report.set_extension(r#"{"kept":true}"#).unwrap();
        for (text, kind) in [
            ("[]", "not_an_object"),
            ("\"text\"", "not_an_object"),
            (r#"{"a":1,"a":2}"#, "repeated"),
            (r#"{"a":{"b":1,"b":1}}"#, "repeated"),
            ("{", "end"),
            (r#"{"a":1} {}"#, "trailing"),
            ("", "end"),
        ] {
            let refused = report.set_extension(text).unwrap_err();
            assert_eq!(refused.kind(), kind, "{text}");
            assert_eq!(report.extension(), Some(r#"{"kept":true}"#), "{text}");
        }
        let deep = format!("{}1{}", "{\"a\":".repeat(200), "}".repeat(200));
        assert_eq!(report.set_extension(&deep).unwrap_err().kind(), "too_deep");
    }

    #[test]
    fn a_text_serde_json_would_not_take_is_refused_at_its_start() {
        assert_eq!(raw("\u{feff}{ }", "{ }").unwrap().get(), "{}");
        let refused = raw("\u{feff}{", "{").unwrap_err();
        assert_eq!(refused.kind(), "unexpected");
        assert_eq!(
            refused,
            lunarlight_json::Error::new(lunarlight_json::Kind::Unexpected, "\u{feff}{", 0)
        );
    }

    #[cfg(feature = "redact")]
    #[test]
    fn an_object_the_gate_finds_a_secret_in_is_refused_and_the_report_kept() {
        use lunarlight_redact::Gate;
        use lunarlight_secret::Secret;

        let gate = Gate::new(&[Secret::new(String::from("hunter2-hunter2"))]).unwrap();
        let mut report = Report::new("doctor");
        report
            .set_extension_checked(&gate, r#"{ "zone": "eu" }"#)
            .unwrap();
        assert_eq!(report.extension(), Some(r#"{"zone":"eu"}"#));
        for text in [
            r#"{"password":"hunter2-hunter2"}"#,
            r#"{"url":"https://a:hunter2%2Dhunter2@b"}"#,
            r#"{"key":"aHVudGVyMi1odW50ZXIy"}"#,
        ] {
            let refused = report.set_extension_checked(&gate, text).unwrap_err();
            assert_eq!(refused.kind(), "leak", "{text}");
            assert_eq!(refused.to_string(), "the text holds a known secret");
            assert!(std::error::Error::source(&refused).is_some());
            assert_eq!(report.extension(), Some(r#"{"zone":"eu"}"#), "{text}");
        }
        let refused = report.set_extension_checked(&gate, "[]").unwrap_err();
        assert_eq!(refused.kind(), "not_an_object");
        assert_eq!(
            refused.to_string(),
            report.set_extension("[]").unwrap_err().to_string()
        );
        assert!(std::error::Error::source(&refused).is_some());
        assert_eq!(report.extension(), Some(r#"{"zone":"eu"}"#));
        let empty = Gate::new(&[]).unwrap();
        report.set_extension_checked(&empty, "{}").unwrap();
        assert_eq!(report.extension(), Some("{}"));
    }

    #[test]
    fn reports_are_equal_where_their_objects_are_written_alike() {
        let with = |object: &str| {
            let mut report = Report::new("doctor");
            report.set_extension(object).unwrap();
            report
        };
        assert_eq!(with(r#"{"a": 1}"#), with(r#"{"a":1}"#));
        assert_ne!(with(r#"{"a":1}"#), with(r#"{"a":2}"#));
        assert_ne!(with(r#"{"a":1}"#), Report::new("doctor"));
    }
}
