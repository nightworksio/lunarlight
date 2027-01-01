//! What a fake answers in turn.

use std::collections::VecDeque;

/// The answers a fake was given, each given once in order and the last again
/// for ever after, and how often one was asked for.
pub(crate) struct InTurn<T> {
    /// The answers not yet given, in order.
    next: VecDeque<T>,
    /// The answer given last, or the first where none was.
    last: T,
    asked: usize,
}

impl<T: Clone> InTurn<T> {
    /// What answers `first` first.
    pub(crate) fn of(first: T) -> Self {
        Self {
            next: VecDeque::from([first.clone()]),
            last: first,
            asked: 0,
        }
    }

    /// Takes `answer`, to give once those before it were.
    pub(crate) fn push(&mut self, answer: T) {
        self.next.push_back(answer);
    }

    /// How often one was asked for.
    pub(crate) const fn asked(&self) -> usize {
        self.asked
    }

    /// The next answer.
    pub(crate) fn next(&mut self) -> T {
        // No test asks `usize::MAX` times.
        self.asked = self.asked.saturating_add(1);
        if let Some(next) = self.next.pop_front() {
            self.last = next;
        }
        self.last.clone()
    }
}
