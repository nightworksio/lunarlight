//! A client whose requests keep a rate and a budget.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::Rate;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, HttpError, Request, Response, UnansweredKind};

use crate::budget::{Budget, Spent};

/// Any [`Http`], sending no faster than a [`Rate`] and no more than a
/// [`Budget`].
///
/// It stands in front of the client and is one itself, so whatever takes
/// an [`Http`] takes it, and it takes any [`Http`], the egress policy
/// among them. The time is read through a [`Clock`] and waited through a
/// [`Timer`], so it runs wherever the application has those two, and a
/// test drives it on fake time without waiting.
///
/// A request past the budget is not sent. It is an [`HttpError`] of kind
/// [`Refused`](UnansweredKind::Refused), whose reason names the limit and
/// nothing of the request; [`spent`](Self::spent) says which limit, as a
/// [`Spent`]. A request no client sends, as [`Request::unsendable`] names
/// it, is refused as every client refuses it, before it takes a turn or
/// counts against the budget.
///
/// Requests take their turns in the order they came: each is given its
/// turn when it arrives, and waits for it. A request that is given up
/// while it waits, its future dropped before it is sent, is not counted,
/// and its turn is given back where no request has taken one after it,
/// and otherwise left empty, so the rate is never passed. It never went
/// out, and spends nothing a service could have seen; one that went out
/// and was never answered may have been acted on, and is counted.
#[derive(Debug)]
pub struct Pace<H, C, T> {
    client: H,
    clock: C,
    timer: T,
    rate: Rate,
    budget: Budget,
    ledger: Mutex<Ledger>,
}

/// What a pace has let through, and when the next request's turn is.
#[derive(Debug)]
struct Ledger {
    /// The clock's last answer, which the next is measured from.
    seen: Option<Timestamp>,
    /// How much time has passed since the first request, counted forward
    /// only. A wall clock is set by its host, and a host steps it back: a
    /// step back counts as no time, so it cannot hold a run up for as long
    /// as the step was.
    passed: Duration,
    /// When, on that count, the next request's turn is if the bucket held
    /// one request. The bucket's level is how far this is ahead of
    /// `passed`: written as a time, it needs no refilling.
    due: Duration,
    /// How many requests were let through.
    sent: u64,
    /// How many bytes of answers' bodies were read.
    read: u64,
}

impl Ledger {
    const NEW: Self = Self {
        seen: None,
        passed: Duration::ZERO,
        due: Duration::ZERO,
        sent: 0,
        read: 0,
    };

    /// Gives a request arriving `now` its turn, and says how long it waits
    /// for it.
    fn turn(&mut self, now: Timestamp, rate: Rate) -> Duration {
        let step = self.seen.map_or(Duration::ZERO, |seen| {
            Duration::try_from(now.duration_since(seen)).unwrap_or(Duration::ZERO)
        });
        self.seen = Some(now);
        self.passed = self.passed.saturating_add(step);
        // The turn it would have if the bucket held one request: the next
        // free one, or now where the bucket filled up while nobody asked.
        // A fuller bucket lets it go ahead of that by what it holds more.
        let turn = self.due.max(self.passed);
        self.due = turn.saturating_add(rate.every);
        turn.saturating_sub(rate.ahead())
            .saturating_sub(self.passed)
    }
}

impl<H, C, T> Pace<H, C, T> {
    /// `client`, held to `rate` and `budget`, reading the time from `clock`
    /// and waiting through `timer`.
    ///
    /// The budget is this pace's own, and it is spent for as long as the
    /// pace lives: one pace is one run.
    #[must_use]
    pub const fn new(client: H, clock: C, timer: T, rate: Rate, budget: Budget) -> Self {
        Self {
            client,
            clock,
            timer,
            rate,
            budget,
            ledger: Mutex::new(Ledger::NEW),
        }
    }

    /// How many requests were let through, answered or not.
    #[must_use]
    pub fn sent(&self) -> u64 {
        self.ledger().sent
    }

    /// How many bytes of answers' bodies were read.
    #[must_use]
    pub fn read(&self) -> u64 {
        self.ledger().read
    }

    /// The limit of the budget that is reached, if one is: the next request
    /// is refused for it.
    #[must_use]
    pub fn spent(&self) -> Option<Spent> {
        let ledger = self.ledger();
        self.budget.spent(ledger.sent, ledger.read)
    }

    /// Nothing panics while it holds the ledger, and a ledger that was held
    /// by a thread that panicked elsewhere is still right.
    fn ledger(&self) -> MutexGuard<'_, Ledger> {
        self.ledger.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<H, C: Clock, T> Pace<H, C, T> {
    /// Lets a request through and says how long it waits for its turn,
    /// with its place in the ledger until it is sent, or says which limit
    /// it is refused for.
    ///
    /// The clock is read before the ledger is held, so that a slow clock
    /// holds up no other request. Two answers taken out of order then read
    /// as a step back, which counts as no time.
    fn admit(&self) -> Result<(Duration, Waiting<'_, H, C, T>), Spent> {
        let now = self.clock.now();
        let mut ledger = self.ledger();
        if let Some(spent) = self.budget.spent(ledger.sent, ledger.read) {
            return Err(spent);
        }
        ledger.sent = ledger.sent.saturating_add(1);
        let wait = ledger.turn(now, self.rate);
        let waiting = Waiting {
            pace: self,
            due: ledger.due,
            waiting: true,
        };
        Ok((wait, waiting))
    }
}

/// A request that has its turn and its count, and is not sent yet.
///
/// Let go of before it is sent, as a request given up while it waits for
/// its turn is, it gives back its count, and its turn where no request has
/// taken one after it: the next request then goes when this one would
/// have. A turn a later request waits behind is left empty, so the rate is
/// never passed.
struct Waiting<'p, H, C, T> {
    pace: &'p Pace<H, C, T>,
    /// When the next turn is once this one is taken, which it still is
    /// where no request has taken a turn after it.
    due: Duration,
    /// Whether it is still to be sent.
    waiting: bool,
}

impl<H, C, T> Waiting<'_, H, C, T> {
    /// The request goes out, and keeps its count and its turn.
    fn sent(mut self) {
        self.waiting = false;
    }
}

impl<H, C, T> Drop for Waiting<'_, H, C, T> {
    fn drop(&mut self) {
        if !self.waiting {
            return;
        }
        let mut ledger = self.pace.ledger();
        ledger.sent = ledger.sent.saturating_sub(1);
        if ledger.due == self.due {
            ledger.due = self.due.saturating_sub(self.pace.rate.every);
        }
    }
}

impl<H: Http, C: Clock, T: Timer> Http for Pace<H, C, T> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let (wait, waiting) = self
            .admit()
            .map_err(|spent| HttpError::new(UnansweredKind::Refused, &request.url, spent))?;
        if !wait.is_zero() {
            self.timer.sleep(wait).await;
        }
        waiting.sent();
        let response = self.client.send(request).await?;
        let read = response.body.as_ref().map_or(0, Vec::len);
        let mut ledger = self.ledger();
        ledger.read = ledger
            .read
            .saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        drop(ledger);
        Ok(response)
    }
}

#[cfg(test)]
mod tests;
