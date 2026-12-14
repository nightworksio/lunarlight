//! A mark for each message whose work was done, so that a host that may
//! deliver a message twice has it done once.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_store::{Kv, StoreError};

use crate::consumer::Delivery;
use crate::name::{MessageId, QueueName};
use crate::queues::{Queues, Unconsumed};
use crate::tries::{Failure, Verdict};

/// The first line of every mark's value, which tells a mark from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-queue-done 1";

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
/// would deliver a message again after.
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
    fn key(&self, queue: &QueueName, id: &MessageId) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.push(queue.as_str().to_owned());
        key.push(id.as_str().to_owned());
        key
    }

    /// Whether the work of `id` in `queue` was done.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn done(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        Ok(self.kv.get(&self.key(queue, id)).await?.is_some())
    }

    /// Marks the work of `id` in `queue` done, and answers whether it was
    /// not before.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn mark(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let value = written(self.clock.now().as_millisecond());
        let set = self.kv.set_if(&self.key(queue, id), value, None).await?;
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

    /// Lets go of every mark of `queue` written more than `older_than`
    /// ago, and answers how many. A value under the queue's key that is no
    /// mark is not this one's, and is left as it is.
    ///
    /// Choose `older_than` beyond the longest a host's queue keeps a
    /// message, retries included: SQS keeps one for up to fourteen days,
    /// Workers Queues for up to fourteen. A message delivered after its
    /// mark is let go of is handled again.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn forget(
        &self,
        queue: &QueueName,
        older_than: Duration,
    ) -> Result<usize, StoreError> {
        let mut prefix = self.prefix.clone();
        prefix.push(queue.as_str().to_owned());
        let now = self.clock.now().as_millisecond();
        let older = i64::try_from(older_than.as_millis()).unwrap_or(i64::MAX);
        let before = now.saturating_sub(older);
        let listed = self.kv.list(&prefix).await?;
        let mut forgotten: usize = 0;
        for pair in listed {
            let ours = pair.key.len() == prefix.len().saturating_add(1);
            let old = instant(&pair.value).is_some_and(|at| at < before);
            if !(ours && old) {
                continue;
            }
            // A mark is read again for its versionstamp, so one written in
            // between is not let go of.
            let Some(stamped) = self.kv.get(&pair.key).await? else {
                continue;
            };
            let still = instant(&stamped.value).is_some_and(|at| at < before);
            if still && self.kv.delete_if(&pair.key, stamped.versionstamp).await? {
                forgotten = forgotten.saturating_add(1);
            }
        }
        Ok(forgotten)
    }
}

#[cfg(test)]
mod tests;
