//! What a run does before its pages: the steps of a sign-in, or of any
//! other thing a page wants done first.

use lunarlight_secret::Secret;

use crate::error::{Error, Reason};
use crate::plan::Address;

/// The most bytes of a step's selector.
pub const MOST_SELECTOR: usize = 1024;

/// The most steps a plan takes.
pub const MOST_STEPS: usize = 64;

/// One thing done in a tab before the pages are shot.
///
/// A step that names an element waits for it to be there and shown, within
/// the time a page has. The selector is CSS, and finds an element in an open
/// shadow root too.
///
/// `Debug` shows what is done and to what, and never the value of a field.
#[derive(Debug, Clone)]
pub struct Step(pub(crate) Done);

/// What a step does.
#[derive(Debug, Clone)]
pub(crate) enum Done {
    Go(Address),
    Fill(String, Secret<String>),
    Click(String),
    Wait(String),
    Address(Address),
}

/// `selector`, where it is one a step takes.
fn selector(selector: &str) -> Result<String, Error> {
    if selector.trim().is_empty() || selector.len() > MOST_SELECTOR {
        return Err(Error::new(Reason::BadSelector));
    }
    Ok(selector.to_owned())
}

/// `url`, where it is one a run takes.
fn address(url: &str) -> Result<Address, Error> {
    Address::read(url).ok_or_else(|| Error::new(Reason::BadUrl))
}

impl Step {
    /// The tab gone to `url`, and the page loaded as far as the plan waits
    /// for one.
    ///
    /// # Errors
    ///
    /// [`Reason::BadUrl`] for an address a plan does not take.
    pub fn go(url: &str) -> Result<Self, Error> {
        Ok(Self(Done::Go(address(url)?)))
    }

    /// The field `into` filled with `value`, in place of what is in it, as
    /// by somebody who types, on a page of the origin the steps last went to
    /// or waited to be at. A page that leads elsewhere to be signed in to is
    /// waited for there by [`wait_at`](Self::wait_at) first, and one that
    /// does so unasked is told nothing.
    /// Every value is held as a secret, a name or an
    /// address too, so that no plan has to tell which one is.
    ///
    /// # Errors
    ///
    /// [`Reason::BadSelector`] for a selector of nothing or one longer than
    /// [`MOST_SELECTOR`].
    pub fn fill(into: &str, value: Secret<String>) -> Result<Self, Error> {
        Ok(Self(Done::Fill(selector(into)?, value)))
    }

    /// The element `on` clicked, once it can be.
    ///
    /// # Errors
    ///
    /// Those of [`fill`](Self::fill).
    pub fn click(on: &str) -> Result<Self, Error> {
        Ok(Self(Done::Click(selector(on)?)))
    }

    /// The element `there` waited for, until it is there and shown.
    ///
    /// # Errors
    ///
    /// Those of [`fill`](Self::fill).
    pub fn wait_for(there: &str) -> Result<Self, Error> {
        Ok(Self(Done::Wait(selector(there)?)))
    }

    /// The tab waited for until it is at `url`, whatever its query and its
    /// fragment are.
    ///
    /// # Errors
    ///
    /// Those of [`go`](Self::go).
    pub fn wait_at(url: &str) -> Result<Self, Error> {
        Ok(Self(Done::Address(address(url)?)))
    }

    /// Its name, the same in every language: `go`, `fill`, `click`, `wait`
    /// or `address`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match &self.0 {
            Done::Go(_) => "go",
            Done::Fill(..) => "fill",
            Done::Click(_) => "click",
            Done::Wait(_) => "wait",
            Done::Address(_) => "address",
        }
    }

    /// Whether every field `steps` fill is on a host its value may go to: the
    /// one the tab was last sent to or waited for at. A value that is bound
    /// to its hosts is filled in nowhere else.
    pub(crate) fn directed(steps: &[Self]) -> bool {
        let mut at: Option<&Address> = None;
        steps.iter().all(|step| match &step.0 {
            Done::Go(url) | Done::Address(url) => {
                at = Some(url);
                true
            }
            Done::Fill(_, value) => {
                let (host, secure) = at.map_or((None, false), Address::reached);
                value.misdirected(host.as_deref(), secure).is_none()
            }
            Done::Click(_) | Done::Wait(_) => true,
        })
    }

    /// Where it leaves the tab, where it says so.
    pub(crate) const fn leads(&self) -> Option<&Address> {
        match &self.0 {
            Done::Go(url) | Done::Address(url) => Some(url),
            _ => None,
        }
    }

    /// Whether a run may end its steps with this one, and close the tab.
    pub(crate) const fn settles(&self) -> bool {
        matches!(self.0, Done::Go(_) | Done::Wait(_) | Done::Address(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_takes_a_selector_and_an_address_within_their_bounds() {
        let longest = "a".repeat(MOST_SELECTOR);
        assert!(Step::click(&longest).is_ok());
        for bad in ["", " \t", &format!("{longest}a")] {
            let value = Secret::new("v");
            for refused in [
                Step::click(bad),
                Step::wait_for(bad),
                Step::fill(bad, value),
            ] {
                assert_eq!(
                    refused.unwrap_err().reason(),
                    Reason::BadSelector,
                    "{bad:?}"
                );
            }
        }
        for refused in [Step::go("file:///a"), Step::wait_at("nowhere")] {
            assert_eq!(refused.unwrap_err().reason(), Reason::BadUrl);
        }
    }

    #[test]
    fn a_step_shows_no_value_and_no_query() {
        let steps = [
            Step::go("https://a.example/in?token=t-1").unwrap(),
            Step::fill("#word", Secret::new("hunter2")).unwrap(),
            Step::click("#go").unwrap(),
            Step::wait_for("h1").unwrap(),
            Step::wait_at("https://a.example/?token=t-1").unwrap(),
        ];
        let shown = format!("{steps:?}");
        assert!(!shown.contains("t-1"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(shown.contains("#word"), "{shown}");
        assert_eq!(
            steps.each_ref().map(Step::name),
            ["go", "fill", "click", "wait", "address"]
        );
        let settles = steps.each_ref().map(Step::settles);
        assert_eq!(settles, [true, false, false, true, true]);
    }
}
