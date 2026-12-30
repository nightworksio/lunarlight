//! What a batch of SQS's messages comes to: each handed to its Moth queue's
//! consumer, and settled in SQS as its verdict says.

use std::fmt;

use lunarlight_clock::Clock;
use lunarlight_http::Http;
use lunarlight_json::New;
use lunarlight_port::Boxed;
use lunarlight_queue::{
    DeadLetter, Delivery, MessageId, Once, QueueName, Queues, Unconsumed, Verdict,
};
use lunarlight_store::{Current, Kv};

use crate::event::Record;
use crate::sqs::Sqs;

/// A mark of work done kept for each message, whatever its store and its
/// clock: [`Once`], with its types forgotten.
trait Marking: Send + Sync {
    /// What comes of `delivery` from `queue`, as `queues` says, once.
    fn deliver<'a>(
        &'a self,
        queues: &'a Queues,
        queue: &'a QueueName,
        delivery: Delivery,
    ) -> Boxed<'a, Result<Verdict, Unconsumed>>;
}

impl<V, T> Marking for Once<V, T>
where
    V: Kv + Current + Send + 'static,
    T: Clock + Send + 'static,
{
    fn deliver<'a>(
        &'a self,
        queues: &'a Queues,
        queue: &'a QueueName,
        delivery: Delivery,
    ) -> Boxed<'a, Result<Verdict, Unconsumed>> {
        Box::pin(Once::deliver(self, queues, queue, delivery))
    }
}

/// Each consumer of an application by its queue's name, and the SQS its
/// messages come from: what a batch of SQS's messages is handed to.
///
/// Each message is read as the event a Moth queue writes and handed to the
/// consumer of its queue, and SQS is told what came of it:
///
/// - **Done.** Nothing: Lambda deletes a message its function did not name
///   as failed.
/// - **Tried again.** Its visibility is changed to the wait, so SQS
///   delivers it again once that is over, and it is named as failed, so
///   Lambda leaves it in the queue. A wait is held to eleven hours and
///   three quarters, the twelve SQS keeps a message out of sight at most
///   less the fifteen minutes a run takes at most, as SQS counts its
///   twelve from the message's receipt; a longer one is tried again
///   after that, and not set aside.
/// - **Set aside.** It is sent to its queue's dead-letter queue as
///   [`DeadLetter::envelope`] writes it, with the reason, and then
///   deleted. Where it could not be sent there, it is named as failed and
///   delivered again, to be set aside again.
///
/// A message from a queue with no consumer here, or from an SQS queue that
/// is no Moth queue's, is named as failed and left as it is, for the
/// version of the application that reads that queue. One whose body is no
/// event is set aside at once, under SQS's id of it, its body kept as the
/// letter's data.
///
/// A FIFO queue keeps its order only where a batch is handled in it: once
/// a message of one is named as failed, every message after it in the
/// batch is too, unhandled, as Lambda's documentation asks.
///
/// The failures are answered as Lambda reads a partial batch response,
/// `{"batchItemFailures":[{"itemIdentifier":…}]}`, which Lambda reads only
/// where the event source mapping lists `ReportBatchItemFailures` among its
/// response types. Without it, Lambda deletes every message of a batch
/// whose function answered, the failed ones among them.
pub struct Deliveries<H, K> {
    queues: Queues,
    sqs: Sqs<H, K>,
    once: Option<Box<dyn Marking>>,
}

/// Its queues and SQS; whether it keeps marks, and not where.
impl<H, K> fmt::Debug for Deliveries<H, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Deliveries")
            .field("queues", &self.queues)
            .field("sqs", &self.sqs)
            .field("once", &self.once.is_some())
            .finish()
    }
}

impl<H: Http + Send + 'static, K: Clock + Send + 'static> Deliveries<H, K> {
    /// The messages of `sqs` handed to the consumers of `queues`.
    #[must_use]
    pub const fn new(queues: Queues, sqs: Sqs<H, K>) -> Self {
        Self {
            queues,
            sqs,
            once: None,
        }
    }

    /// The same, each message handed over through `once`, so that a
    /// message whose work was done is not done again.
    ///
    /// SQS delivers a message at least once, and a standard queue keeps
    /// two messages sent under one id as two; a FIFO queue keeps one of
    /// them for five minutes and no longer. `once` keeps a mark for each
    /// message whose work is done, in the store's `Kv`.
    #[must_use]
    pub fn once<V, T>(mut self, once: Once<V, T>) -> Self
    where
        V: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        self.once = Some(Box::new(once));
        self
    }

    /// The answer to `records`, a batch from one queue: Lambda's partial
    /// batch response, naming each message that is left in the queue.
    ///
    /// A FIFO queue keeps the order of the messages of a group, so a
    /// message after one of its group that failed is left unhandled, and
    /// named as failed too. One of another group goes on: Moth sends each
    /// message in a group of its own, and one that waits holds no other
    /// back. A message that names no group is of the one group of them all.
    pub(crate) async fn delivered(&self, records: Vec<Record>) -> String {
        let mut failed: Vec<String> = Vec::new();
        let mut stopped: Vec<Option<String>> = Vec::new();
        for record in records {
            // Only a FIFO record stops its group, so a standard queue's
            // records are each tried.
            let ordered = stopped.contains(&record.group);
            if ordered || !self.settled(&record).await {
                if record.source.fifo() {
                    stopped.push(record.group);
                }
                failed.push(record.message_id);
            }
        }
        let items = failed
            .iter()
            .map(|id| New::Object(vec![("itemIdentifier", New::String(id))]))
            .collect();
        New::Object(vec![("batchItemFailures", New::Array(items))]).compact()
    }

    /// Hands `record` to its queue's consumer, and settles it in SQS as
    /// the verdict says; answers whether Lambda may delete it.
    async fn settled(&self, record: &Record) -> bool {
        self.tried(record).await.unwrap_or(false)
    }

    /// As [`settled`](Self::settled) says, and nothing where `record` is
    /// left in its queue untried.
    async fn tried(&self, record: &Record) -> Option<bool> {
        // A message of a queue with no consumer here is left in it, for
        // the version of the application that reads the queue: delivered,
        // it is answered as unconsumed, and it is not set aside unread.
        let queue = self.sqs.queue_of(&record.source)?;
        let opened = self.queues.open(&queue, &record.body, record.attempt);
        let opened = opened.ok()?;
        let body = Some(record.body.clone());
        let delivery = match opened {
            Ok(delivery) => delivery,
            Err(aside) => {
                let id = MessageId::new(&record.message_id).ok()?;
                let letter = DeadLetter::new(queue, id, body, record.attempt, aside);
                return Some(self.set_aside(record, &letter).await);
            }
        };
        let id = delivery.id().clone();
        let verdict = self.deliver(&queue, delivery).await.ok()?;
        let deleted = match verdict {
            Verdict::Done => true,
            Verdict::Again { after } => {
                // It is named as failed whether or not its wait was kept:
                // where it was not, SQS delivers it again after the
                // queue's own visibility timeout.
                let url = self.sqs.url_of(&record.source);
                let _kept = self.sqs.hide(&url, &record.receipt, after).await;
                false
            }
            Verdict::Aside(aside) => {
                let letter = DeadLetter::new(queue, id, body, record.attempt, aside);
                self.set_aside(record, &letter).await
            }
        };
        Some(deleted)
    }

    /// Sends `letter`, the letter of `record`, to its queue's dead-letter
    /// queue, and deletes `record` once it was sent; answers whether Lambda
    /// may delete it.
    async fn set_aside(&self, record: &Record, letter: &DeadLetter) -> bool {
        if self.sqs.set_aside(&record.source, letter).await.is_err() {
            return false;
        }
        // Lambda deletes it as well, as it is not named as failed; this
        // deletes it where the mapping reads no partial batch response, and
        // does no harm where it does.
        let url = self.sqs.url_of(&record.source);
        let _deleted = self.sqs.delete(&url, &record.receipt).await;
        true
    }

    /// What comes of `delivery` from `queue`: through the marks of work
    /// done where there are any.
    async fn deliver(&self, queue: &QueueName, delivery: Delivery) -> Result<Verdict, Unconsumed> {
        match &self.once {
            Some(once) => once.deliver(&self.queues, queue, delivery).await,
            None => self.queues.deliver(queue, delivery).await,
        }
    }
}

/// A batch of SQS's messages handed over, whatever the client and the
/// clock: [`Deliveries`], with its types forgotten.
pub(crate) trait Delivering: Send + Sync {
    /// The answer to `records`, as [`Deliveries::delivered`] says.
    fn delivered(&self, records: Vec<Record>) -> Boxed<'_, String>;
}

impl<H: Http + Send + 'static, K: Clock + Send + 'static> Delivering for Deliveries<H, K> {
    fn delivered(&self, records: Vec<Record>) -> Boxed<'_, String> {
        Box::pin(Deliveries::delivered(self, records))
    }
}

#[cfg(test)]
mod tests;
