//! What a run may spend in a unit the caller names.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What an [`Allowance`] counts, as a sentence names one of it and many.
///
/// The unit is the caller's: a run that pays a service by the token, by
/// the character of what it sends or by the request counts in that, and a
/// refusal names it, so whoever reads it knows which limit was met.
///
/// ```
/// use lunarlight_pace::Unit;
///
/// let credits = Unit::new("credit", "credits");
/// assert_eq!(credits.of(1), "credit");
/// assert_eq!(credits.of(2), "credits");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unit {
    one: &'static str,
    many: &'static str,
}

impl Unit {
    /// Requests sent.
    pub const REQUESTS: Self = Self::new("request", "requests");
    /// Bytes sent or read.
    pub const BYTES: Self = Self::new("byte", "bytes");
    /// The tokens a language model counts.
    pub const TOKENS: Self = Self::new("token", "tokens");
    /// Characters, counted as a [`Measure`](crate::Measure) the caller
    /// chooses counts them.
    pub const CHARACTERS: Self = Self::new("character", "characters");

    /// A unit named `one` where there is one of it and `many` otherwise.
    #[must_use]
    pub const fn new(one: &'static str, many: &'static str) -> Self {
        Self { one, many }
    }

    /// Its name where there is one of it.
    #[must_use]
    pub const fn one(self) -> &'static str {
        self.one
    }

    /// Its name where there are none or several.
    #[must_use]
    pub const fn many(self) -> &'static str {
        self.many
    }

    /// Its name beside `count`.
    #[must_use]
    pub const fn of(self, count: u64) -> &'static str {
        if count == 1 { self.one } else { self.many }
    }
}

/// What a run may spend in all, in a [`Unit`] the caller names, and what
/// it has spent.
///
/// A run that pays for what it asks reserves what a piece of work will
/// cost before it starts it, at an estimate, and settles the reservation
/// to what the work came to once the service has counted it. A piece of
/// work that the allowance cannot pay for is refused before it starts, as
/// an [`Overdrawn`], so a run stops at the number the caller chose rather
/// than at the bill.
///
/// What is reserved is held, so pieces of work that run at once cannot
/// together reserve more than is left. A reservation settled at more than
/// it held is counted at what it came to, past the allowance if need be:
/// the work was done, and the next reservation is refused. One dropped
/// without being settled or released counts at its estimate, because the
/// work it held for may have been done and paid for all the same.
///
/// It is shared by reference: a run's tasks each hold `&Allowance`, and
/// one allowance is spent across all of them.
///
/// ```
/// use lunarlight_pace::{Allowance, Unit};
///
/// let allowance = Allowance::new(Unit::TOKENS, 1_000);
/// let reserved = allowance.reserve(600).unwrap();
/// // Another 600 cannot be paid for while the first is out.
/// assert_eq!(allowance.reserve(600).unwrap_err().left(), 400);
/// // The service counted 450: the rest of the estimate is given back.
/// reserved.settle(450);
/// assert_eq!((allowance.spent(), allowance.left()), (450, 550));
/// ```
#[derive(Debug)]
pub struct Allowance {
    unit: Unit,
    most: u64,
    tally: Mutex<Tally>,
}

/// What an allowance has spent, and what its reservations hold.
#[derive(Debug, Default)]
struct Tally {
    spent: u64,
    held: u64,
}

impl Allowance {
    /// An allowance of `most` of `unit`, of which nothing is spent.
    #[must_use]
    pub const fn new(unit: Unit, most: u64) -> Self {
        Self {
            unit,
            most,
            tally: Mutex::new(Tally { spent: 0, held: 0 }),
        }
    }

    /// What it counts.
    #[must_use]
    pub const fn unit(&self) -> Unit {
        self.unit
    }

    /// The most it pays for.
    #[must_use]
    pub const fn most(&self) -> u64 {
        self.most
    }

    /// What it has spent: every reservation settled, at what it came to,
    /// every one dropped, at its estimate, and all it was told was spent.
    #[must_use]
    pub fn spent(&self) -> u64 {
        self.tally().spent
    }

    /// What the reservations that are out hold.
    #[must_use]
    pub fn held(&self) -> u64 {
        self.tally().held
    }

    /// What is left to reserve: none once what is spent and held reaches
    /// the most.
    #[must_use]
    pub fn left(&self) -> u64 {
        self.tally().left(self.most)
    }

    /// Holds `estimate` for a piece of work about to start, to be settled
    /// once it is done.
    ///
    /// # Errors
    ///
    /// [`Overdrawn`] where less than `estimate` is left: nothing is held,
    /// and the work is not to start.
    pub fn reserve(&self, estimate: u64) -> Result<Reserved<'_>, Overdrawn> {
        let mut tally = self.tally();
        let left = tally.left(self.most);
        if estimate > left {
            return Err(self.overdrawn(estimate, left));
        }
        tally.held = tally.held.saturating_add(estimate);
        Ok(Reserved {
            allowance: self,
            held: estimate,
            open: true,
        })
    }

    /// Spends `amount` at once, where that much is left: a reservation
    /// settled at what it held.
    ///
    /// # Errors
    ///
    /// [`Overdrawn`] where less than `amount` is left: nothing is spent.
    pub fn spend(&self, amount: u64) -> Result<(), Overdrawn> {
        self.reserve(amount).map(|reserved| reserved.settle(amount))
    }

    /// Counts `amount` as spent, whatever is left: what a piece of work
    /// that was not reserved for came to, as an answer read whole. The next
    /// reservation is refused where it went past the most.
    pub fn count(&self, amount: u64) {
        let mut tally = self.tally();
        tally.spent = tally.spent.saturating_add(amount);
    }

    /// The refusal of `asked` where `left` is left.
    const fn overdrawn(&self, asked: u64, left: u64) -> Overdrawn {
        Overdrawn {
            unit: self.unit,
            most: self.most,
            asked,
            left,
        }
    }

    /// Ends a reservation that held `held`, counting `spent` for it.
    fn close(&self, held: u64, spent: u64) {
        let mut tally = self.tally();
        tally.held = tally.held.saturating_sub(held);
        tally.spent = tally.spent.saturating_add(spent);
    }

    /// Nothing panics while it holds the tally, and a tally that was held
    /// by a thread that panicked elsewhere is still right.
    fn tally(&self) -> MutexGuard<'_, Tally> {
        self.tally.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Tally {
    /// What is left of `most` once what is spent and held is taken off.
    const fn left(&self, most: u64) -> u64 {
        most.saturating_sub(self.spent.saturating_add(self.held))
    }
}

/// What an [`Allowance`] holds for a piece of work under way.
///
/// Settled with what the work came to, released where it never started,
/// and counted at what it holds where it is dropped with neither.
#[derive(Debug)]
#[must_use = "a reservation dropped at once is spent at its estimate"]
pub struct Reserved<'a> {
    allowance: &'a Allowance,
    held: u64,
    open: bool,
}

impl Reserved<'_> {
    /// What it holds.
    #[must_use]
    pub const fn held(&self) -> u64 {
        self.held
    }

    /// Counts what the work came to, `actual`, in place of what was held,
    /// more or less than it.
    pub fn settle(mut self, actual: u64) {
        self.open = false;
        self.allowance.close(self.held, actual);
    }

    /// Gives what it holds back: the work never started, and cost nothing.
    pub fn release(mut self) {
        self.open = false;
        self.allowance.close(self.held, 0);
    }
}

impl Drop for Reserved<'_> {
    fn drop(&mut self) {
        if self.open {
            self.allowance.close(self.held, self.held);
        }
    }
}

/// An [`Allowance`] that cannot pay for what it was asked: what it counts,
/// the most it pays for, what was asked and what was left.
///
/// It says nothing of the work it refused, so it can be shown and logged
/// as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Overdrawn {
    unit: Unit,
    most: u64,
    asked: u64,
    left: u64,
}

impl Overdrawn {
    /// What the allowance counts.
    #[must_use]
    pub const fn unit(&self) -> Unit {
        self.unit
    }

    /// The most the allowance pays for.
    #[must_use]
    pub const fn most(&self) -> u64 {
        self.most
    }

    /// What was asked of it.
    #[must_use]
    pub const fn asked(&self) -> u64 {
        self.asked
    }

    /// What was left when it was asked.
    #[must_use]
    pub const fn left(&self) -> u64 {
        self.left
    }

    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "overdrawn"
    }
}

impl fmt::Display for Overdrawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            unit,
            most,
            asked,
            left,
        } = *self;
        write!(
            f,
            "the allowance of {most} {} cannot pay for {asked} more {}: {left} {} left",
            unit.of(most),
            unit.of(asked),
            if left == 1 { "is" } else { "are" },
        )
    }
}

impl std::error::Error for Overdrawn {}

#[cfg(test)]
mod tests;
