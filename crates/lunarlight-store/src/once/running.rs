//! What one process knows of the work it does itself: which still runs, and which
//! broke off with nothing said of it.

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many attempts that broke off are known: each one past them is held as one of
/// another process is.
const MOST_BROKEN: usize = 1_024;

/// The attempts of a process, each by what it drew.
#[derive(Default)]
struct Attempts {
    running: BTreeSet<String>,
    broken: VecDeque<String>,
}

/// The attempts of a process, shared with each that runs.
#[derive(Clone, Default)]
pub(super) struct Runs(Arc<Mutex<Attempts>>);

impl Runs {
    /// What is known: a lock a panic let go of holds what is whole.
    fn attempts(&self) -> MutexGuard<'_, Attempts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `attempt`, which runs until what this answers is dropped.
    pub(super) fn begun(&self, attempt: &str) -> Run {
        self.attempts().running.insert(attempt.to_owned());
        Run {
            runs: self.clone(),
            attempt: attempt.to_owned(),
            over: AtomicBool::new(false),
        }
    }

    /// Whether `attempt` runs in this process.
    pub(super) fn runs(&self, attempt: &str) -> bool {
        self.attempts().running.contains(attempt)
    }

    /// Whether `attempt` ran in this process, and broke off.
    pub(super) fn broke(&self, attempt: &str) -> bool {
        self.attempts()
            .broken
            .iter()
            .any(|broken| broken == attempt)
    }
}

/// An attempt that runs: one dropped before it is over broke off.
pub(super) struct Run {
    runs: Runs,
    attempt: String,
    over: AtomicBool,
}

impl Run {
    /// Says that what became of it is being said, or that it was never one.
    pub(super) fn over(&self) {
        self.over.store(true, Ordering::SeqCst);
    }
}

/// Two are one where their attempt is.
impl PartialEq for Run {
    fn eq(&self, other: &Self) -> bool {
        self.attempt == other.attempt
    }
}

impl Eq for Run {}

impl Drop for Run {
    fn drop(&mut self) {
        let mut attempts = self.runs.attempts();
        attempts.running.remove(&self.attempt);
        if !self.over.load(Ordering::SeqCst) {
            attempts.broken.push_back(self.attempt.clone());
            if attempts.broken.len() > MOST_BROKEN {
                attempts.broken.pop_front();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_that_broke_off_are_known_and_no_more_of_them() {
        let runs = Runs::default();
        for attempt in 0..=MOST_BROKEN {
            drop(runs.begun(&attempt.to_string()));
        }
        assert!(!runs.broke("0"));
        assert!(runs.broke("1") && runs.broke(&MOST_BROKEN.to_string()));
        let ended = runs.begun("ended");
        assert!(runs.runs("ended"));
        ended.over();
        drop(ended);
        assert!(!runs.runs("ended") && !runs.broke("ended"));
    }

    #[test]
    fn two_runs_are_one_where_their_attempt_is() {
        let (here, there) = (Runs::default(), Runs::default());
        let run = here.begun("a");
        assert!(run == there.begun("a"));
        assert!(run != there.begun("b"));
    }
}
