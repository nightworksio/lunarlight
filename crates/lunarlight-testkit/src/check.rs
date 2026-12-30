//! A fake of `lunarlight-doctor`'s `Check`: one that answers the finding it
//! is made with, or one that never answers, and counts how often it was
//! asked.

use std::future::{Future, pending};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_doctor::{Check, Finding};

/// A check that answers the finding it was made with, or never answers,
/// and counts how often it was asked.
///
/// A doctor's own tests, and those of whatever runs checks through what it
/// builds of them, such as an application's health routes, hand it to a
/// report and read what the report made of it.
///
/// ```
/// use lunarlight_doctor::{Finding, Report};
/// use lunarlight_testkit::{FakeCheck, answered};
///
/// let cache = FakeCheck::new("cache", "The cache", Finding::ok("It answers."));
/// let report = answered(Report::run("doctor", &[&cache]))?;
/// assert_eq!(report.checks().len(), 1);
/// assert_eq!(cache.asked(), 1);
/// # Ok::<(), lunarlight_testkit::StillWaiting>(())
/// ```
pub struct FakeCheck {
    id: &'static str,
    title: &'static str,
    /// What it answers, or nothing where it never answers.
    finding: Option<Finding>,
    asked: Arc<AtomicUsize>,
}

impl FakeCheck {
    /// The check `id`, titled `title`, which finds `finding`.
    #[must_use]
    pub fn new(id: &'static str, title: &'static str, finding: Finding) -> Self {
        Self {
            id,
            title,
            finding: Some(finding),
            asked: Arc::default(),
        }
    }

    /// The check `never`, titled `What never answers`, which never answers:
    /// what a caller's wait for a check is tested against.
    #[must_use]
    pub fn never() -> Self {
        Self {
            id: "never",
            title: "What never answers",
            finding: None,
            asked: Arc::default(),
        }
    }

    /// How often it was asked.
    #[must_use]
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    /// What counts how often it was asked, for a test that hands the check
    /// over and reads the count after.
    #[must_use]
    pub fn counter(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.asked)
    }
}

impl Check for FakeCheck {
    fn id(&self) -> &str {
        self.id
    }

    fn title(&self) -> &str {
        self.title
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let finding = self.finding.clone();
        async move {
            match finding {
                Some(finding) => finding,
                None => pending().await,
            }
        }
    }
}

#[cfg(test)]
mod tests;
