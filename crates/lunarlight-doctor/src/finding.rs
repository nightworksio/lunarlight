//! What one check found.

use std::fmt;

use lunarlight_said::Said;
use lunarlight_secret::SecretText;
use serde::Serialize;

use crate::evidence::Evidence;
use crate::location::Location;
use crate::status::Status;
use crate::words::{Held, Words};

/// What one check found: how it came out, what was found, what that means
/// and what to do about it.
///
/// The three sentences are separate because their readers are. `what` is
/// the fact, and is all a reader who knows the system needs. `means` is the
/// consequence, for the reader who does not know why the fact matters.
/// `todo` is the repair, phrased as something to do. A doctor that folds
/// the three into one message leaves the reader to pull them apart again.
///
/// A finding that warns or fails is made with all three
/// ([`warn`](Self::warn), [`fail`](Self::fail)): a problem that does not say
/// what to do is a dead end, and "the repair comes later" is how a doctor
/// turns into a list of complaints. A finding that holds or was skipped
/// needs only `what`, and may say more.
///
/// A doctor whose checks already say each finding in one sentence, the
/// fact with its consequence and its repair, makes it with
/// [`said`](Self::said) and leaves `means` and `todo` out, rather than
/// cutting a sentence that reads well into three that do not.
///
/// Each of them is a text or a message of a catalog, as [`Words`] says. A
/// finding serialises as its words; the messages that say them are written by
/// the report it is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(transform = crate::schema::every_key))]
pub struct Finding {
    /// How the check came out.
    status: Status,
    /// What was found, as a fact. Where the check was skipped, why.
    #[cfg_attr(test, schemars(with = "String"))]
    what: Words,
    /// What that means for whoever runs the system. Null where the finding
    /// says nothing more than the fact, or where `what` says it in the one
    /// sentence a `warn` or a `fail` was said in.
    #[cfg_attr(test, schemars(with = "Option<String>"))]
    means: Option<Words>,
    /// What to do about it. Null where there is nothing to do, or where
    /// `what` says it in the one sentence a `warn` or a `fail` was said in.
    #[cfg_attr(test, schemars(with = "Option<String>"))]
    todo: Option<Words>,
    /// Where in a file the finding points. Null where it is about no file.
    location: Option<Location>,
    /// What the check saw that led to the finding, in the order it saw it.
    evidence: Vec<Evidence>,
}

impl Finding {
    /// What was checked holds, and `what` says what that was.
    #[must_use]
    pub fn ok(what: impl Into<Words>) -> Self {
        Self::said(Status::Ok, what)
    }

    /// The check did not run, and `what` says why, so a reader does not take
    /// its silence for a pass.
    #[must_use]
    pub fn skip(what: impl Into<Words>) -> Self {
        Self::said(Status::Skip, what)
    }

    /// It holds, at a cost or a risk worth knowing.
    #[must_use]
    pub fn warn(what: impl Into<Words>, means: impl Into<Words>, todo: impl Into<Words>) -> Self {
        Self::said(Status::Warn, what)
            .with_means(means)
            .with_todo(todo)
    }

    /// It does not hold, and something will not work until `todo` is done.
    #[must_use]
    pub fn fail(what: impl Into<Words>, means: impl Into<Words>, todo: impl Into<Words>) -> Self {
        Self::said(Status::Fail, what)
            .with_means(means)
            .with_todo(todo)
    }

    /// A finding of `status` said in the one `sentence`, with no `means`
    /// and no `todo`.
    ///
    /// For a warning or a failure the sentence carries all three: what was
    /// found, what it means and what to do, as in "`render.fuel` is set
    /// above its default, so a template may run longer; set it back where
    /// nothing needs it." Every renderer writes it as the finding's `what`.
    /// A check written for this crate says the three apart with
    /// [`warn`](Self::warn) and [`fail`](Self::fail), whose readers take
    /// each on its own; this is for checks that were written as sentences,
    /// and for a status the caller works out, such as a note that becomes
    /// a failure in a strict run. `said(Status::Ok, what)` is
    /// [`ok`](Self::ok)`(what)`, and the same holds for a skip.
    ///
    /// ```
    /// use lunarlight_doctor::{Finding, Report, Status};
    ///
    /// let mut report = Report::new("acme doctor");
    /// report.push(
    ///     "bounds",
    ///     "Soundness bounds",
    ///     Finding::said(
    ///         Status::Warn,
    ///         "render.fuel is set above its default, so a template may run longer; set it back where nothing needs it.",
    ///     ),
    /// );
    /// report.set_extension(r#"{"layer":"actions","online":false}"#)?;
    /// assert_eq!(report.status(), Status::Warn);
    /// assert!(report.json().to_string().ends_with(r#""extension":{"layer":"actions","online":false}}"#));
    /// # Ok::<(), lunarlight_json::Error>(())
    /// ```
    #[must_use]
    pub fn said(status: Status, sentence: impl Into<Words>) -> Self {
        Self {
            status,
            what: sentence.into(),
            means: None,
            todo: None,
            location: None,
            evidence: Vec::new(),
        }
    }

    /// The finding, saying also what it means. For a finding that holds or
    /// was skipped and has more to say than the fact.
    #[must_use]
    pub fn with_means(mut self, means: impl Into<Words>) -> Self {
        self.means = Some(means.into());
        self
    }

    /// The finding, saying also what to do: what would let a skipped check
    /// run, for one.
    #[must_use]
    pub fn with_todo(mut self, todo: impl Into<Words>) -> Self {
        self.todo = Some(todo.into());
        self
    }

    /// The finding, pointing at `location`: the file, and the line where
    /// the check knows it, in which the repair is made.
    #[must_use]
    pub fn at(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }

    /// The finding with one more piece of evidence, after what it has.
    #[must_use]
    pub fn with(mut self, evidence: Evidence) -> Self {
        self.evidence.push(evidence);
        self
    }

    /// The finding with one more value a report may print, as
    /// [`Evidence::shown`] records it.
    #[must_use]
    pub fn shown(self, name: impl Into<String>, value: impl Into<SecretText>) -> Self {
        self.with(Evidence::shown(name, value))
    }

    /// The finding with one more value, written as its `Display` writes
    /// it, as [`Evidence::displayed`] records it.
    #[must_use]
    pub fn displayed(self, name: impl Into<String>, value: &(impl fmt::Display + ?Sized)) -> Self {
        self.with(Evidence::displayed(name, value))
    }

    /// The finding with the evidence that a value is there and is not
    /// printed, as [`Evidence::withheld`] records it.
    #[must_use]
    pub fn withheld(self, name: impl Into<String>) -> Self {
        self.with(Evidence::withheld(name))
    }

    /// How the check came out.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// What was found.
    #[must_use]
    pub fn what(&self) -> &str {
        self.what.as_str()
    }

    /// What was found, in no language, where a message of this program says
    /// it.
    #[must_use]
    pub const fn what_said(&self) -> Option<&Said<'static>> {
        self.what.said()
    }

    /// What that means, where the finding says.
    #[must_use]
    pub fn means(&self) -> Option<&str> {
        self.means.as_ref().map(Words::as_str)
    }

    /// What that means, in no language, where a message of this program says
    /// it.
    #[must_use]
    pub fn means_said(&self) -> Option<&Said<'static>> {
        self.means.as_ref()?.said()
    }

    /// What to do about it, where the finding says.
    #[must_use]
    pub fn todo(&self) -> Option<&str> {
        self.todo.as_ref().map(Words::as_str)
    }

    /// What to do about it, in no language, where a message of this program
    /// says it.
    #[must_use]
    pub fn todo_said(&self) -> Option<&Said<'static>> {
        self.todo.as_ref()?.said()
    }

    /// Where in a file the finding points, where it points at one.
    #[must_use]
    pub const fn location(&self) -> Option<&Location> {
        self.location.as_ref()
    }

    /// What the check saw, in the order it was added.
    #[must_use]
    pub fn evidence(&self) -> &[Evidence] {
        &self.evidence
    }

    /// The English of what was found, whatever language it was put in: what
    /// the finding is known by from one run to the next.
    #[cfg(feature = "ci")]
    pub(crate) fn english(&self) -> &str {
        self.what.english()
    }

    /// The message each of its sentences is said by, where one says it:
    /// `what`, `means` and `todo`, in that order.
    pub(crate) fn held(&self) -> [Option<&Held>; 3] {
        [
            self.what.held(),
            self.means.as_ref().and_then(Words::held),
            self.todo.as_ref().and_then(Words::held),
        ]
    }

    /// The sentence of the name `name`, where the finding says one.
    pub(crate) fn sentence(&mut self, name: &str) -> Option<&mut Words> {
        match name {
            "what" => Some(&mut self.what),
            "means" => self.means.as_mut(),
            "todo" => self.todo.as_mut(),
            _ => None,
        }
    }

    /// The same finding, each of its sentences as `say` puts it.
    pub(crate) fn told(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Self {
        let told = |words: &Words| words.told(say);
        Self {
            what: told(&self.what),
            means: self.means.as_ref().map(told),
            todo: self.todo.as_ref().map(told),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_finding_that_holds_or_was_skipped_needs_only_the_fact() {
        let held = Finding::ok("The config file reads.");
        assert_eq!(held.status(), Status::Ok);
        assert_eq!(held.what(), "The config file reads.");
        assert_eq!((held.means(), held.todo()), (None, None));
        assert_eq!(held.evidence(), []);
        assert_eq!(held.location(), None);
        let skipped = Finding::skip("The cache key is not set here.");
        assert_eq!(skipped.status(), Status::Skip);
        assert_eq!(skipped.what(), "The cache key is not set here.");
        assert_eq!((skipped.means(), skipped.todo()), (None, None));
    }

    #[test]
    fn a_finding_that_warns_or_fails_says_all_three() {
        let warned = Finding::warn("what warned", "means warned", "todo warned");
        assert_eq!(warned.status(), Status::Warn);
        assert_eq!(warned.what(), "what warned");
        assert_eq!(warned.means(), Some("means warned"));
        assert_eq!(warned.todo(), Some("todo warned"));
        let failed = Finding::fail("what failed", "means failed", "todo failed");
        assert_eq!(failed.status(), Status::Fail);
        assert_eq!(failed.what(), "what failed");
        assert_eq!(failed.means(), Some("means failed"));
        assert_eq!(failed.todo(), Some("todo failed"));
    }

    #[test]
    fn a_finding_put_in_a_language_says_each_of_its_sentences_in_it() {
        use lunarlight_said::Message;

        let finding = Finding::fail(
            Message::plain("acme.what", "It does not read."),
            Message::plain("acme.means", "The service does not start."),
            Message::plain("acme.todo", "Mend it."),
        );
        let told = finding.told(&|said| Some(format!("nl {}", said.id())));
        assert_eq!(told.what(), "nl acme.what");
        assert_eq!(told.means(), Some("nl acme.means"));
        assert_eq!(told.todo(), Some("nl acme.todo"));
        assert_eq!(told.status(), Status::Fail);
        assert_eq!(finding.told(&|_| None), finding);
    }

    #[test]
    fn a_finding_said_in_one_sentence_has_no_other() {
        for status in Status::ALL {
            let said = Finding::said(status, "x is above its default; set it back.");
            assert_eq!(said.status(), status);
            assert_eq!(said.what(), "x is above its default; set it back.");
            assert_eq!((said.means(), said.todo()), (None, None));
            assert_eq!((said.location(), said.evidence()), (None, &[][..]));
        }
        assert_eq!(Finding::said(Status::Ok, "held"), Finding::ok("held"));
        assert_eq!(Finding::said(Status::Skip, "off"), Finding::skip("off"));
        assert_eq!(
            serde_json::to_value(Finding::said(Status::Fail, "what")).unwrap(),
            json!({
                "status": "fail",
                "what": "what",
                "means": null,
                "todo": null,
                "location": null,
                "evidence": [],
            })
        );
    }

    #[test]
    fn a_skipped_check_may_say_what_would_let_it_run() {
        let skipped = Finding::skip("The cache key is not set here.")
            .with_means("Nothing that reads it was checked.")
            .with_todo("Run the doctor where it is set.");
        assert_eq!(skipped.status(), Status::Skip);
        assert_eq!(skipped.means(), Some("Nothing that reads it was checked."));
        assert_eq!(skipped.todo(), Some("Run the doctor where it is set."));
    }

    #[test]
    fn a_finding_points_at_the_last_location_it_was_given() {
        let finding = Finding::fail("what", "means", "todo").at(Location::in_file("a.toml"));
        assert_eq!(finding.location(), Some(&Location::in_file("a.toml")));
        let moved = finding.at(Location::at_column("b.toml", 2, 5));
        assert_eq!(moved.location(), Some(&Location::at_column("b.toml", 2, 5)));
    }

    #[test]
    fn evidence_is_kept_in_the_order_it_was_added() {
        let finding = Finding::ok("The cache answers.")
            .shown("cache.kind", "redis")
            .withheld("CACHE_URL")
            .displayed("cache.attempts", &3)
            .with(Evidence::shown("path", "app.toml"));
        assert_eq!(
            finding.evidence(),
            [
                Evidence::shown("cache.kind", "redis"),
                Evidence::withheld("CACHE_URL"),
                Evidence::shown("cache.attempts", "3"),
                Evidence::shown("path", "app.toml"),
            ]
        );
    }

    #[test]
    fn a_finding_is_written_as_json_with_every_key_present() {
        let failed = Finding::fail("what", "means", "todo")
            .at(Location::at_line("app.toml", 3))
            .withheld("CACHE_URL");
        assert_eq!(
            serde_json::to_value(&failed).unwrap(),
            json!({
                "status": "fail",
                "what": "what",
                "means": "means",
                "todo": "todo",
                "location": { "file": "app.toml", "line": 3, "column": null },
                "evidence": [{ "name": "CACHE_URL", "value": null }],
            })
        );
        assert_eq!(
            serde_json::to_value(Finding::ok("what")).unwrap(),
            json!({
                "status": "ok",
                "what": "what",
                "means": null,
                "todo": null,
                "location": null,
                "evidence": [],
            })
        );
    }

    #[test]
    fn a_finding_says_which_message_says_each_of_its_sentences() {
        use lunarlight_said::Message;

        let ids = |finding: &Finding| {
            [
                finding.what_said().map(Said::id),
                finding.means_said().map(Said::id),
                finding.todo_said().map(Said::id),
            ]
        };
        let said = Finding::fail(
            Message::plain("acme.what", "what"),
            Message::plain("acme.means", "means"),
            Message::plain("acme.todo", "todo"),
        );
        assert_eq!(
            ids(&said),
            [Some("acme.what"), Some("acme.means"), Some("acme.todo")]
        );
        assert_eq!(ids(&Finding::fail("what", "means", "todo")), [None; 3]);
        assert_eq!(ids(&Finding::ok("what")), [None; 3]);
        assert_eq!(
            (said.what(), said.means(), said.todo()),
            ("what", Some("means"), Some("todo"))
        );
    }
}
