//! What a Worker does with each message of a batch Workers Queues hand it.

use lunarlight_clock::Clock;
use lunarlight_moth_queue::{
    Aside, AsideKind, DeadLetter, Delivery, MessageId, Once, QueueName, Queues, Unconsumed, Verdict,
};
use lunarlight_port::Boxed;
use lunarlight_store::Kv;

use lunarlight_moth_queue::SenderError;
use lunarlight_moth_workflow::{Stop, StopKind};

use crate::plan::{MOST_DELAY_SECONDS, Planned, grouped, seconds, too_large};

/// What a Worker does with one message. A dead letter shows its message
/// by its length alone, so this shows none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Settled {
    /// It is acknowledged: its work is done, and it is let go of.
    Ack,
    /// It is delivered again, after `delay` seconds, or after the delay
    /// its consumer is configured with where it names none.
    Retry {
        /// How many seconds it is held back.
        delay: Option<u32>,
    },
    /// It is sent to the dead-letter queue as this letter, and acknowledged
    /// once it was.
    Aside(DeadLetter),
}

/// The marks of [`Once`] whatever their store and their clock, so that a
/// Worker keeps them as one value.
pub(crate) trait Marked: Send + Sync {
    /// What comes of `delivery`, from `queue`, as [`Once::deliver`] says.
    fn deliver<'a>(
        &'a self,
        queues: &'a Queues,
        queue: &'a QueueName,
        delivery: Delivery,
    ) -> Boxed<'a, Result<Verdict, Unconsumed>>;
}

impl<K, C> Marked for Once<K, C>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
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

/// The consumers of a Worker's queues, and the marks that have a message
/// done once where it keeps them.
pub(crate) struct Consuming<'a> {
    pub(crate) queues: &'a Queues,
    pub(crate) once: Option<&'a dyn Marked>,
}

impl Consuming<'_> {
    /// What comes of the message `platform` names, from the queue `queue`,
    /// whose body is `body` where it is a text, on its try numbered
    /// `attempts`.
    ///
    /// A queue that is no queue's name, or that no consumer reads here, is
    /// handed back: delivered again after its consumer's own delay, until
    /// the version that reads it takes it or the platform sets it aside
    /// itself. A body that is no envelope is set aside at once, as no try
    /// would read it.
    pub(crate) async fn settle(
        &self,
        queue: &str,
        platform: &str,
        body: Option<&str>,
        attempts: u32,
    ) -> Settled {
        let handed_back = Settled::Retry { delay: None };
        let Ok(queue) = QueueName::new(queue) else {
            return handed_back;
        };
        let read = body
            .ok_or_else(|| Aside::new(AsideKind::Unreadable, "its body is no text"))
            .and_then(|text| {
                Delivery::from_envelope(text, attempts)
                    .map_err(|unreadable| Aside::new(AsideKind::Unreadable, unreadable))
            });
        // A message no consumer here reads is handed back, read or not:
        // delivered, it is answered as unconsumed.
        let delivery = match read {
            Ok(delivery) => delivery,
            Err(aside) if self.queues.tries(&queue).is_some() => {
                return unread(queue, platform, body, attempts, aside);
            }
            Err(_) => return handed_back,
        };
        let kept = delivery.clone();
        let verdict = match self.once {
            Some(once) => once.deliver(self.queues, &queue, delivery).await,
            None => self.queues.deliver(&queue, delivery).await,
        };
        match verdict {
            Ok(verdict) => settled(verdict, queue, &kept),
            Err(_) => handed_back,
        }
    }
}

/// What a Worker does with `delivery`, from `queue`, its consumer having
/// said `verdict`.
///
/// A wait longer than Workers Queues hold a message back is set aside, as
/// a failure that names one is: delivered early, the message would be
/// tried before its time.
fn settled(verdict: Verdict, queue: QueueName, delivery: &Delivery) -> Settled {
    let aside = match verdict {
        Verdict::Done => return Settled::Ack,
        Verdict::Again { after } => match seconds(after) {
            Some(delay) => return Settled::Retry { delay: Some(delay) },
            None => Aside::new(
                AsideKind::TooLong,
                format!(
                    "it is to wait {}s, longer than the {MOST_DELAY_SECONDS}s Workers Queues hold a message",
                    after.as_secs()
                ),
            ),
        },
        Verdict::Aside(aside) => aside,
    };
    let (id, json, attempts) = (
        delivery.id().clone(),
        delivery.json().to_owned(),
        delivery.attempt(),
    );
    Settled::Aside(DeadLetter::new(queue, id, json, attempts, aside))
}

/// The message `platform` names, whose `body` could not be read, set aside
/// as `aside` says.
///
/// Its letter is named by the platform's id, as it has none of its own,
/// and keeps the body as [`DeadLetter::unread`] does. A platform's id that
/// is no message's id is handed back, as it cannot name a letter; Workers
/// Queues name each message with one that is.
fn unread(
    queue: QueueName,
    platform: &str,
    body: Option<&str>,
    attempts: u32,
    aside: Aside,
) -> Settled {
    let Ok(id) = MessageId::new(platform) else {
        return Settled::Retry { delay: None };
    };
    Settled::Aside(DeadLetter::unread(queue, id, body, attempts, aside))
}

/// The letters of the messages of a batch that were set aside, as their
/// dead-letter queue is sent them.
#[derive(Debug)]
pub(crate) struct Letters {
    /// The letters in the batches the queue takes, each with where its
    /// messages are in what was settled: the messages a batch's sending
    /// acknowledges, or hands back where it fails.
    pub(crate) batches: Vec<(Vec<usize>, Vec<Planned>)>,
    /// Where each message is whose letter is larger than a message of
    /// Workers Queues holds, as a message at the limit with its reason
    /// added may be, with the refusal that says so. Its letter is not
    /// sent, and it alone is handed back, to be set aside by the platform
    /// once its retries are spent; the letters beside it are sent.
    pub(crate) unsent: Vec<(usize, SenderError)>,
}

/// The letters of the messages of `settled` that were set aside.
pub(crate) fn letters(settled: &[Settled]) -> Letters {
    let mut unsent = Vec::new();
    let (at, planned): (Vec<usize>, Vec<Planned>) = settled
        .iter()
        .enumerate()
        .filter_map(|(at, one)| match one {
            Settled::Aside(letter) => Some((at, Planned::letter(letter))),
            Settled::Ack | Settled::Retry { .. } => None,
        })
        .filter(|(at, planned)| match too_large(planned) {
            Some(refused) => {
                unsent.push((*at, refused));
                false
            }
            None => true,
        })
        .unzip();
    let mut at = at.into_iter();
    let batches = grouped(planned)
        .into_iter()
        .map(|batch| (at.by_ref().take(batch.len()).collect(), batch))
        .collect();
    Letters { batches, unsent }
}

/// The first of the errors a run of calls met. The run goes on past each,
/// so that one call that fails leaves none of the others undone.
#[derive(Debug)]
pub(crate) struct First<E>(Option<E>);

impl<E> First<E> {
    /// No error met yet.
    pub(crate) const fn new() -> Self {
        Self(None)
    }

    /// Keeps the error of `done`, where it is the first.
    pub(crate) fn keep(&mut self, done: Result<(), E>) {
        if self.0.is_none() {
            self.0 = done.err();
        }
    }

    /// The first error met, or none.
    pub(crate) fn into_result(self) -> Result<(), E> {
        self.0.map_or(Ok(()), Err)
    }
}

/// What a run of a workflow that `stopped` throws: what a step of the
/// platform's threw first, where the run stopped because the platform
/// could not be reached, so that the platform does with it what it does
/// with any error of its own; and otherwise `own`, the run's own stop, as
/// what the workflow finally did is what the instance ends with, though a
/// step of the platform's threw on the way.
pub(crate) fn thrown_by<E>(stopped: &Stop, platform: First<E>, own: impl FnOnce() -> E) -> E {
    match platform.into_result() {
        Err(threw) if stopped.reason() == StopKind::Unreached => threw,
        _ => own(),
    }
}

#[cfg(test)]
mod tests;
