//! A mark for each message whose work was done, so that a host that may
//! deliver a message twice has it done once.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_store::{Kv, StoreError};

use crate::consumer::Delivery;
use crate::name::{MessageId, QueueName};
use crate::queues::{Queues, Unconsumed};
use crate::table::millis;
use crate::tries::{Failure, Verdict};

/// The first line of every mark's value, which tells a mark from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-queue-done 1";

/// The part of the key the marks are found by their day under, beside the
/// queues' own marks. It holds a space, which no queue's name does, so it
/// is no queue's.
const BY_DAY: &str = "marks by day";

/// A day, in milliseconds.
const DAY: i64 = 86_400_000;

/// The day `millisecond` falls on, counted from the epoch.
fn day_of(millisecond: i64) -> i64 {
    millisecond.checked_div_euclid(DAY).unwrap_or_default()
}

/// The marks of the messages whose work was done, each at a key of a
/// prefix, the queue's name and the message's id, in a store's [`Kv`].
///
/// A host's queue delivers a message at least once: Workers Queues and
/// SQS each deliver one again where they cannot tell it was done, and a
/// message sent twice under one id is two messages to them. Through
/// [`deliver`](Self::deliver), a message whose mark is there is done
/// already and reaches no handler, and one whose work is done is marked.
///
/// A mark is written once the work is done, never before: one written
/// first would have a message whose try failed taken for done. So two
/// deliveries of one message at the same moment, before either is marked,
/// are both handled, which is what a host's queue does anyway; work that
/// must not be done twice even then is keyed by the message's id where it
/// is kept.
///
/// Each mark holds the instant it was written, by its [`Clock`], and
/// [`forget`](Self::forget) lets go of those older than a host's queue
/// would deliver a message again after. So that it never reads every mark
/// of a busy queue at once, which `Kv::list` would hold in memory whole,
/// each mark is also listed under the day it was written, and `forget`
/// lists a day of them at a time.
pub struct Once<K, C> {
    kv: K,
    clock: C,
    prefix: Vec<String>,
}

/// Neither the store nor the clock is shown, and nor is the prefix.
impl<K, C> fmt::Debug for Once<K, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once").finish_non_exhaustive()
    }
}

/// The value of a mark written at `millisecond`.
fn written(millisecond: i64) -> Vec<u8> {
    format!("{MARK}\n{millisecond}").into_bytes()
}

/// The instant a mark's `value` holds, or `None` where it is no mark.
fn instant(value: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(value).ok()?;
    text.strip_prefix(MARK)?.strip_prefix('\n')?.parse().ok()
}

impl<K: Kv, C: Clock> Once<K, C> {
    /// The marks kept under `prefix` of `kv`, each holding the instant
    /// `clock` answers when it is written.
    #[must_use]
    pub const fn new(kv: K, clock: C, prefix: Vec<String>) -> Self {
        Self { kv, clock, prefix }
    }

    /// The key of the mark of `id` in `queue`.
    fn key(&self, queue: &QueueName, id: &str) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.push(queue.as_str().to_owned());
        key.push(id.to_owned());
        key
    }

    /// The key under which `queue`'s marks are found by their day, which
    /// holds the first day not yet let go of.
    fn by_day(&self, queue: &QueueName) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.push(BY_DAY.to_owned());
        key.push(queue.as_str().to_owned());
        key
    }

    /// The key under which the marks of `queue` written on `day` are
    /// listed, each by its message's id.
    fn on(&self, queue: &QueueName, day: i64) -> Vec<String> {
        let mut key = self.by_day(queue);
        key.push(day.to_string());
        key
    }

    /// Whether the work of `id` in `queue` was done: a mark is at its key.
    /// A value there that is no mark is not this one's, and says nothing.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn done(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let kept = self.kv.get(&self.key(queue, id.as_str())).await?;
        let marked = kept.and_then(|stamped| instant(&stamped.value));
        Ok(marked.is_some())
    }

    /// Marks the work of `id` in `queue` done, and answers whether it was
    /// not before.
    ///
    /// The mark is listed under its day first, and written after, so that
    /// no mark is kept that [`forget`](Self::forget) cannot find; a listing
    /// whose mark was not written is let go of with the day.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn mark(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let now = self.clock.now().as_millisecond();
        let day = day_of(now);
        let mut listed = self.on(queue, day);
        listed.push(id.as_str().to_owned());
        let _listed = self.kv.set_if(&listed, Vec::new(), None).await?;
        // The first day of the queue's marks, where none is kept yet.
        let first = day.to_string().into_bytes();
        let _first = self.kv.set_if(&self.by_day(queue), first, None).await?;
        let key = self.key(queue, id.as_str());
        let set = self.kv.set_if(&key, written(now), None).await?;
        Ok(set.is_some())
    }

    /// What comes of `delivery`, from the queue `queue`, as `queues` says,
    /// once: a message marked done is done and reaches no handler, and one
    /// whose work is done is marked.
    ///
    /// A store that cannot say whether the message was done is a failure
    /// that may pass, decided by the queue's tries as a handler's is: the
    /// message is not handled while that cannot be told. A store that
    /// cannot keep the mark of work that was done leaves the message done
    /// all the same: it is delivered again only where the host's queue
    /// would deliver it again anyway.
    ///
    /// # Errors
    ///
    /// [`Unconsumed`] where `queue` has no consumer in `queues`.
    pub async fn deliver(
        &self,
        queues: &Queues,
        queue: &QueueName,
        delivery: Delivery,
    ) -> Result<Verdict, Unconsumed> {
        let tries = queues.tries(queue).ok_or_else(|| Unconsumed::of(queue))?;
        let id = delivery.id().clone();
        let attempt = delivery.attempt();
        match self.done(queue, &id).await {
            Ok(true) => return Ok(Verdict::Done),
            Ok(false) => {}
            Err(error) => {
                let unknown = format!("whether it was done is not known: {error}");
                return Ok(tries.decide(attempt, &Failure::again(unknown), None));
            }
        }
        let verdict = queues.deliver(queue, delivery).await?;
        if verdict == Verdict::Done {
            // Its work is done whether or not the mark is kept.
            let _kept = self.mark(queue, &id).await;
        }
        Ok(verdict)
    }

    /// Lets go of the marks of `queue` written on a day that ended more
    /// than `older_than` ago, and answers how many: a day at a time, from
    /// the first day not yet let go of, so that no more than a day's marks
    /// are read at once. A mark is kept up to a day past `older_than`.
    ///
    /// Choose `older_than` beyond the longest a host's queue keeps a
    /// message, retries included: SQS keeps one for up to fourteen days,
    /// Workers Queues for up to fourteen. A message delivered after its
    /// mark is let go of is handled again.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says. What was let go of
    /// before it failed stays let go of, and the next call goes on from
    /// the first day it did not finish.
    pub async fn forget(
        &self,
        queue: &QueueName,
        older_than: Duration,
    ) -> Result<usize, StoreError> {
        let before = self
            .clock
            .now()
            .as_millisecond()
            .saturating_sub(millis(older_than));
        let through = day_of(before);
        let by_day = self.by_day(queue);
        let Some(first) = self.kv.get(&by_day).await? else {
            return Ok(0);
        };
        let Some(first) = std::str::from_utf8(&first.value)
            .ok()
            .and_then(|day| day.parse::<i64>().ok())
        else {
            return Ok(0);
        };
        let mut forgotten: usize = 0;
        for day in first..through {
            let gone = self.forget_day(queue, day, before).await?;
            forgotten = forgotten.saturating_add(gone);
            // The next call goes on from the day after this one.
            if let Some(stamped) = self.kv.get(&by_day).await? {
                let next = day.saturating_add(1).to_string().into_bytes();
                let stamp = Some(stamped.versionstamp);
                let _went_on = self.kv.set_if(&by_day, next, stamp).await?;
            }
        }
        Ok(forgotten)
    }

    /// Lets go of the marks of `queue` listed under `day` that were written
    /// before `before`, and of the day's listing; answers how many marks.
    async fn forget_day(
        &self,
        queue: &QueueName,
        day: i64,
        before: i64,
    ) -> Result<usize, StoreError> {
        let on = self.on(queue, day);
        let listed = self.kv.list(&on).await?;
        let mut forgotten: usize = 0;
        for pair in listed {
            let ours = pair.key.len() == on.len().saturating_add(1);
            let Some(id) = pair.key.get(on.len()).filter(|_| ours) else {
                continue;
            };
            let key = self.key(queue, id);
            // A mark is read again for its versionstamp, so one written in
            // between is not let go of.
            if let Some(stamped) = self.kv.get(&key).await?
                && instant(&stamped.value).is_some_and(|at| at < before)
                && self.kv.delete_if(&key, stamped.versionstamp).await?
            {
                forgotten = forgotten.saturating_add(1);
            }
            if let Some(entry) = self.kv.get(&pair.key).await? {
                let _gone = self.kv.delete_if(&pair.key, entry.versionstamp).await?;
            }
        }
        Ok(forgotten)
    }
}

#[cfg(test)]
mod tests;
