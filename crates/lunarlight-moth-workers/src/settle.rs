//! What a Worker does with each message of a batch Workers Queues hand it.

use lunarlight_clock::Clock;
use lunarlight_json::quoted;
use lunarlight_moth_queue::{
    Aside, AsideKind, DeadLetter, Delivery, MessageId, Once, QueueName, Queues, Unconsumed,
    Verdict,
};
use lunarlight_port::Boxed;
use lunarlight_store::Kv;

use lunarlight_moth_queue::QueueError;

use crate::plan::{MOST_DELAY_SECONDS, Planned, batches, seconds};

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
        if self.queues.tries(&queue).is_none() {
            return handed_back;
        }
        let read = body
            .ok_or_else(|| Aside::new(AsideKind::Unreadable, "its body is no text"))
            .and_then(|text| {
                Delivery::from_envelope(text, attempts)
                    .map_err(|unreadable| Aside::new(AsideKind::Unreadable, unreadable))
            });
        let delivery = match read {
            Ok(delivery) => delivery,
            Err(aside) => return unread(queue, platform, body, attempts, aside),
        };
        let kept = delivery.clone();
        let verdict = match self.once {
            Some(once) => once.deliver(self.queues, &queue, delivery).await,
            None => self.queues.deliver(&queue, delivery).await,
        };
        match verdict {
            Ok(verdict) => settled(verdict, queue, kept),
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
fn settled(verdict: Verdict, queue: QueueName, delivery: Delivery) -> Settled {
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
/// and keeps the body as a JSON string, or `null` where it is no text. A
/// platform's id that is no message's id is handed back, as it cannot
/// name a letter; Workers Queues name each message with one that is.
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
    let json = body.map_or_else(|| "null".to_owned(), quoted);
    Settled::Aside(DeadLetter::new(queue, id, json, attempts, aside))
}

/// The letters of the messages of a batch that were set aside, in the
/// batches their dead-letter queue takes, each with where its messages are
/// in `settled`: the messages a batch's sending acknowledges, or hands back
/// where it fails.
///
/// # Errors
///
/// A refusal where a letter is larger than a message of Workers Queues
/// holds, as a message at the limit with its reason added may be. None is
/// sent then, and each message is handed back, to be set aside by the
/// platform once its retries are spent.
pub(crate) fn letters(settled: &[Settled]) -> Result<Vec<(Vec<usize>, Vec<Planned>)>, QueueError> {
    let (at, planned): (Vec<usize>, Vec<Planned>) = settled
        .iter()
        .enumerate()
        .filter_map(|(at, one)| match one {
            Settled::Aside(letter) => Some((at, Planned::letter(letter))),
            Settled::Ack | Settled::Retry { .. } => None,
        })
        .unzip();
    let mut at = at.into_iter();
    let batches = batches(planned)?;
    Ok(batches
        .into_iter()
        .map(|batch| (at.by_ref().take(batch.len()).collect(), batch))
        .collect())
}

#[cfg(test)]
mod tests;
