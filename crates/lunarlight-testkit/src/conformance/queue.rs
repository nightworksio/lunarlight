//! What a queue a program keeps itself does, in whichever store it keeps it.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_json::{New, Node};
use lunarlight_queue::{
    Aside, AsideKind, Backlog, Claim, Consumer, Delivery, Envelope, Message, MessageId, Outgoing,
    Polled, Queue, QueueName, Queues, Received, Sender, Unfit, Verdict, WorkError as Failed,
};
use lunarlight_rand::Undrawn;

use super::{Failure, ensure, together};
use crate::StoppedClock;

/// A queue held to its suite: the queue, which claims a message for
/// [`HELD_FOR`](Self::HELD_FOR) and two at a time, and the clock it reads,
/// which the cases move.
pub trait TimedBacklog {
    /// How long a message is claimed for.
    const HELD_FOR: Duration = Duration::from_secs(60);

    /// How many messages of a queue are claimed at a time.
    const BATCH: u32 = 2;

    /// What the queue is.
    type Queue: Backlog + Sender;

    /// The queue.
    fn queue(&self) -> &Self::Queue;

    /// The clock it reads.
    fn clock(&self) -> &StoppedClock;
}

/// A queue and a clone of the clock it was made with.
#[derive(Debug)]
pub struct Timed<Q> {
    queue: Q,
    clock: StoppedClock,
}

impl<Q: Backlog + Sender> Timed<Q> {
    /// `queue`, which reads `clock`.
    pub fn new(queue: Q, clock: &StoppedClock) -> Self {
        Self {
            queue,
            clock: clock.clone(),
        }
    }
}

impl<Q: Backlog + Sender> TimedBacklog for Timed<Q> {
    type Queue = Q;

    fn queue(&self) -> &Q {
        &self.queue
    }

    fn clock(&self) -> &StoppedClock {
        &self.clock
    }
}

crate::suite! {
    /// What a queue does that a program keeps itself, a [`Backlog`] that sends
    /// too, in a table, in a key-value store or in memory: a message is one
    /// consumer's until its claim is over, a claim that is over writes nothing,
    /// one done is not done again until it is forgotten, what is done does not
    /// pile up though nobody forgets it, one that failed comes back after its
    /// wait, one set aside is kept with its reason until it is taken up or let
    /// go of, the first due is handed over first, and a queue many batches
    /// long is handed over whole, however many wait set aside before it.
    ///
    /// The time is a fake clock's, moved by the cases, so nothing waits. Each
    /// case keeps to a queue of its own, whose name starts with `conformance`,
    /// and the store is to hold nothing of them.
    pub fn queue_conformance<Q: TimedBacklog>:
        a_message_is_handed_over_once_until_its_claim_is_over,
        of_consumers_that_ask_at_once_one_is_handed_a_message,
        a_message_that_is_done_is_not_handed_over_though_it_is_sent_again,
        a_message_sent_twice_is_kept_as_it_was_first_sent,
        a_message_that_failed_comes_back_after_its_wait,
        a_claim_that_is_over_writes_nothing,
        a_claim_from_before_a_message_was_taken_up_again_writes_nothing,
        a_message_set_aside_is_kept_with_its_reason_until_it_is_let_go_of,
        every_message_set_aside_is_taken_up_again_at_once,
        the_first_due_are_handed_over_first_and_in_the_order_they_were_sent,
        a_long_queue_behind_messages_set_aside_is_handed_over_whole_the_first_due_first,
        a_message_forgotten_is_a_new_one,
        what_is_done_does_not_pile_up,
        a_poll_hands_each_message_to_its_consumer_and_counts_what_came_of_it,
}

/// Why a case fails where a message that is due was not handed over.
const LATE: &str = "a message that is due was not handed over";

/// A moment.
const MOMENT: Duration = Duration::from_millis(1);

/// A text, as the suite's messages are.
struct Word(String);

impl Message for Word {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::String(&self.0))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let text = node.as_str().ok_or_else(|| Unfit::new("it is no text"))?;
        Ok(Self(text.to_owned()))
    }
}

/// The queue the case `name` keeps to.
fn named(name: &str) -> Result<Queue<Word>, Failure> {
    let envelope = Envelope::new("/conformance", "example.conformance.word")?;
    let name = QueueName::new(&format!("conformance-{name}"))?;
    Ok(Queue::new(name, envelope))
}

/// The message `id` of `queue`, whose word is its id.
fn word(queue: &Queue<Word>, id: &str) -> Result<Outgoing, Failure> {
    Ok(queue.outgoing(MessageId::new(id)?, &Word(id.to_owned()))?)
}

/// Sends each of `ids` to `queue`, all at once.
async fn send<Q: TimedBacklog>(held: &Q, queue: &Queue<Word>, ids: &[&str]) -> Result<(), Failure> {
    let words = ids.iter().map(|id| word(queue, id));
    let words = words.collect::<Result<Vec<_>, _>>()?;
    Ok(held.queue().send(queue.name(), words).await?)
}

/// The ids of what a claim of `queue` hands over, each with its try.
fn ids(claimed: &[Delivery]) -> Vec<(&str, u32)> {
    let one = |delivery| (Delivery::id(delivery).as_str(), Delivery::attempt(delivery));
    claimed.iter().map(one).collect()
}

/// The one message a claim of `queue` hands over, or the failure `otherwise`.
async fn one<Q: TimedBacklog>(
    held: &Q,
    queue: &Queue<Word>,
    otherwise: &str,
) -> Result<Delivery, Failure> {
    let mut claimed = held.queue().claim(queue.name()).await?;
    match (claimed.pop(), claimed.is_empty()) {
        (Some(delivery), true) => Ok(delivery),
        _ => Err(Failure::new(otherwise)),
    }
}

/// Whether nothing of `queue` is handed over, or the failure `otherwise`.
async fn none<Q: TimedBacklog>(
    held: &Q,
    queue: &Queue<Word>,
    otherwise: &str,
) -> Result<(), Failure> {
    let claimed = held.queue().claim(queue.name()).await?;
    ensure(claimed.is_empty(), otherwise)
}

/// Writes `verdict` by `claim`, or fails with what was wrong where that did not
/// go as it `stands`.
async fn settled<Q: TimedBacklog>(
    held: &Q,
    queue: &Queue<Word>,
    claim: &Claim,
    verdict: Verdict,
    stands: bool,
) -> Result<(), Failure> {
    let written = held.queue().settle(queue.name(), claim, &verdict).await?;
    ensure(
        written == stands,
        if stands {
            "a claim that stood wrote no verdict"
        } else {
            "a claim that was over wrote a verdict"
        },
    )
}

/// The verdict of a message tried again after `after`.
const fn again(after: Duration) -> Verdict {
    Verdict::Again { after }
}

/// The verdict of a message set aside for `reason`.
fn aside(reason: &str) -> Verdict {
    Verdict::Aside(Aside::new(AsideKind::Refused, reason))
}

async fn a_message_is_handed_over_once_until_its_claim_is_over<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("claimed")?;
    send(held, &queue, &["a"]).await?;
    let first = one(held, &queue, LATE).await?;
    ensure(first.attempt() == 1, "a first try was not the first")?;
    ensure(
        first.body() == word(&queue, "a")?.envelope(),
        "a message was not handed over as the event it was sent as",
    )?;
    let claimed = "a message was handed over while another's claim stood";
    none(held, &queue, claimed).await?;
    held.clock().advance(Q::HELD_FOR.saturating_sub(MOMENT));
    none(held, &queue, claimed).await?;
    held.clock().advance(MOMENT);
    let second = one(held, &queue, LATE).await?;
    ensure(
        second.attempt() == 2,
        "a try that stopped half way was not counted",
    )
}

async fn of_consumers_that_ask_at_once_one_is_handed_a_message<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("raced")?;
    send(held, &queue, &["a"]).await?;
    let asked = (0..4).map(|_| held.queue().claim(queue.name()));
    let mut handed = 0_usize;
    for claimed in together(asked).await {
        handed = handed.saturating_add(claimed?.len());
    }
    ensure(handed == 1, "other than one of them was handed it")
}

async fn a_message_that_is_done_is_not_handed_over_though_it_is_sent_again<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("done")?;
    send(held, &queue, &["a"]).await?;
    let claim = one(held, &queue, LATE).await?.claim();
    settled(held, &queue, &claim, Verdict::Done, true).await?;
    settled(held, &queue, &claim, Verdict::Done, false).await?;
    send(held, &queue, &["a"]).await?;
    held.clock().advance(Q::HELD_FOR);
    none(held, &queue, "a message that was done was handed over").await
}

async fn a_message_sent_twice_is_kept_as_it_was_first_sent<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("twice")?;
    send(held, &queue, &["a"]).await?;
    let other = queue.outgoing(MessageId::new("a")?, &Word("other".to_owned()))?;
    held.queue().send(queue.name(), vec![other]).await?;
    let first = one(held, &queue, "a message sent twice was handed over twice").await?;
    ensure(
        first.body() == word(&queue, "a")?.envelope(),
        "a message sent again took the place of the first",
    )
}

async fn a_message_that_failed_comes_back_after_its_wait<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("again")?;
    send(held, &queue, &["a"]).await?;
    let claim = one(held, &queue, LATE).await?.claim();
    let wait = Q::HELD_FOR.saturating_mul(2);
    settled(held, &queue, &claim, again(wait), true).await?;
    held.clock().advance(wait.saturating_sub(MOMENT));
    none(held, &queue, "a message came back before its wait was over").await?;
    held.clock().advance(MOMENT);
    let second = one(held, &queue, LATE).await?;
    ensure(second.attempt() == 2, "a try that failed was not counted")?;
    // One with no wait is due at once, whatever was left of its claim.
    settled(held, &queue, &second.claim(), again(Duration::ZERO), true).await?;
    one(held, &queue, LATE).await.map(|_| ())
}

async fn a_claim_that_is_over_writes_nothing<Q: TimedBacklog>(held: &Q) -> Result<(), Failure> {
    let queue = named("lapsed")?;
    send(held, &queue, &["a"]).await?;
    let stale = one(held, &queue, LATE).await?.claim();
    held.clock().advance(Q::HELD_FOR);
    let taken = one(held, &queue, LATE).await?.claim();
    for verdict in [Verdict::Done, again(Duration::ZERO), aside("late")] {
        settled(held, &queue, &stale, verdict, false).await?;
    }
    none(held, &queue, "a claim that was over let go of a message").await?;
    settled(held, &queue, &taken, Verdict::Done, true).await
}

async fn a_claim_from_before_a_message_was_taken_up_again_writes_nothing<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("numbered")?;
    send(held, &queue, &["a"]).await?;
    let stale = one(held, &queue, LATE).await?.claim();
    held.clock().advance(Q::HELD_FOR);
    let taken = one(held, &queue, LATE).await?.claim();
    settled(held, &queue, &taken, aside("no"), true).await?;
    let id = MessageId::new("a")?;
    let revived = held.queue().revive(queue.name(), &id).await?;
    ensure(revived, "a message set aside was not taken up again")?;
    // Its first try again, as the first claim was: the claim's number tells.
    let first = one(held, &queue, LATE).await?;
    ensure(
        first.attempt() == 1,
        "the tries of a message taken up were not counted from none",
    )?;
    settled(held, &queue, &stale, Verdict::Done, false).await?;
    settled(held, &queue, &taken, Verdict::Done, false).await?;
    settled(held, &queue, &first.claim(), Verdict::Done, true).await
}

async fn a_message_set_aside_is_kept_with_its_reason_until_it_is_let_go_of<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("aside")?;
    let (name, id) = (queue.name(), MessageId::new("a")?);
    send(held, &queue, &["a"]).await?;
    ensure(
        !held.queue().discard(name, &id).await?,
        "a message that waits was let go of as one set aside",
    )?;
    let claim = one(held, &queue, LATE).await?.claim();
    let reason = "no such page, \u{e9}";
    settled(held, &queue, &claim, aside(reason), true).await?;
    held.clock().advance(Q::HELD_FOR);
    none(held, &queue, "a message set aside was handed over").await?;
    let letters = held.queue().aside(name, 10).await?;
    let [letter] = letters.as_slice() else {
        return Err(Failure::new("a message set aside was not listed"));
    };
    let body = word(&queue, "a")?.envelope();
    ensure(
        letter.id() == &id
            && letter.body() == Some(body.as_str())
            && letter.attempts() == 1
            && letter.aside().kind() == AsideKind::Refused
            && letter.aside().reason() == reason,
        "a message set aside was kept as another",
    )?;
    ensure(
        held.queue().discard(name, &id).await? && !held.queue().discard(name, &id).await?,
        "a message set aside was not let go of once",
    )?;
    ensure(
        held.queue().aside(name, 10).await?.is_empty(),
        "a message let go of was listed still",
    )?;
    ensure(
        !held.queue().revive(name, &id).await?,
        "a message let go of was taken up again",
    )
}

async fn every_message_set_aside_is_taken_up_again_at_once<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("revived")?;
    for id in ["b", "a", "c"] {
        send(held, &queue, &[id]).await?;
        let claim = one(held, &queue, LATE).await?.claim();
        settled(held, &queue, &claim, aside(id), true).await?;
        held.clock().advance(MOMENT);
    }
    send(held, &queue, &["d"]).await?;
    let first = held.queue().aside(queue.name(), 2).await?;
    let first: Vec<&str> = first.iter().map(|letter| letter.id().as_str()).collect();
    ensure(
        first == ["b", "a"],
        "other than the first set aside were listed",
    )?;
    ensure(
        held.queue().revive_all(queue.name()).await? == 3,
        "other than those set aside were taken up again",
    )?;
    ensure(
        held.queue().aside(queue.name(), 10).await?.is_empty(),
        "a message taken up again was set aside still",
    )?;
    let due = held.queue().claim(queue.name()).await?;
    ensure(due.len() == 2, LATE)
}

async fn the_first_due_are_handed_over_first_and_in_the_order_they_were_sent<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("ordered")?;
    let late = word(&queue, "z")?.after(Duration::from_secs(5));
    held.queue().send(queue.name(), vec![late]).await?;
    for id in ["c", "b", "a"] {
        held.clock().advance(MOMENT);
        send(held, &queue, &[id]).await?;
    }
    let batch = held.queue().claim(queue.name()).await?;
    ensure(
        ids(&batch) == [("c", 1), ("b", 1)],
        "other than the first two due were handed over",
    )?;
    held.clock().advance(Duration::from_secs(5));
    // `a` was due first, and `z`, though it was sent before it, is due later.
    let rest = held.queue().claim(queue.name()).await?;
    ensure(
        ids(&rest) == [("z", 1), ("a", 1)],
        "a batch was not in the order it was sent",
    )
}

/// Five messages set aside, sent first, and twenty sent after them, each a
/// moment after the last: claim after claim hands the twenty over, the first
/// due first, until none is left, and none of the five.
async fn a_long_queue_behind_messages_set_aside_is_handed_over_whole_the_first_due_first<
    Q: TimedBacklog,
>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("long")?;
    let set_aside = ["a0", "a1", "a2", "a3", "a4"];
    send(held, &queue, &set_aside).await?;
    for _ in set_aside {
        for delivery in held.queue().claim(queue.name()).await? {
            settled(held, &queue, &delivery.claim(), aside("long"), true).await?;
        }
    }
    let ids: Vec<String> = (0..20).map(|n| format!("m{n:02}")).collect();
    for id in &ids {
        held.clock().advance(MOMENT);
        send(held, &queue, &[id]).await?;
    }
    let mut handed = Vec::new();
    for _ in &ids {
        for delivery in held.queue().claim(queue.name()).await? {
            handed.push(delivery.id().as_str().to_owned());
            settled(held, &queue, &delivery.claim(), Verdict::Done, true).await?;
        }
    }
    ensure(
        handed == ids,
        "a long queue was not handed over whole, the first due first",
    )
}

async fn a_message_forgotten_is_a_new_one<Q: TimedBacklog>(held: &Q) -> Result<(), Failure> {
    let queue = named("forgotten")?;
    let hour = Duration::from_hours(1);
    for id in ["a", "b"] {
        send(held, &queue, &[id]).await?;
        let claim = one(held, &queue, LATE).await?.claim();
        settled(held, &queue, &claim, Verdict::Done, true).await?;
        held.clock().advance(hour);
    }
    let forgotten = held.queue().forget(queue.name(), hour).await?;
    ensure(
        forgotten == 1,
        "other than the one done before was forgotten",
    )?;
    send(held, &queue, &["a", "b"]).await?;
    let new = one(held, &queue, "other than the one forgotten was new").await?;
    ensure(
        ids(std::slice::from_ref(&new)) == [("a", 1)],
        "the one forgotten was not the new one",
    )
}

/// Four messages a day for ten days: a queue that remembers them for a day, or
/// for less, keeps no more than twice a day's.
async fn what_is_done_does_not_pile_up<Q: TimedBacklog>(held: &Q) -> Result<(), Failure> {
    let queue = named("piled")?;
    for sent in 0..40 {
        send(held, &queue, &[&format!("m{sent}")]).await?;
        let claim = one(held, &queue, LATE).await?.claim();
        settled(held, &queue, &claim, Verdict::Done, true).await?;
        held.clock().advance(Duration::from_hours(6));
    }
    let kept = held.queue().forget(queue.name(), Duration::ZERO).await?;
    ensure(
        (1..=8).contains(&kept),
        "what was done long ago was not let go of",
    )
}

async fn a_poll_hands_each_message_to_its_consumer_and_counts_what_came_of_it<Q: TimedBacklog>(
    held: &Q,
) -> Result<(), Failure> {
    let queue = named("polled")?;
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = Arc::clone(&seen);
    let handler = move |received: Received<Word>| {
        let word = received.into_message().0;
        log.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(word.clone());
        std::future::ready(match word.as_str() {
            "a" => Ok(()),
            "b" => Err(Failed::again("busy")),
            _ => Err(Failed::never("no such page")),
        })
    };
    let queues = Queues::new().with(Consumer::new(queue.clone(), handler, Undrawn))?;
    send(held, &queue, &["a", "b", "c"]).await?;
    let first = held.queue().poll(&queues).await?;
    let expected = Polled {
        done: 1,
        again: 1,
        more: true,
        ..Polled::default()
    };
    ensure(first == expected, "a poll miscounted a whole batch")?;
    let second = held.queue().poll(&queues).await?;
    let expected = Polled {
        aside: 1,
        ..Polled::default()
    };
    ensure(second == expected, "a poll miscounted a message set aside")?;
    let seen = seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
    ensure(
        seen == ["a", "b", "c"],
        "a consumer was handed other than each message once",
    )
}

#[cfg(test)]
mod tests;
