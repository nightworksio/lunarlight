//! What a program that keeps its queues itself does with their messages, in
//! whichever store it keeps them.

use std::time::Duration;

use lunarlight_store::StoreError;

use crate::consumer::Delivery;
use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::queues::Queues;
use crate::tries::Verdict;

/// The claim a message was handed over by: the message's id, the claim's number
/// and its try's, which its verdict is written by and no earlier claim's is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    id: MessageId,
    number: i64,
    attempt: u32,
}

impl Claim {
    /// The claim numbered `number` of the message `id`, as its try numbered
    /// `attempt`.
    pub(crate) const fn new(id: MessageId, number: i64, attempt: u32) -> Self {
        Self {
            id,
            number,
            attempt,
        }
    }

    /// The message's id.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// Its number, one more than that of the claim before it.
    pub(crate) const fn number(&self) -> i64 {
        self.number
    }

    /// The number of its try, which a program that numbers no claims counts
    /// all the same.
    pub(crate) const fn attempt(&self) -> u32 {
        self.attempt
    }
}

/// What one [`Backlog::poll`] came to: how many messages were done, held
/// back to be tried again, set aside, and lost, their claim taken over
/// before their verdict was written; and whether a queue had more due
/// than its batch took.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Polled {
    /// Messages whose work was done.
    pub done: u32,
    /// Messages held back to be tried again.
    pub again: u32,
    /// Messages set aside.
    pub aside: u32,
    /// Messages whose claim another consumer took over before their
    /// verdict was written, which is that consumer's to write.
    pub lost: u32,
    /// Whether a queue gave as many messages as a batch holds, so that
    /// more may be due: a host polls again at once rather than after its
    /// pause.
    pub more: bool,
}

lunarlight_port::port! {
    /// The queues a program keeps itself, in a table of its database, in a
    /// key-value store or in its memory: what claims their messages, writes
    /// what each came to, and keeps those set aside.
    ///
    /// Every one keeps the same promises, which `queue_conformance` of
    /// `lunarlight-testkit` holds it to. One that cannot promise that a
    /// message is one consumer's at a time says so as it is made, as
    /// [`KvQueue::shared`](crate::KvQueue::shared) does.
    ///
    /// A host polls any of them the same way, with [`poll`](Self::poll).
    pub trait Backlog: Sync {
        /// How many messages of a queue it claims at a time at most.
        fn most(&self) -> u32 => most_erased;

        /// Whether what it holds is there once the program is started again:
        /// so for every one but one in memory, which a host says as it starts.
        fn lasts(&self) -> bool => lasts_erased {
            true
        }

        /// Claims the messages of `queue` that are due, [`most`](Self::most)
        /// of them at most, the first due first, each for a while and with
        /// its try counted, and hands them over in the order they were sent.
        ///
        /// # Errors
        ///
        /// When the store fails, as [`StoreError`] says, or holds what this
        /// queue did not write.
        fn claim(
            &self,
            queue: &QueueName,
        ) -> impl Future<Output = Result<Vec<Delivery>, StoreError>> + Send => claim_boxed;

        /// Writes `verdict` on the message of `queue` that `claim` claimed,
        /// and answers whether the claim still held: `false` where another
        /// consumer claimed the message since, and then nothing is written.
        ///
        /// # Errors
        ///
        /// When the store fails, as [`StoreError`] says.
        fn settle(
            &self,
            queue: &QueueName,
            claim: &Claim,
            verdict: &Verdict,
        ) -> impl Future<Output = Result<bool, StoreError>> + Send => settle_boxed;

        /// The messages of `queue` that are set aside, at most `most` of
        /// them, the first set aside first.
        ///
        /// # Errors
        ///
        /// As [`claim`](Self::claim) says.
        fn aside(
            &self,
            queue: &QueueName,
            most: u32,
        ) -> impl Future<Output = Result<Vec<DeadLetter>, StoreError>> + Send => aside_boxed;

        /// Takes the message `id` of `queue` up again where it is set aside:
        /// due at once, its tries counted from none. Answers whether it was
        /// set aside.
        ///
        /// # Errors
        ///
        /// As [`claim`](Self::claim) says.
        fn revive(
            &self,
            queue: &QueueName,
            id: &MessageId,
        ) -> impl Future<Output = Result<bool, StoreError>> + Send => revive_boxed;

        /// Takes up again every message of `queue` that is set aside, and
        /// answers how many.
        ///
        /// # Errors
        ///
        /// As [`claim`](Self::claim) says.
        fn revive_all(
            &self,
            queue: &QueueName,
        ) -> impl Future<Output = Result<u64, StoreError>> + Send => revive_all_boxed;

        /// Lets go of the message `id` of `queue` where it is set aside, its
        /// work undone. Answers whether it was set aside.
        ///
        /// # Errors
        ///
        /// As [`claim`](Self::claim) says.
        fn discard(
            &self,
            queue: &QueueName,
            id: &MessageId,
        ) -> impl Future<Output = Result<bool, StoreError>> + Send => discard_boxed;

        /// Lets go of what is kept of every message of `queue` whose work was
        /// done more than `older_than` ago, and answers how many. A message
        /// sent again under the id of one let go of is a new message.
        ///
        /// # Errors
        ///
        /// As [`claim`](Self::claim) says.
        fn forget(
            &self,
            queue: &QueueName,
            older_than: Duration,
        ) -> impl Future<Output = Result<u64, StoreError>> + Send => forget_boxed;

        /// Claims a batch of each queue of `queues`, in the order of their
        /// names, hands each message to its consumer, and writes what each
        /// came to: what a host runs from its timer or its cron trigger.
        ///
        /// The messages of a batch are handled one after the other. A host
        /// that handles more at once polls from as many tasks, each of which
        /// claims a batch of its own.
        ///
        /// # Errors
        ///
        /// When the store fails, as [`StoreError`] says. The messages claimed
        /// and not yet settled are due again once their claim is over, their
        /// try counted.
        fn poll(
            &self,
            queues: &Queues,
        ) -> impl Future<Output = Result<Polled, StoreError>> + Send => poll_boxed {
            async move {
                let mut polled = Polled::default();
                for (queue, consumer) in queues.each() {
                    let claimed = self.claim(queue).await?;
                    let most = usize::try_from(self.most()).unwrap_or(usize::MAX);
                    polled.more |= claimed.len() >= most;
                    for delivery in claimed {
                        let claim = delivery.claim();
                        let verdict = consumer.delivered(delivery).await;
                        let count = if self.settle(queue, &claim, &verdict).await? {
                            match verdict {
                                Verdict::Done => &mut polled.done,
                                Verdict::Again { .. } => &mut polled.again,
                                Verdict::Aside(_) => &mut polled.aside,
                            }
                        } else {
                            &mut polled.lost
                        };
                        *count = count.saturating_add(1);
                    }
                }
                Ok(polled)
            }
        }
    }

    /// [`Backlog`] as a trait object: every `Backlog` is one, its futures
    /// boxed, for the host that is handed one of any store.
    pub trait DynBacklog;
}
