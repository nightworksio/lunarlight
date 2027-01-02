//! The same problem, however many times it happened.
//!
//! Twenty requests failing for one reason is one thing wrong, and a screen
//! listing it twenty times reads as twenty: harder to act on, and frightening
//! in a way the situation does not warrant. So identical problems are folded
//! into one, and the count is kept rather than discarded: "this happened
//! twelve times" is information, and losing it would be the opposite mistake.

use std::collections::HashMap;

use lunarlight_said::Message;

use crate::code::Code;
use crate::messages;
use crate::problem::Problem;

/// One problem, with how many times it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeated {
    problem: Problem,
    times: usize,
}

impl Repeated {
    /// The problem, as it was first reported.
    #[must_use]
    pub const fn problem(&self) -> &Problem {
        &self.problem
    }

    /// How many times it happened. Always at least one.
    #[must_use]
    pub const fn times(&self) -> usize {
        self.times
    }

    /// How the count is said, a message, so that it is put into the language
    /// the problem beside it is read in; or nothing where there is nothing to
    /// say: once is just the problem, and "1 time" reads as a mistake in
    /// whatever shows it.
    ///
    /// ```
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 503, title: "Closed", docs: "Wait." },
    /// }
    /// use lunarlight_problem::{Problem, folded};
    ///
    /// let closed = Problem::new(ACME_E0001, "The warehouse is closed.", "Nothing ships.", "Wait.");
    /// let once = folded([closed.clone()]);
    /// assert_eq!(once[0].times_said(), None);
    /// let twice = folded([closed.clone(), closed]);
    /// let said = twice[0].times_said().expect("it came twice");
    /// assert_eq!(said.english(), "this happened 2 times");
    /// ```
    #[must_use]
    pub fn times_said(&self) -> Option<Message<'static>> {
        (self.times > 1).then(|| messages::folded_times(self.times))
    }
}

/// `problems` with each that is the same as one before it folded into that
/// one, which keeps its place and counts it.
///
/// The same is the same code and the same account of what happened. The same
/// code about two different things, two files or two services, is the same
/// *kind* of problem twice, and folding those would report one of them and
/// hide the other. What it means and what to do follow from what happened,
/// and the detail is for whoever runs the service, so neither of them makes
/// two problems different. The first of each is the one kept, as it was
/// reported.
#[must_use]
pub fn folded(problems: impl IntoIterator<Item = Problem>) -> Vec<Repeated> {
    let mut kept: Vec<Repeated> = Vec::new();
    let mut seen: HashMap<(Code, String), usize> = HashMap::new();
    for problem in problems {
        let key = (problem.code(), problem.what().to_owned());
        if let Some(already) = seen.get(&key).and_then(|at| kept.get_mut(*at)) {
            already.times = already.times.saturating_add(1);
        } else {
            seen.insert(key, kept.len());
            kept.push(Repeated { problem, times: 1 });
        }
    }
    kept
}

#[cfg(test)]
mod tests;
