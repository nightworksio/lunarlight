//! Whose turn it is to work a value out: one reader's in a process, by a
//! lock, and one process's, by a lease in the store.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_clock::{Clock, Timer};
use lunarlight_lock::KeyGuard;
use lunarlight_rand::Random;
use lunarlight_store::{Held, Kv, Lease, Record, Taken};

use super::{Cache, Found, Judged, Step};
use crate::key::Key;

/// The part of a cache the leases are in.
pub(super) const TURN: &str = "turn";

/// The pauses between two looks at a value another process works out: short
/// at first, since most values take little, and never long.
const PAUSES: Backoff = Backoff::new(Duration::from_millis(50), Duration::from_secs(1));

/// The turn to work the value of one key out.
pub(super) struct Turn<'a> {
    /// The turn within the process, let go of as this is dropped.
    _own: KeyGuard<'a, Vec<String>>,
    /// The lease that is the turn among processes, where there is one: a
    /// store that fails, or a host with no randomness, gives none, and the
    /// value may then be worked out by several.
    held: Option<Held>,
}

impl<K: Kv, C: Clock, T: Timer, R: Random> Cache<K, C, T, R> {
    /// What a reader of `key` is to do, once the turn is its own where it is
    /// to work the value out.
    pub(super) async fn step<V: Record + Clone>(&self, key: &Key<V>) -> Step<'_, V> {
        match self.judged(self.find(&self.at(key)).await) {
            Judged::Fresh(value) => Step::Fresh(value),
            // One reader works it out again, and is the only one that waits.
            Judged::Stale(value, found) => match self.free_turn(key).await {
                Some(turn) => self.taken(key, found, turn).await,
                None => Step::Stale(value),
            },
            // A store that failed is not asked again: readers that each
            // waited for the one before would all wait for the store.
            Judged::Gone(found) if found.at.is_err() => Step::Work(Box::new(found), None),
            Judged::Gone(found) => self.in_line(key, found).await,
        }
    }

    /// The step of a reader that finds nothing to serve: it waits for its
    /// turn, looking whether the value is there before it takes one.
    async fn in_line<V: Record + Clone>(&self, key: &Key<V>, found: Found<V>) -> Step<'_, V> {
        // More keys than the lock keeps are being worked out: this one is
        // worked out without a turn, as a reader is never refused.
        let Ok(own) = self.turns.lock(self.at(key)).await else {
            return Step::Work(Box::new(found), None);
        };
        let mut found = match self.latest(key, found).await {
            Judged::Fresh(value) => return Step::Fresh(value),
            Judged::Stale(value, _) => return Step::Stale(value),
            Judged::Gone(found) => found,
        };
        let mut left = self.limits.longest_turn();
        let mut looks = 0_u32;
        while let Some((lease, holder)) = self.lease(key) {
            match lease.take(holder).await {
                Ok(Taken::Held(held)) => {
                    let held = Some(held);
                    return self.taken(key, found, Turn { _own: own, held }).await;
                }
                Ok(Taken::Busy { .. } | Taken::Lost) => {}
                Ok(Taken::Foreign) | Err(_) => break,
            }
            if left.is_zero() {
                break;
            }
            let pause = PAUSES.wait(looks, None).min(left);
            self.timer.sleep(pause).await;
            left = left.saturating_sub(pause);
            looks = looks.saturating_add(1);
            found = match self.latest(key, found).await {
                Judged::Fresh(value) => return Step::Fresh(value),
                Judged::Stale(value, _) => return Step::Stale(value),
                Judged::Gone(found) => found,
            };
        }
        let held = None;
        Step::Work(Box::new(found), Some(Turn { _own: own, held }))
    }

    /// The turn to work the value of `key` out where nobody has it, waiting
    /// for nobody.
    pub(super) async fn free_turn<V>(&self, key: &Key<V>) -> Option<Turn<'_>> {
        let own = self.turns.try_lock(self.at(key)).ok()??;
        let held = match self.lease(key) {
            None => None,
            Some((lease, holder)) => match lease.take(holder).await {
                Ok(Taken::Held(held)) => Some(held),
                Ok(Taken::Foreign) => None,
                Ok(Taken::Busy { .. } | Taken::Lost) | Err(_) => return None,
            },
        };
        Some(Turn { _own: own, held })
    }

    /// The step of a reader that has just taken `turn`: whoever had it
    /// before may have kept the value since `found` was found.
    pub(super) async fn taken<'a, V: Record + Clone>(
        &'a self,
        key: &Key<V>,
        found: Found<V>,
        turn: Turn<'a>,
    ) -> Step<'a, V> {
        match self.latest(key, found).await {
            Judged::Fresh(value) => {
                self.over(key, Some(turn)).await;
                Step::Fresh(value)
            }
            Judged::Stale(_, found) | Judged::Gone(found) => {
                Step::Work(Box::new(found), Some(turn))
            }
        }
    }

    /// What the store holds at `key` now, or `found`, what it held before,
    /// where it does not say.
    async fn latest<V: Record + Clone>(&self, key: &Key<V>, found: Found<V>) -> Judged<V> {
        let latest = self.find(&self.at(key)).await;
        self.judged(if latest.at.is_err() { found } else { latest })
    }

    /// Lets `turn` go, the lease first, so the next reader of this process
    /// finds it free. A lease that could not be released ends with its time.
    pub(super) async fn over<V>(&self, key: &Key<V>, turn: Option<Turn<'_>>) {
        if let Some(Turn {
            held: Some(held), ..
        }) = turn
            && let Some((lease, _)) = self.lease(key)
        {
            let _ = lease.release(held).await;
        }
    }

    /// The lease that is the turn of `key` among processes, and what this
    /// one takes it as. There is none where a turn lasts no time.
    fn lease<V>(&self, key: &Key<V>) -> Option<(Lease<&K, &C>, &str)> {
        let holder = self.holder.as_deref()?;
        let at = key.within(&self.kv, &self.prefix, TURN);
        let lease = Lease::new(&self.kv, &self.clock, at, self.limits.longest_turn()).ok()?;
        Some((lease, holder))
    }
}
