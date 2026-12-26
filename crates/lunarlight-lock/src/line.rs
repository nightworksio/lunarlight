//! A line that lets so many hold a turn at once, the rest waiting for one
//! in the order they came.

use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use crate::queue::Queue;

/// A line that lets so many hold a turn at once, the rest waiting for one
/// in the order they came: what a lock is with one turn, and what holds
/// work to so many at once with more.
///
/// It holds no value. [`Lock`](crate::Lock) is a line of one turn beside
/// the value it guards, and a caller that counts something else, such as
/// the requests under way, builds on this.
///
/// A holder that lets go wakes the head of the line, which takes the turn
/// when it is next polled. Nobody else may: a newcomer takes a turn only
/// where nobody waits, so no wait is overtaken. Where the head takes a
/// turn and room is left, it wakes the one behind it.
///
/// ```
/// use std::future::Future;
/// use std::num::NonZeroUsize;
/// use std::pin::pin;
/// use std::task::{Context, Waker};
///
/// use lunarlight_lock::Line;
///
/// let line = Line::new(NonZeroUsize::MIN);
/// let mut context = Context::from_waker(Waker::noop());
///
/// let held = line.try_enter();
/// assert!(held.is_some());
/// let mut next = pin!(line.enter());
/// assert!(next.as_mut().poll(&mut context).is_pending());
/// assert_eq!((line.holders(), line.waiting()), (1, 1));
///
/// drop(held);
/// assert!(next.as_mut().poll(&mut context).is_ready());
/// ```
#[derive(Debug)]
pub struct Line {
    queue: Mutex<Queue>,
}

impl Line {
    /// A line that lets `most` hold a turn at once, nobody holding one.
    #[must_use]
    pub const fn new(most: NonZeroUsize) -> Self {
        Self {
            queue: Mutex::new(Queue::new(most.get())),
        }
    }

    /// Waits for a turn, behind every wait that was polled before this
    /// one, and holds it until what this answers is dropped.
    ///
    /// Nothing is asked for until the wait is polled.
    pub const fn enter(&self) -> Entering<'_> {
        Entering {
            line: self,
            ticket: None,
        }
    }

    /// Takes a turn where there is room and nobody waits, and answers
    /// nothing otherwise: it never waits, and never goes before a wait.
    #[must_use]
    pub fn try_enter(&self) -> Option<Turn<'_>> {
        let taken = self.queued(Queue::take);
        if taken {
            Some(Turn { line: self })
        } else {
            None
        }
    }

    /// How many hold a turn.
    #[must_use]
    pub fn holders(&self) -> usize {
        self.state().holders()
    }

    /// How many wait for one.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.state().waiting()
    }

    /// What `act` answers of the line, which is locked for `act` alone:
    /// whatever it hands back is woken or dropped by the caller, when the
    /// line is no longer locked.
    fn queued<R>(&self, act: impl FnOnce(&mut Queue) -> R) -> R {
        let mut queue = self.state();
        act(&mut queue)
    }

    /// The line, locked. Each step leaves it whole before anything that
    /// may panic, so a line that was locked by a thread that panicked is
    /// read as it is.
    fn state(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Waiting for a turn at a [`Line`]. Dropped while it waits, it gives its
/// place up, and the head of the line is woken where there is room: the
/// wait that left may have been the one woken for it.
#[derive(Debug)]
#[must_use = "a turn is taken only once what enter answers is awaited"]
pub struct Entering<'a> {
    line: &'a Line,
    /// Where it stands: nothing before it is polled and once it holds a
    /// turn, its ticket in the line in between.
    ticket: Option<u64>,
}

impl<'a> Future for Entering<'a> {
    type Output = Turn<'a>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let wait = self.get_mut();
        let (taken, after) = wait
            .line
            .queued(|queue| queue.ask(&mut wait.ticket, context.waker()));
        after.settle();
        if taken {
            Poll::Ready(Turn { line: wait.line })
        } else {
            Poll::Pending
        }
    }
}

impl Drop for Entering<'_> {
    fn drop(&mut self) {
        if let Some(ticket) = self.ticket {
            self.line.queued(|queue| queue.leave(ticket)).settle();
        }
    }
}

/// A turn held at a [`Line`], let go of when it is dropped: the head of
/// the line is woken.
#[derive(Debug)]
#[must_use = "the turn is let go of as soon as it is dropped"]
pub struct Turn<'a> {
    line: &'a Line,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.line.queued(Queue::pass).settle();
    }
}

#[cfg(test)]
mod tests;
