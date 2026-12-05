//! What one check found.

use std::fmt;

use lunarlight_secret::SecretText;
use serde::Serialize;

use crate::evidence::Evidence;
use crate::location::Location;
use crate::status::Status;

/// What one check found: how it came out, what was found, what that means
/// and what to do about it.
///
/// The three sentences are separate because their readers are. `what` is
/// the fact, and is all a reader who knows the system needs. `means` is the
/// consequence, for the reader who does not know why the fact matters.
/// `todo` is the repair, phrased as something to do. A doctor that folds
/// the three into one message leaves the reader to pull them apart again.
///
/// A finding that warns or fails cannot be made without all three
/// ([`warn`](Self::warn), [`fail`](Self::fail)): a problem that does not say
/// what to do is a dead end, and "the repair comes later" is how a doctor
/// turns into a list of complaints. A finding that holds or was skipped
/// needs only `what`, and may say more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(transform = crate::schema::every_key))]
pub struct Finding {
    /// How the check came out.
    status: Status,
    /// What was found, as a fact. Where the check was skipped, why.
    what: String,
    /// What that means for whoever runs the system. Null where the finding
    /// says nothing more than the fact; never null on `warn` or `fail`.
    means: Option<String>,
    /// What to do about it. Null where there is nothing to do; never null
    /// on `warn` or `fail`.
    todo: Option<String>,
    /// Where in a file the finding points. Null where it is about no file.
    location: Option<Location>,
    /// What the check saw that led to the finding, in the order it saw it.
    evidence: Vec<Evidence>,
}

impl Finding {
    /// What was checked holds, and `what` says what that was.
    #[must_use]
    pub fn ok(what: impl Into<String>) -> Self {
        Self::plain(Status::Ok, what)
    }

    /// The check did not run, and `what` says why, so a reader does not take
    /// its silence for a pass.
    #[must_use]
    pub fn skip(what: impl Into<String>) -> Self {
        Self::plain(Status::Skip, what)
    }

    /// It holds, at a cost or a risk worth knowing.
    #[must_use]
    pub fn warn(
        what: impl Into<String>,
        means: impl Into<String>,
        todo: impl Into<String>,
    ) -> Self {
        Self::plain(Status::Warn, what)
            .with_means(means)
            .with_todo(todo)
    }

    /// It does not hold, and something will not work until `todo` is done.
    #[must_use]
    pub fn fail(
        what: impl Into<String>,
        means: impl Into<String>,
        todo: impl Into<String>,
    ) -> Self {
        Self::plain(Status::Fail, what)
            .with_means(means)
            .with_todo(todo)
    }

    /// A finding that says only what was found, for the constructors that
    /// know the status and what else it needs.
    pub(crate) fn plain(status: Status, what: impl Into<String>) -> Self {
        Self {
            status,
            what: what.into(),
            means: None,
            todo: None,
            location: None,
            evidence: Vec::new(),
        }
    }

    /// The finding, saying also what it means. For a finding that holds or
    /// was skipped and has more to say than the fact.
    #[must_use]
    pub fn with_means(mut self, means: impl Into<String>) -> Self {
        self.means = Some(means.into());
        self
    }

    /// The finding, saying also what to do: what would let a skipped check
    /// run, for one.
    #[must_use]
    pub fn with_todo(mut self, todo: impl Into<String>) -> Self {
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
        &self.what
    }

    /// What that means, where the finding says.
    #[must_use]
    pub fn means(&self) -> Option<&str> {
        self.means.as_deref()
    }

    /// What to do about it, where the finding says.
    #[must_use]
    pub fn todo(&self) -> Option<&str> {
        self.todo.as_deref()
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
}
