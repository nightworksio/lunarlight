//! What Workers Queues take: a delay in whole seconds up to twelve hours,
//! and batches of so many messages and so many bytes.

use std::fmt;
use std::time::Duration;

use lunarlight_moth_queue::{DeadLetter, MessageId, Outgoing, SenderError};

/// The longest Workers Queues hold a message back, sent or tried again:
/// twelve hours, in seconds.
pub const MOST_DELAY_SECONDS: u32 = 43_200;

/// The most messages one `sendBatch` takes.
const MOST_BATCH: usize = 100;

/// The most bytes of one message, and of one batch. The platform states
/// them in kilobytes, and these read a kilobyte as a thousand bytes, the
/// smaller of its two readings, so that a sending let through here is not
/// refused there for its size.
const MOST_MESSAGE_BYTES: usize = 128_000;
const MOST_BATCH_BYTES: usize = 256_000;

/// `after` in the whole seconds a delay of Workers Queues is written in,
/// rounded up so that nothing is delivered before its wait is over; `None`
/// where that is longer than [`MOST_DELAY_SECONDS`].
pub(crate) fn seconds(after: Duration) -> Option<u32> {
    let whole = after
        .as_secs()
        .saturating_add(u64::from(after.subsec_nanos() > 0));
    u32::try_from(whole)
        .ok()
        .filter(|seconds| *seconds <= MOST_DELAY_SECONDS)
}

/// A message as it is sent: the id it is named by where it is refused, its
/// body, and how many seconds it is held back first.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Planned {
    pub(crate) id: MessageId,
    pub(crate) body: String,
    pub(crate) delay: u32,
}

/// The body is shown by its length alone: it is the application's message,
/// and may hold a person's address or a credential.
impl fmt::Debug for Planned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Planned")
            .field("id", &self.id)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .field("delay", &self.delay)
            .finish()
    }
}

impl Planned {
    /// `outgoing`, in its envelope, held back as long as it asks.
    ///
    /// # Errors
    ///
    /// A refusal where it asks to be held back longer than Workers Queues
    /// hold a message: delivered earlier, it would be delivered before its
    /// time.
    pub(crate) fn sent(outgoing: &Outgoing) -> Result<Self, SenderError> {
        let delay = outgoing.delay();
        let seconds = seconds(delay).ok_or_else(|| {
            SenderError::refused(format!(
                "the message {} is held back {}s, longer than the {MOST_DELAY_SECONDS}s Workers Queues hold one",
                outgoing.id(),
                delay.as_secs()
            ))
        })?;
        Ok(Self {
            id: outgoing.id().clone(),
            body: outgoing.envelope(),
            delay: seconds,
        })
    }

    /// The seconds to write as the message's `delaySeconds`, or none where
    /// it asks for no delay: a message sent with none is held back the
    /// delivery delay its queue is configured with, as the platform holds
    /// one that names none, and one written with zero would not be.
    pub(crate) fn delay_seconds(&self) -> Option<u32> {
        (self.delay > 0).then_some(self.delay)
    }

    /// `letter`, as its dead-letter queue keeps it, delivered at once.
    pub(crate) fn letter(letter: &DeadLetter) -> Self {
        Self {
            id: letter.id().clone(),
            body: letter.envelope(),
            delay: 0,
        }
    }
}

/// The refusal of `planned` where it is larger than a message of Workers
/// Queues holds: sent, it would be refused there.
pub(crate) fn too_large(planned: &Planned) -> Option<SenderError> {
    (planned.body.len() > MOST_MESSAGE_BYTES).then(|| {
        SenderError::refused(format!(
            "the message {} is {} bytes, more than the {MOST_MESSAGE_BYTES} a message of Workers Queues holds",
            planned.id,
            planned.body.len()
        ))
    })
}

/// `planned` in the batches Workers Queues take, in their order: no batch
/// of more than a hundred messages or of more bytes than one takes.
///
/// # Errors
///
/// A refusal naming the first message larger than Workers Queues take,
/// before any is sent: sent, it would be refused there, and the messages
/// before it would have gone alone.
pub(crate) fn batches(planned: Vec<Planned>) -> Result<Vec<Vec<Planned>>, SenderError> {
    match planned.iter().find_map(too_large) {
        Some(refused) => Err(refused),
        None => Ok(grouped(planned)),
    }
}

/// `planned`, each no larger than a message holds, in the batches Workers
/// Queues take, in their order.
pub(crate) fn grouped(planned: Vec<Planned>) -> Vec<Vec<Planned>> {
    let mut batches: Vec<Vec<Planned>> = Vec::new();
    let mut bytes: usize = 0;
    for one in planned {
        let length = one.body.len();
        let fits = batches.last().is_some_and(|last| {
            last.len() < MOST_BATCH && bytes.saturating_add(length) <= MOST_BATCH_BYTES
        });
        if fits {
            bytes = bytes.saturating_add(length);
            if let Some(last) = batches.last_mut() {
                last.push(one);
            }
        } else {
            bytes = length;
            batches.push(vec![one]);
        }
    }
    batches
}

#[cfg(test)]
mod tests;
