//! A gate that lets so many through at once, the rest waiting their turn
//! in the order they came.
//!
//! Written here rather than taken from a crate, because the ones there are
//! belong to a runtime or bring their own notification machinery, and this
//! needs a lock, a queue and the waker of each that waits. It is public, so
//! that a crate that must not hold a runtime takes its turns through this
//! one rather than writing another.

use std::collections::VecDeque;
use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// A gate that lets so many through at once, the rest waiting their turn
/// in the order they came: with room for one, a lock held across an
/// `await`, which needs no runtime.
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use lunarlight_pace::Gate;
///
/// # lunarlight_testkit::FakeTimer::default().ran(async {
/// let gate = Gate::new(NonZeroUsize::MIN);
/// let inside = gate.enter().await;
/// // What enters next waits until `inside` is dropped.
/// drop(inside);
/// let _again = gate.enter().await;
/// # }).unwrap();
/// ```
#[derive(Debug)]
pub struct Gate {
    most: usize,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    /// How many are inside.
    inside: usize,
    /// The ticket the next to wait is given.
    next: u64,
    /// Those that wait, first come first, each with what wakes it.
    waiting: VecDeque<(u64, Waker)>,
}

impl State {
    /// What wakes the first that waits, where there is room for it.
    fn first(&self, most: usize) -> Option<Waker> {
        (self.inside < most)
            .then(|| self.waiting.front().map(|(_, waker)| waker.clone()))
            .flatten()
    }
}

impl Gate {
    /// A gate that lets `most` through at once.
    #[must_use]
    pub fn new(most: NonZeroUsize) -> Self {
        Self {
            most: most.get(),
            state: Mutex::new(State::default()),
        }
    }

    /// Waits for room, and holds it until what this answers is dropped.
    pub const fn enter(&self) -> Entering<'_> {
        Entering {
            gate: self,
            ticket: None,
        }
    }

    /// Nothing panics while it holds the state, and a state that was held
    /// by a thread that panicked elsewhere is still right.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many are inside.
    #[cfg(test)]
    pub(crate) fn inside(&self) -> usize {
        self.state().inside
    }

    /// How many wait.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.state().waiting.len()
    }
}

/// Waiting for room at a gate. Dropped while it waits, it gives its place
/// in the queue up, and wakes the next where there is room for it.
#[derive(Debug)]
#[must_use = "a gate is entered only once what enter answers is awaited"]
pub struct Entering<'g> {
    gate: &'g Gate,
    ticket: Option<u64>,
}

impl<'g> Future for Entering<'g> {
    type Output = Inside<'g>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Inside<'g>> {
        let gate = self.gate;
        let mut state = gate.state();
        let Some(ticket) = self.ticket else {
            // A newcomer goes ahead of nobody: only where nobody waits may it
            // go in at once.
            if state.waiting.is_empty() && state.inside < gate.most {
                state.inside = state.inside.saturating_add(1);
                return Poll::Ready(Inside { gate });
            }
            let ticket = state.next;
            state.next = state.next.wrapping_add(1);
            state.waiting.push_back((ticket, context.waker().clone()));
            self.ticket = Some(ticket);
            return Poll::Pending;
        };
        let first = state
            .waiting
            .front()
            .is_some_and(|(held, _)| *held == ticket);
        if first && state.inside < gate.most {
            state.waiting.pop_front();
            state.inside = state.inside.saturating_add(1);
            self.ticket = None;
            // Room left over is the next one's to take.
            let next = state.first(gate.most);
            drop(state);
            next.iter().for_each(Waker::wake_by_ref);
            return Poll::Ready(Inside { gate });
        }
        if let Some((_, waker)) = state.waiting.iter_mut().find(|(held, _)| *held == ticket) {
            waker.clone_from(context.waker());
        }
        Poll::Pending
    }
}

impl Drop for Entering<'_> {
    fn drop(&mut self) {
        let Some(ticket) = self.ticket else {
            return;
        };
        let mut state = self.gate.state();
        state.waiting.retain(|(held, _)| *held != ticket);
        let next = state.first(self.gate.most);
        drop(state);
        next.iter().for_each(Waker::wake_by_ref);
    }
}

/// Room held at a gate, given back when it is dropped.
#[derive(Debug)]
#[must_use = "the room is given back as soon as it is dropped"]
pub struct Inside<'g> {
    gate: &'g Gate,
}

impl Drop for Inside<'_> {
    fn drop(&mut self) {
        let mut state = self.gate.state();
        state.inside = state.inside.saturating_sub(1);
        let next = state.first(self.gate.most);
        drop(state);
        next.iter().for_each(Waker::wake_by_ref);
    }
}

#[cfg(test)]
mod tests;
