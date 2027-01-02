//! What a doctor found, check by check.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_said::Said;
use serde::{Serialize, Serializer};
use serde_json::value::RawValue;

use crate::check::Check;
use crate::finding::Finding;
use crate::messages;
#[cfg(feature = "ci")]
use crate::render::{Annotated, CodeQuality, Github, Markdown, Sarif};
use crate::render::{Json, Text};
use crate::status::Status;
use crate::words::{Held, Words};

/// One line of a report: a check, named, and what it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    id: String,
    title: Words,
    finding: Finding,
}

/// One line of a report: a check, named, and what it found.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(rename = "Checked", transform = crate::schema::every_key_but_said)
)]
pub(crate) struct Line<'a> {
    /// What names the check, the same in every run. A check that looks at
    /// several things of one kind answers once for each, so an id may be in
    /// a report more than once.
    id: &'a str,
    /// What was checked, in a few words a person reads.
    title: &'a str,
    /// What it found.
    #[serde(flatten)]
    finding: &'a Finding,
    /// The message each of the check's sentences is said by, for a reader
    /// that says it in a language of its own. A check whose every sentence
    /// is words alone has no `said`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, schemars(with = "Messages<'static>"))]
    said: Option<Messages<'a>>,
}

/// The message each sentence of a check is said by, under the sentence's own
/// name. A sentence that is words alone is left out.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(rename = "Said", transform = crate::schema::no_key)
)]
struct Messages<'a> {
    /// The message of the check's title.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, schemars(with = "crate::schema::Message"))]
    title: Option<&'a Held>,
    /// The message of what was found.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, schemars(with = "crate::schema::Message"))]
    what: Option<&'a Held>,
    /// The message of what that means.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, schemars(with = "crate::schema::Message"))]
    means: Option<&'a Held>,
    /// The message of what to do about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, schemars(with = "crate::schema::Message"))]
    todo: Option<&'a Held>,
}

/// A check is written as its line of the JSON report.
impl Serialize for Checked {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let [what, means, todo] = self.finding.held();
        let title = self.title.held();
        let messages = Messages {
            title,
            what,
            means,
            todo,
        };
        let any = [title, what, means, todo].iter().any(Option::is_some);
        Line {
            id: &self.id,
            title: self.title.as_str(),
            finding: &self.finding,
            said: any.then_some(messages),
        }
        .serialize(serializer)
    }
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
        self.title.as_str()
    }

    /// What was checked, in no language, where a message of this program
    /// says it.
    #[must_use]
    pub const fn title_said(&self) -> Option<&Said<'static>> {
        self.title.said()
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
    /// `object`, which is JSON that `lunarlight-json` took, or the refusal of
    /// what `serde_json` would not take.
    pub(crate) fn of(object: &str) -> Result<Self, lunarlight_json::Error> {
        let unmarked = object.strip_prefix('\u{feff}').unwrap_or(object);
        raw(object, unmarked).map(Self)
    }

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
    pub fn push(&mut self, id: impl Into<String>, title: impl Into<Words>, finding: Finding) {
        self.checks.push(Checked {
            id: id.into(),
            title: title.into(),
            finding,
        });
    }

    /// Adds what was found as [`push`](Self::push) does, its sentences said
    /// by the messages `said` writes: the JSON text of an object as a check's
    /// `said` is in the JSON report, with a message, its `id` and its
    /// `arguments`, under `title`, `what`, `means` or `todo`.
    ///
    /// It is for a program in another language, whose messages have ids this
    /// one does not hold. The report writes them as they are, and
    /// [`translated`](Self::translated) leaves their sentences in English.
    ///
    /// # Errors
    ///
    /// The `lunarlight_json::Error` of the text, where it is not one JSON
    /// object, has a key twice in an object, or is larger or deeper than the
    /// default limits; and `unexpected` at a member that is no message, or
    /// that the check has no sentence for. The report is then as it was.
    pub fn push_said(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        finding: Finding,
        said: &str,
    ) -> Result<(), lunarlight_json::Error> {
        let options = lunarlight_json::Options::new();
        let document = lunarlight_json::parse_object(said.as_bytes(), &options)?;
        let title: String = title.into();
        let mut checked = Checked {
            id: id.into(),
            title: Words::from(title),
            finding,
        };
        for message in document.root().children() {
            let sentence = match message.name() {
                "title" => Some(&mut checked.title),
                name => checked.finding.sentence(name),
            };
            let words = sentence.and_then(|words| Some((words.written(&message)?, words)));
            let Some((written, sentence)) = words else {
                let unexpected = lunarlight_json::Kind::Unexpected;
                let at = message.span().start;
                return Err(lunarlight_json::Error::new(unexpected, said, at));
            };
            *sentence = written;
        }
        self.checks.push(checked);
        Ok(())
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
        self.extension = Some(Extension::of(object)?);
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
        // Within the limits first, as the gate bounds no text itself.
        lunarlight_json::parse_object(object.as_bytes(), &lunarlight_json::Options::new())
            .map_err(ExtensionError::Json)?;
        let checked = gate.check(object).map_err(ExtensionError::Leak)?;
        self.set_extension(checked.as_str())
            .map_err(ExtensionError::Json)
    }

    /// The same report, each sentence a message says in the language `say`
    /// puts it into: a check's title, and what a finding says. One that is
    /// words alone, or that `say` has no words for, stays as it is.
    ///
    /// Every renderer of the report it answers says the findings so. What a
    /// program reads is the same in both: an id, a status, the message in the
    /// JSON report, and a finding's fingerprint, which is made of its
    /// English. What a renderer says around the findings is put in a language
    /// by [`Text::translated`] and `Markdown::translated`, which put the
    /// findings in it too.
    #[must_use]
    pub fn translated(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Self {
        let checks = self.checks.iter().map(|checked| Checked {
            id: checked.id.clone(),
            title: checked.title.told(say),
            finding: checked.finding.told(say),
        });
        Self {
            name: self.name.clone(),
            checks: checks.collect(),
            extension: self.extension.clone(),
        }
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

/// The finding of a check that gave no answer within `within`.
fn late(within: Duration) -> Finding {
    let millis = u64::try_from(within.as_millis()).unwrap_or(u64::MAX);
    Finding::fail(
        messages::late_what(millis),
        messages::late_means(),
        messages::late_todo(),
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

/// `json`, which is JSON, with the space between its tokens taken out and
/// every other character kept: inside a string a space is part of the
/// value, and a quote that a backslash escapes does not end it.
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
    use super::*;

    fn pushed(findings: &[Finding]) -> Report {
        let mut report = Report::new("doctor");
        for finding in findings {
            report.push("id", "title", finding.clone());
        }
        report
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
    fn a_report_put_in_a_language_says_each_message_in_it_and_keeps_the_rest() {
        use lunarlight_said::Message;

        let mut report = Report::new("doctor");
        report.set_extension(r#"{"a":1}"#).unwrap();
        report.push(
            "config",
            Message::plain("acme.title", "The config"),
            Finding::fail(
                Message::plain("acme.what", "It does not read."),
                "The service does not start.",
                Message::plain("acme.todo", "Mend it."),
            )
            .withheld("KEY"),
        );
        let told = report.translated(&|said| match said.id() {
            "acme.title" => Some("De configuratie".to_owned()),
            "acme.what" => Some("Zij is niet leesbaar.".to_owned()),
            _ => None,
        });
        assert_eq!(
            (told.name(), told.extension()),
            ("doctor", Some(r#"{"a":1}"#))
        );
        let [checked] = told.checks() else {
            panic!("one check is in the report");
        };
        let finding = checked.finding();
        assert_eq!(
            (checked.id(), checked.title()),
            ("config", "De configuratie")
        );
        assert_eq!(checked.title_said().map(Said::id), Some("acme.title"));
        assert_eq!(finding.what(), "Zij is niet leesbaar.");
        assert_eq!(finding.means(), Some("The service does not start."));
        assert_eq!(finding.todo(), Some("Mend it."));
        assert_eq!(finding.evidence(), report.checks()[0].finding().evidence());
        assert_eq!(finding.status(), Status::Fail);
        assert_eq!(
            serde_json::to_value(checked).unwrap()["said"],
            serde_json::to_value(&report.checks()[0]).unwrap()["said"]
        );
    }

    #[test]
    fn a_check_is_written_with_the_messages_that_say_it_and_only_those() {
        use lunarlight_said::Message;
        use serde_json::json;

        let mut report = pushed(&[Finding::ok("It reads.")]);
        let plain = serde_json::to_value(&report.checks()[0]).unwrap();
        assert_eq!(plain.get("said"), None);
        assert_eq!(report.checks()[0].title_said(), None);
        let message = |id: &'static str| Message::plain(id, "words");
        let written = |id: &str| json!({ "id": id, "arguments": {} });
        for (title, finding, said) in [
            (
                Words::from(message("acme.title")),
                Finding::ok("what"),
                json!({ "title": written("acme.title") }),
            ),
            (
                "title".into(),
                Finding::ok(message("acme.what")),
                json!({ "what": written("acme.what") }),
            ),
            (
                "title".into(),
                Finding::ok("what").with_means(message("acme.means")),
                json!({ "means": written("acme.means") }),
            ),
            (
                "title".into(),
                Finding::ok("what").with_todo(message("acme.todo")),
                json!({ "todo": written("acme.todo") }),
            ),
        ] {
            report.push("id", title, finding);
            let last = serde_json::to_value(report.checks().last()).unwrap();
            assert_eq!(last["said"], said);
        }
    }

    #[test]
    fn the_messages_of_another_program_are_written_with_the_check_they_say() {
        let mut report = Report::new("doctor");
        let failed = || Finding::fail("what", "means", "todo");
        let said = concat!(
            r#"{"title":{"id":"a.title","arguments":{}},"what":{"id":"a.what","arguments":{"n":7}},"#,
            r#""means":{"id":"a.means","arguments":{}},"todo":{"id":"a.todo","arguments":{}}}"#,
        );
        report.push_said("a", "A", failed(), said).unwrap();
        report.push_said("b", "B", failed(), "{}").unwrap();
        let checks = report.checks();
        assert!(
            serde_json::to_string(&checks[0])
                .unwrap()
                .ends_with(&format!(r#","evidence":[],"said":{said}}}"#))
        );
        assert_eq!((checks[0].id(), checks[0].title()), ("a", "A"));
        assert_eq!(checks[0].finding().todo(), Some("todo"));
        assert_eq!(serde_json::to_value(&checks[1]).unwrap().get("said"), None);
    }

    #[test]
    fn a_member_that_says_no_sentence_of_the_check_is_refused_where_it_is() {
        let mut report = Report::new("doctor");
        let message = r#"{"id":"a","arguments":{}}"#;
        for (said, kind) in [
            ("[]".to_owned(), "not_an_object"),
            (r#"{"what":"a"}"#.to_owned(), "unexpected"),
            (r#"{"title":{}}"#.to_owned(), "unexpected"),
            (format!(r#"{{"means":{message}}}"#), "unexpected"),
            (format!(r#"{{"todo":{message}}}"#), "unexpected"),
            (format!(r#"{{"evidence":{message}}}"#), "unexpected"),
        ] {
            let refused = report
                .push_said("a", "A", Finding::ok("what"), &said)
                .unwrap_err();
            assert_eq!(refused.kind(), kind, "{said}");
            assert_eq!(report.checks(), [], "{said}");
        }
        let refused = report
            .push_said("a", "A", Finding::ok("what"), r#"{"what":"a"}"#)
            .unwrap_err();
        let unexpected = lunarlight_json::Kind::Unexpected;
        assert_eq!(
            refused,
            lunarlight_json::Error::new(unexpected, r#"{"what":"a"}"#, 8)
        );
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

        let value = "hunter2-hunter2";
        let gate = Gate::new(&[Secret::new(value.to_owned())]).unwrap();
        let mut report = Report::new("doctor");
        report
            .set_extension_checked(&gate, r#"{ "zone": "eu" }"#)
            .unwrap();
        assert_eq!(report.extension(), Some(r#"{"zone":"eu"}"#));
        let named = format!(r#"{{"password":"{value}"}}"#);
        for text in [
            named.as_str(),
            r#"{"url":"https://a:hunter2%2Dhunter2@b"}"#,
            r#"{"key":"aHVudGVyMi1odW50ZXIy"}"#,
        ] {
            let refused = report.set_extension_checked(&gate, text).unwrap_err();
            assert_eq!(refused.kind(), "leak", "{text}");
            assert_eq!(refused.to_string(), "the text holds a known secret");
            assert!(std::error::Error::source(&refused).is_some());
            assert_eq!(report.extension(), Some(r#"{"zone":"eu"}"#), "{text}");
        }
        // What is no object is refused before the gate reads it.
        let refused = report
            .set_extension_checked(&gate, r#"["hunter2-hunter2"]"#)
            .unwrap_err();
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
