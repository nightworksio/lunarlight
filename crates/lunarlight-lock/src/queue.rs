//! The line the waits for a turn stand in, and how many hold one.
//!
//! One line serves [`Line`](crate::Line), [`Lock`](crate::Lock) and each
//! key of [`Keyed`](crate::Keyed), so all three are fair and safe to cancel
//! by the same few steps. Nothing here waits or locks: each step is taken
//! while the line's owner holds it locked, and hands back the wakers that
//! step took out of the line or means to wake. Its caller wakes and drops
//! them once the line is no longer locked, because a waker runs code of
//! its executor's, which may well come back to the same line.

use std::collections::VecDeque;
use std::task::Waker;

/// A wait standing in line.
#[derive(Debug)]
struct Waiter {
    /// What its wait knows it by.
    ticket: u64,
    /// What the wait was last polled with.
    waker: Waker,
}

/// The wakers a step took out of a line or means to wake, for its caller
/// to deal with once the line is no longer locked.
#[derive(Debug, Default)]
#[must_use = "a wait that is not woken waits for ever"]
pub(crate) struct After {
    /// What wakes the head of the line, where the step left room for it.
    next: Option<Waker>,
    /// A waker that left the line, which is dropped and not woken.
    spent: Option<Waker>,
}

impl After {
    /// Wakes the head of the line where there is room for it, and drops
    /// the waker that left the line.
    pub(crate) fn settle(self) {
        if let Some(next) = self.next {
            next.wake();
        }
        drop(self.spent);
    }
}

/// The waits for a turn, in the order they came, and how many hold one.
#[derive(Debug)]
pub(crate) struct Queue {
    /// How many may hold a turn at once.
    most: usize,
    /// How many hold one.
    holders: usize,
    /// The ticket the next wait to stand in line is known by.
    drawn: u64,
    waiting: VecDeque<Waiter>,
}

impl Queue {
    /// A line nobody stands in, for `most` turns at once, none of them
    /// held.
    pub(crate) const fn new(most: usize) -> Self {
        Self {
            most,
            holders: 0,
            drawn: 0,
            waiting: VecDeque::new(),
        }
    }

    /// A line for one turn at a time, as a lock's is.
    pub(crate) const fn single() -> Self {
        Self::new(1)
    }

    /// How many hold a turn.
    pub(crate) const fn holders(&self) -> usize {
        self.holders
    }

    /// How many wait for one.
    pub(crate) fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Whether nobody holds a turn and nobody waits for one.
    pub(crate) fn idle(&self) -> bool {
        self.holders == 0 && self.waiting.is_empty()
    }

    /// Takes a turn where there is room and nobody waits, and says whether
    /// it did: a newcomer goes ahead of nobody.
    pub(crate) fn take(&mut self) -> bool {
        let taken = self.waiting.is_empty() && self.room();
        if taken {
            self.hold();
        }
        taken
    }

    /// One poll of a wait: takes a turn as a newcomer may, stands at the
    /// back of the line where it may not, and from then on takes one once
    /// it is the head of the line and there is room. `ticket` is the
    /// wait's own note of where it stands: nothing before it asks and once
    /// it holds a turn, its ticket in between. Answers whether the wait
    /// holds a turn.
    pub(crate) fn ask(&mut self, ticket: &mut Option<u64>, waker: &Waker) -> (bool, After) {
        match *ticket {
            None if self.take() => (true, After::default()),
            None => {
                *ticket = Some(self.join(waker.clone()));
                (false, After::default())
            }
            Some(place) if self.heads(place) && self.room() => {
                let spent = self.waiting.pop_front().map(|head| head.waker);
                self.hold();
                // The wait forgets its ticket as it becomes a holder, so
                // dropping it afterwards gives nothing up.
                *ticket = None;
                // Room left over is the next one's to take.
                let next = self.next();
                (true, After { next, spent })
            }
            Some(place) => {
                let spent = self.rewake(place, waker.clone());
                (false, After { next: None, spent })
            }
        }
    }

    /// Lets go of a turn, and answers what wakes the head of the line.
    pub(crate) fn pass(&mut self) -> After {
        self.holders = self.holders.saturating_sub(1);
        After {
            next: self.next(),
            spent: None,
        }
    }

    /// Gives up the wait known by `ticket`: it leaves the line, the others
    /// keeping their order, and the head of the line is woken where there
    /// is room, as the wait that left may have been the one woken for it.
    pub(crate) fn leave(&mut self, ticket: u64) -> After {
        let place = self
            .waiting
            .iter()
            .position(|waiter| waiter.ticket == ticket);
        let spent = place
            .and_then(|place| self.waiting.remove(place))
            .map(|waiter| waiter.waker);
        After {
            next: self.next(),
            spent,
        }
    }

    /// Whether a turn is to be had.
    const fn room(&self) -> bool {
        self.holders < self.most
    }

    /// One more holds a turn. No more hold one than `most`, so the count
    /// cannot pass it.
    const fn hold(&mut self) {
        self.holders = self.holders.saturating_add(1);
    }

    /// Whether the wait known by `ticket` is the head of the line.
    fn heads(&self, ticket: u64) -> bool {
        self.waiting
            .front()
            .is_some_and(|head| head.ticket == ticket)
    }

    /// What wakes the head of the line, where there is room for it.
    fn next(&self) -> Option<Waker> {
        self.waiting
            .front()
            .filter(|_| self.room())
            .map(|head| head.waker.clone())
    }

    /// Stands at the back of the line with `waker`, and answers the ticket
    /// to ask by.
    fn join(&mut self, waker: Waker) -> u64 {
        let ticket = self.drawn;
        // A ticket tells apart the waits of one line at one time. Wrapping
        // would hand one out again only after 2^64 waits had stood in line
        // while a single one of them still did.
        self.drawn = ticket.wrapping_add(1);
        self.waiting.push_back(Waiter { ticket, waker });
        ticket
    }

    /// Puts `waker` in the place of the one the wait known by `ticket`
    /// stands in line with, and answers the one it replaced.
    fn rewake(&mut self, ticket: u64, waker: Waker) -> Option<Waker> {
        let waiter = self
            .waiting
            .iter_mut()
            .find(|waiter| waiter.ticket == ticket)?;
        Some(std::mem::replace(&mut waiter.waker, waker))
    }
}

#[cfg(test)]
mod tests;
