//! What a program that keeps its queues itself does with their messages, in
//! whichever store it keeps them.

use std::fmt;
use std::time::Duration;

use lunarlight_store::{FailedKind, StoreError};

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

impl Polled {
    /// Polls `backlog` for `queues`, again while a queue gave a whole batch,
    /// `most` times at most and at least once, and counts what each poll came
    /// to beside what is counted here: what a host does that is called now and
    /// then, and ends once it is done.
    ///
    /// # Errors
    ///
    /// As [`Backlog::poll`] says. What the polls before it came to is counted.
    pub async fn rounds<B: Backlog + ?Sized>(
        &mut self,
        backlog: &B,
        queues: &Queues,
        most: u32,
    ) -> Result<(), StoreError> {
        let more = self.more;
        for _ in 0..most.max(1) {
            let one = backlog.poll(queues).await?;
            *self = Self {
                done: self.done.saturating_add(one.done),
                again: self.again.saturating_add(one.again),
                aside: self.aside.saturating_add(one.aside),
                lost: self.lost.saturating_add(one.lost),
                more: more || one.more,
            };
            if !one.more {
                break;
            }
        }
        Ok(())
    }
}

/// How many messages came to what, and whether more are due: the line a host
/// writes of its polls.
impl fmt::Display for Polled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            done,
            again,
            aside,
            lost,
            more,
        } = self;
        let left = if *more { ", and more are due" } else { "" };
        write!(
            f,
            "the queues were polled: {done} done, {again} to be tried again, {aside} set aside, {lost} lost{left}"
        )
    }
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
        /// When the store fails, as [`StoreError`] says. What it holds that
        /// this queue did not write is set aside, and holds up no message. So is
        /// one whose try the store refuses to count; where the store refuses
        /// that as well, the refusal is told once no other message is handed
        /// over.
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
        /// When the store fails, as [`StoreError`] says: the first failure of
        /// them, once every queue was polled. A queue that could not be claimed
        /// from holds up no other, and a verdict the store refused holds up no
        /// other message.
        ///
        /// Where a verdict could not be written for another reason, as where
        /// the store went away, the rest of that batch is not handled, as what
        /// came of it could not be written either and would be done twice. It
        /// costs each of those messages a try: they are due again once their
        /// claim is over, as the message whose verdict was not written is, and
        /// one on its last try is set aside without having been handled then.
        fn poll(
            &self,
            queues: &Queues,
        ) -> impl Future<Output = Result<Polled, StoreError>> + Send => poll_boxed {
            async move {
                let (mut polled, mut failed) = (Polled::default(), None);
                for (queue, consumer) in queues.each() {
                    let claimed = match self.claim(queue).await {
                        Ok(claimed) => claimed,
                        Err(error) => {
                            failed = failed.or(Some(error));
                            continue;
                        }
                    };
                    let most = usize::try_from(self.most()).unwrap_or(usize::MAX);
                    polled.more |= claimed.len() >= most;
                    for delivery in claimed {
                        let claim = delivery.claim();
                        let verdict = consumer.delivered(delivery).await;
                        let count = match self.settle(queue, &claim, &verdict).await {
                            Ok(true) => match verdict {
                                Verdict::Done => &mut polled.done,
                                Verdict::Again { .. } => &mut polled.again,
                                Verdict::Aside(_) => &mut polled.aside,
                            },
                            Ok(false) => &mut polled.lost,
                            Err(error) => {
                                let goes_on = error.failed() == FailedKind::Refused;
                                failed = failed.or(Some(error));
                                if goes_on {
                                    continue;
                                }
                                break;
                            }
                        };
                        *count = count.saturating_add(1);
                    }
                }
                failed.map_or(Ok(polled), Err)
            }
        }
    }

    /// [`Backlog`] as a trait object: every `Backlog` is one, its futures
    /// boxed, for the host that is handed one of any store.
    pub trait DynBacklog;
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use lunarlight_rand::Undrawn;
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use super::*;
    use crate::consumer::{Consumer, Received};
    use crate::kept::KvQueue;
    use crate::testing::{Note, SOURCE, id, mail, mail_queue, note, notes, now};
    use crate::{AsideKind, Envelope, Queue};

    /// What `most` rounds of polls, a message each, come to over three
    /// messages, counted beside `before`.
    fn counted(before: Polled, most: u32) -> Polled {
        let minute = Duration::from_secs(60);
        let queue = KvQueue::in_memory(StoppedClock::default(), minute).unwrap();
        let queue = queue.batch(1);
        for one in ["a", "b", "c"] {
            now(mail_queue().send(&queue, id(one), &note(one))).unwrap();
        }
        let done = |_: Received<Note>| async { Ok::<(), crate::WorkError>(()) };
        let consumer = Consumer::new(mail_queue(), done, Undrawn);
        let queues = Queues::new().with(consumer).unwrap();
        let mut polled = before;
        now(polled.rounds(&queue, &queues, most)).unwrap();
        polled
    }

    #[test]
    fn rounds_are_made_while_a_batch_was_whole_and_no_more_than_allowed() {
        let none = Polled::default();
        let done = |done, more| Polled { done, more, ..none };
        // The least is one round, and the fourth finds nothing.
        assert_eq!(counted(none, 0), done(1, true));
        assert_eq!(counted(none, 2), done(2, true));
        assert_eq!(counted(none, 9), done(3, false));
        // What another backlog left due is due still.
        assert_eq!(counted(done(1, true), 9), done(4, true));
    }

    /// The ids handled by one poll of the queues `mail`, which holds `a` and
    /// `b`, and `pages`, which holds `c`, over a store that fails as `fails`
    /// says of each message while it is handled; and what the poll answers.
    fn handled(
        kv: &Arc<FakeKv>,
        fails: fn(&str) -> Option<StoreError>,
    ) -> (Vec<String>, Result<Polled, StoreError>) {
        let minute = Duration::from_secs(60);
        let queue = KvQueue::new(Arc::clone(kv), StoppedClock::default(), minute).unwrap();
        let pages = Queue::new(QueueName::new("pages").unwrap(), notes());
        now(mail_queue().send(&queue, id("a"), &note("a"))).unwrap();
        now(mail_queue().send(&queue, id("b"), &note("b"))).unwrap();
        now(pages.send(&queue, id("c"), &note("c"))).unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let handle = || {
            let (log, kv) = (Arc::clone(&log), Arc::clone(kv));
            move |received: Received<Note>| {
                let id = received.id().as_str().to_owned();
                if let Some(error) = fails(&id) {
                    kv.fail_next(error);
                }
                log.lock().unwrap().push(id);
                async { Ok::<(), crate::WorkError>(()) }
            }
        };
        let queues = Queues::new()
            .with(Consumer::new(mail_queue(), handle(), Undrawn))
            .and_then(|queues| queues.with(Consumer::new(pages, handle(), Undrawn)))
            .unwrap();
        if let Some(error) = fails("") {
            kv.fail_next(error);
        }
        let polled = now(queue.poll(&queues));
        let handled = log.lock().unwrap().clone();
        (handled, polled)
    }

    #[test]
    fn a_verdict_that_was_refused_holds_up_no_other_and_the_first_failure_is_told() {
        let (ids, polled) = handled(&Arc::default(), |id| match id {
            "a" => Some(StoreError::refused("the first")),
            "b" => Some(StoreError::refused("the second")),
            _ => None,
        });
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(polled, Err(StoreError::refused("the first")));
    }

    #[test]
    fn a_store_that_went_away_has_no_more_of_its_batch_handled_and_the_next_queue_polled() {
        let (ids, polled) = handled(&Arc::default(), |id| {
            (id == "a").then(|| StoreError::unavailable("no answer"))
        });
        assert_eq!(ids, ["a", "c"]);
        assert_eq!(polled, Err(StoreError::unavailable("no answer")));
    }

    #[test]
    fn a_queue_that_could_not_be_claimed_from_holds_up_no_other() {
        let (ids, polled) = handled(&Arc::default(), |id| {
            id.is_empty().then(|| StoreError::unavailable("no answer"))
        });
        assert_eq!(ids, ["c"]);
        assert_eq!(polled, Err(StoreError::unavailable("no answer")));
    }

    #[test]
    fn a_message_of_an_unknown_type_holds_up_no_other_and_its_tries_end() {
        let clock = StoppedClock::default();
        let queue = KvQueue::in_memory(clock.clone(), Duration::from_secs(60)).unwrap();
        let queue = queue.batch(1);
        let unknown = Envelope::new(SOURCE, "example.note.read").unwrap();
        let unknown = Queue::new(mail(), unknown);
        now(unknown.send(&queue, id("0"), &note("0"))).unwrap();
        for one in ["a", "b"] {
            now(mail_queue().send(&queue, id(one), &note(one))).unwrap();
        }
        let done = |_: Received<Note>| async { Ok::<(), crate::WorkError>(()) };
        let older = Consumer::new(mail_queue(), done, Undrawn);
        let older = Queues::new().with(older).unwrap();
        let none = Polled::default();
        let mut polled = none;
        now(polled.rounds(&queue, &older, 9)).unwrap();
        let first = Polled {
            done: 2,
            again: 1,
            ..none
        };
        assert_eq!(polled, first);
        polled = none;
        for _ in 0..9 {
            clock.advance(Duration::from_hours(1));
            now(polled.rounds(&queue, &older, 9)).unwrap();
        }
        let rest = Polled {
            again: 3,
            aside: 1,
            ..none
        };
        assert_eq!(polled, rest);
        let letters = now(queue.aside(&mail(), 9)).unwrap();
        assert_eq!(letters.len(), 1);
        assert_eq!(letters[0].attempts(), 5);
        assert_eq!(letters[0].aside().kind(), AsideKind::Unknown);
        let said = "its queue takes no event of the type example.note.read";
        assert_eq!(letters[0].aside().reason(), said);
        // Taken up again once a version that takes it runs, it is done.
        assert!(now(queue.revive(&mail(), &id("0"))).unwrap());
        let both = Queue::new(mail(), notes().also("example.note.read"));
        let later = Queues::new().with(Consumer::new(both, done, Undrawn));
        polled = none;
        now(polled.rounds(&queue, &later.unwrap(), 9)).unwrap();
        assert_eq!(polled, Polled { done: 1, ..none });
    }

    #[test]
    fn what_the_polls_came_to_reads_as_a_line() {
        let mut polled = Polled {
            done: 1,
            again: 2,
            aside: 3,
            lost: 4,
            more: false,
        };
        let line = "the queues were polled: 1 done, 2 to be tried again, 3 set aside, 4 lost";
        assert_eq!(polled.to_string(), line);
        polled.more = true;
        assert_eq!(polled.to_string(), format!("{line}, and more are due"));
    }
}
